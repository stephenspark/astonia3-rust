//! One-time / repeatable MariaDB (`merc`) SQL dump importer into SQLite.
//! Parses `--complete-insert --hex-blob --skip-extended-insert` SQL dumps with
//! lossless binary BLOB decoding (`char_disk32` layout from `Astonia_3_Server/disk32.h`).

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use crate::db::{CharacterRecord, SqliteStore};

const POWERSCALE: i32 = 1000;
const CHAR_DISK32_SIZE: usize = 1092;

#[derive(Clone, Debug, PartialEq, Eq)]
enum SqlVal {
    Null,
    Num(i64),
    Str(String),
    Bytes(Vec<u8>),
}

impl SqlVal {
    fn as_i64(&self) -> i64 {
        match self {
            SqlVal::Num(n) => *n,
            SqlVal::Str(s) => s.parse().unwrap_or(0),
            _ => 0,
        }
    }

    fn as_string(&self) -> String {
        match self {
            SqlVal::Str(s) => s.clone(),
            SqlVal::Num(n) => n.to_string(),
            SqlVal::Bytes(b) => b.iter().map(|&c| c as char).collect(),
            SqlVal::Null => String::new(),
        }
    }

    fn as_bytes(&self) -> Vec<u8> {
        match self {
            SqlVal::Bytes(b) => b.clone(),
            SqlVal::Str(s) => s.bytes().collect(),
            _ => Vec::new(),
        }
    }
}

#[derive(Default, Debug)]
pub struct ImportSummary {
    pub accounts: usize,
    pub characters: usize,
    pub storage_rows: usize,
    pub clanlog_rows: usize,
    pub constants_rows: usize,
}

#[derive(Debug)]
struct LegacySubscriber {
    id: i64,
    email: String,
    password: String,
    paid_till: i64,
}

fn read_u16_le(b: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([b[off], b[off + 1]])
}

fn read_i16_le(b: &[u8], off: usize) -> i16 {
    i16::from_le_bytes([b[off], b[off + 1]])
}

fn read_u32_le(b: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}

fn read_i32_le(b: &[u8], off: usize) -> i32 {
    i32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}

fn decode_hex_bytes(hex: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(hex.len() / 2);
    let bytes = hex.as_bytes();
    let mut i = 0;
    while i + 1 < bytes.len() {
        let hi = (bytes[i] as char).to_digit(16);
        let lo = (bytes[i + 1] as char).to_digit(16);
        if let (Some(h), Some(l)) = (hi, lo) {
            out.push(((h << 4) | l) as u8);
        }
        i += 2;
    }
    out
}

/// Decode a single `INSERT INTO `table` (`col1`, ...) VALUES (...);` line.
fn parse_insert_line(line: &str) -> Option<(String, HashMap<String, SqlVal>)> {
    let rest = line.strip_prefix("INSERT INTO `")?;
    let table_end = rest.find('`')?;
    let table = rest[..table_end].to_string();
    let after_table = &rest[table_end + 1..];

    let cols_start = after_table.find('(')?;
    let cols_end = after_table[cols_start + 1..].find(')')? + cols_start + 1;
    let cols: Vec<String> = after_table[cols_start + 1..cols_end]
        .split(',')
        .map(|s| s.trim().trim_matches('`').to_string())
        .collect();

    let vals_marker = after_table[cols_end + 1..].find("VALUES (")?;
    let vals_src = &after_table[cols_end + 1 + vals_marker + 8..];
    let vals = parse_sql_values(vals_src)?;
    if cols.len() != vals.len() {
        return None;
    }
    let mut map = HashMap::with_capacity(cols.len());
    for (c, v) in cols.into_iter().zip(vals) {
        map.insert(c, v);
    }
    Some((table, map))
}

fn parse_sql_values(src: &str) -> Option<Vec<SqlVal>> {
    let bytes = src.as_bytes();
    let mut i = 0usize;
    let mut out = Vec::new();

    while i < bytes.len() {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        if bytes[i] == b')' {
            return Some(out);
        }
        if bytes[i] == b'\'' {
            i += 1;
            let mut s = String::new();
            while i < bytes.len() {
                if bytes[i] == b'\\' && i + 1 < bytes.len() {
                    i += 1;
                    let ch = match bytes[i] {
                        b'n' => '\n',
                        b'r' => '\r',
                        b't' => '\t',
                        b'0' => '\0',
                        b'\\' => '\\',
                        b'\'' => '\'',
                        b'"' => '"',
                        other => other as char,
                    };
                    s.push(ch);
                    i += 1;
                } else if bytes[i] == b'\'' {
                    if i + 1 < bytes.len() && bytes[i + 1] == b'\'' {
                        s.push('\'');
                        i += 2;
                    } else {
                        i += 1;
                        break;
                    }
                } else {
                    s.push(bytes[i] as char);
                    i += 1;
                }
            }
            out.push(SqlVal::Str(s));
        } else if bytes[i] == b'0'
            && i + 1 < bytes.len()
            && (bytes[i + 1] == b'x' || bytes[i + 1] == b'X')
        {
            i += 2;
            let start = i;
            while i < bytes.len() && bytes[i].is_ascii_hexdigit() {
                i += 1;
            }
            out.push(SqlVal::Bytes(decode_hex_bytes(&src[start..i])));
        } else if bytes[i..].starts_with(b"NULL") {
            i += 4;
            out.push(SqlVal::Null);
        } else {
            let start = i;
            while i < bytes.len() && bytes[i] != b',' && bytes[i] != b')' {
                i += 1;
            }
            let tok = src[start..i].trim();
            if tok.eq_ignore_ascii_case("NULL") {
                out.push(SqlVal::Null);
            } else if let Ok(n) = tok.parse::<i64>() {
                out.push(SqlVal::Num(n));
            } else {
                out.push(SqlVal::Str(tok.to_string()));
            }
        }
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i < bytes.len() && bytes[i] == b',' {
            i += 1;
        }
    }
    Some(out)
}

/// Decode a `1092`-byte `char_disk32` blob into a `CharacterRecord`.
pub fn decode_char_disk32(
    id: i64,
    account_id: i64,
    name: String,
    class_bits: i64,
    allowed_area: i32,
    chr: &[u8],
) -> Result<(CharacterRecord, bool), String> {
    if chr.len() < CHAR_DISK32_SIZE {
        return Err(format!(
            "character '{name}' chr blob too short ({} < {CHAR_DISK32_SIZE})",
            chr.len()
        ));
    }
    let flags = u64::from_le_bytes(chr[0..8].try_into().unwrap());
    let is_god = (flags & (1u64 << 1)) != 0 || (flags & (1u64 << 25)) != 0; // CF_GOD | CF_STAFF
    let sprite = read_u32_le(chr, 216);
    let max_hp = (read_i16_le(chr, 224) as i32).max(1);
    let max_endurance = (read_i16_le(chr, 226) as i32).max(1);
    let max_mana = (read_i16_le(chr, 228) as i32).max(1);
    let hp = (read_i32_le(chr, 396) / POWERSCALE).clamp(1, max_hp.max(1));
    let endurance = (read_i32_le(chr, 400) / POWERSCALE).clamp(0, max_endurance.max(1));
    let mana = (read_i32_le(chr, 404) / POWERSCALE).clamp(0, max_mana.max(1));
    let lifeshield = (read_i32_le(chr, 408) / POWERSCALE).max(0);
    let exp = read_u32_le(chr, 416);
    let exp_used = read_u32_le(chr, 420);
    let level = (read_u32_le(chr, 424) as i32).max(1);
    let gold = read_u32_le(chr, 428);
    let raw_x = read_u16_le(chr, 880) as i32;
    let raw_y = read_u16_le(chr, 882) as i32;
    let dir = chr[888];

    // Map legacy class bitfield (CF_MAGE=1<<1, CF_WARRIOR=1<<0) cleanly
    let class_id = if (class_bits & (1 << 1)) != 0 || sprite == 76 { 2 } else { 1 };

    // Place characters inside the Phase 1 zone (above1.map) courtyard if outside valid bounds or in another zone.
    let (x, y) = if allowed_area == 1 && (8..248).contains(&raw_x) && (8..248).contains(&raw_y) {
        (raw_x, raw_y)
    } else {
        (126, 178)
    };

    Ok((
        CharacterRecord {
            id,
            account_id,
            name,
            class_id,
            level,
            hp,
            max_hp,
            mana,
            max_mana,
            endurance,
            max_endurance,
            lifeshield,
            exp,
            exp_used,
            mil_exp: 0,
            gold,
            x,
            y,
            sprite: if sprite == 0 {
                if class_id == 2 {
                    76
                } else {
                    86
                }
            } else {
                sprite
            },
            dir,
            is_admin: is_god,
            base_values: [0; astonia_proto::V_MAX],
            eff_values: [0; astonia_proto::V_MAX],
            inventory: vec![None; astonia_proto::INVENTORYSIZE],
            citem: None,
            speed_mode: 0,
            fight_mode: 0,
            has_saved_inventory: false,
            area_id: 1,
            bank_gold: 0,
            depot: vec![None; astonia_proto::MAXDEPOT],
            prof: [0; astonia_proto::P_MAX],
            shrine_used: [0; 8],
            shrine_continuity: 100,
            clan_id: 0,
        },
        is_god,
    ))
}

pub fn import_mariadb_dump<P: AsRef<Path>>(
    store: &SqliteStore,
    dump_path: P,
) -> Result<ImportSummary, String> {
    let raw = fs::read(dump_path.as_ref())
        .map_err(|e| format!("failed to read dump {}: {e}", dump_path.as_ref().display()))?;
    // Interpret bytes as Latin-1 so 0x80..0xFF bytes in legacy comments/strings never fail UTF-8.
    let text: String = raw.iter().map(|&b| b as char).collect();

    let mut subscribers: HashMap<i64, LegacySubscriber> = HashMap::new();
    let mut summary = ImportSummary::default();
    let mut chars_raw: Vec<HashMap<String, SqlVal>> = Vec::new();

    for line in text.lines() {
        let trimmed = line.trim();
        if !trimmed.starts_with("INSERT INTO `") {
            continue;
        }
        let Some((table, cols)) = parse_insert_line(trimmed) else {
            continue;
        };
        match table.as_str() {
            "subscriber" => {
                let id = cols.get("ID").map(SqlVal::as_i64).unwrap_or(0);
                let email = cols.get("email").map(SqlVal::as_string).unwrap_or_default();
                let password = cols.get("password").map(SqlVal::as_string).unwrap_or_default();
                let paid_till = cols.get("paid_till").map(SqlVal::as_i64).unwrap_or(0);
                if id > 0 {
                    subscribers.insert(id, LegacySubscriber { id, email, password, paid_till });
                }
            }
            "chars" => chars_raw.push(cols),
            "storage" => {
                let id = cols.get("ID").map(SqlVal::as_i64).unwrap_or(0);
                let content = cols.get("content").map(SqlVal::as_bytes).unwrap_or_default();
                if id > 0 {
                    store.upsert_legacy_storage(id, &content)?;
                    summary.storage_rows += 1;
                }
            }
            "clanlog" => {
                let id = cols.get("ID").map(SqlVal::as_i64).unwrap_or(0);
                let time = cols.get("time").map(SqlVal::as_i64).unwrap_or(0);
                let clan = cols.get("clan").map(SqlVal::as_i64).unwrap_or(0);
                let serial = cols.get("serial").map(SqlVal::as_i64).unwrap_or(0);
                let cid = cols.get("cID").map(SqlVal::as_i64).unwrap_or(0);
                let prio = cols.get("prio").map(SqlVal::as_i64).unwrap_or(0);
                let content = cols.get("content").map(SqlVal::as_string).unwrap_or_default();
                if id > 0 {
                    store.upsert_legacy_clanlog(id, time, clan, serial, cid, prio, &content)?;
                    summary.clanlog_rows += 1;
                }
            }
            "constants" => {
                let name = cols.get("name").map(SqlVal::as_string).unwrap_or_default();
                let val = cols.get("val").map(SqlVal::as_i64).unwrap_or(0);
                if !name.is_empty() {
                    store.upsert_legacy_constant(&name, val)?;
                    summary.constants_rows += 1;
                }
            }
            _ => {}
        }
    }

    // Track per-character login credentials cleanly (one account row per imported character so
    // `hash_password(char_name, plain_pw)` stays 100% consistent with `authenticate()`).
    let mut seen_subs = std::collections::HashSet::new();
    for cols in chars_raw {
        let char_id = cols.get("ID").map(SqlVal::as_i64).unwrap_or(0);
        let sid = cols.get("sID").map(SqlVal::as_i64).unwrap_or(0);
        let name = cols.get("name").map(SqlVal::as_string).unwrap_or_default();
        let class_bits = cols.get("class").map(SqlVal::as_i64).unwrap_or(0);
        let allowed_area = cols.get("allowed_area").map(SqlVal::as_i64).unwrap_or(1) as i32;
        let chr_blob = cols.get("chr").map(SqlVal::as_bytes).unwrap_or_default();
        let item_blob = cols.get("item").map(SqlVal::as_bytes).unwrap_or_default();
        let ppd_blob = cols.get("ppd").map(SqlVal::as_bytes).unwrap_or_default();

        let Some(sub) = subscribers.get(&sid) else {
            eprintln!("skipping char '{name}': missing subscriber sID={sid}");
            continue;
        };
        let (mut ch, is_god) =
            decode_char_disk32(char_id, sid, name.clone(), class_bits, allowed_area, &chr_blob)?;
        // Also treat QA / owner / seeded Ishtar accounts as admins for local World Rates tuning.
        let is_admin = is_god
            || matches!(
                name.as_str(),
                "Ishtar" | "iFrostMage" | "iFrostWarrior" | "QATest" | "QAMage"
            );
        ch.is_admin = is_admin;

        let acc_id = store.upsert_imported_account(
            sub.id,
            &sub.email,
            &name,
            &sub.password,
            is_admin,
            sub.paid_till,
        )?;
        if seen_subs.insert(acc_id) {
            summary.accounts += 1;
        }
        ch.account_id = acc_id;
        store.upsert_imported_character(&ch, &chr_blob, &item_blob, &ppd_blob, allowed_area)?;
        summary.characters += 1;
    }

    Ok(summary)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hex_blob_and_decodes_char_disk32() {
        let mut blob = vec![0u8; CHAR_DISK32_SIZE];
        blob[0..8].copy_from_slice(&(1u64 << 1).to_le_bytes()); // CF_GOD
        blob[216..220].copy_from_slice(&76u32.to_le_bytes()); // mage sprite
        blob[224..226].copy_from_slice(&22i16.to_le_bytes()); // max_hp
        blob[226..228].copy_from_slice(&12i16.to_le_bytes()); // max_end
        blob[228..230].copy_from_slice(&32i16.to_le_bytes()); // max_mana
        blob[396..400].copy_from_slice(&22_000i32.to_le_bytes());
        blob[400..404].copy_from_slice(&12_000i32.to_le_bytes());
        blob[404..408].copy_from_slice(&32_000i32.to_le_bytes());
        blob[416..420].copy_from_slice(&306_800u32.to_le_bytes());
        blob[424..428].copy_from_slice(&23u32.to_le_bytes());
        blob[428..432].copy_from_slice(&526u32.to_le_bytes());
        blob[880..882].copy_from_slice(&126u16.to_le_bytes());
        blob[882..884].copy_from_slice(&178u16.to_le_bytes());
        blob[888] = 4;

        let (ch, is_god) = decode_char_disk32(5, 4, "QAMage".into(), 163849, 1, &blob).unwrap();
        assert!(is_god);
        assert_eq!(ch.sprite, 76);
        assert_eq!(ch.level, 23);
        assert_eq!(ch.hp, 22);
        assert_eq!(ch.mana, 32);
        assert_eq!(ch.exp, 306_800);
        assert_eq!(ch.gold, 526);
        assert_eq!((ch.x, ch.y, ch.dir), (126, 178, 4));
    }

    #[test]
    fn parses_insert_with_hex_and_escapes() {
        let line = "INSERT INTO `clanlog` (`ID`, `time`, `clan`, `serial`, `cID`, `prio`, `content`) VALUES (1,100,2,3,4,5,'it\\'s ok');";
        let (tbl, map) = parse_insert_line(line).unwrap();
        assert_eq!(tbl, "clanlog");
        assert_eq!(map["content"].as_string(), "it's ok");
        assert_eq!(map["ID"].as_i64(), 1);
    }
}
