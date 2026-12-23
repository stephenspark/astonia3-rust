//! SQLite persistence layer (WAL mode, zero domains/shards/mirrors).
//! Abstracted behind `Store` so Postgres can be added later without touching gameplay code.

use std::collections::HashSet;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use astonia_proto::{WorldRates, INVENTORYSIZE, MAXDEPOT, P_MAX, V_MAX};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::items::{
    decode_legacy_depot, decode_legacy_inventory, decode_legacy_skills, default_class_skills,
    ItemInstance,
};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct StoredSkills {
    values: Vec<i16>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct StoredInvEntry {
    slot: usize,
    item: ItemInstance,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct StoredInventory {
    #[serde(default)]
    entries: Vec<StoredInvEntry>,
    #[serde(default)]
    citem: Option<ItemInstance>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct StoredDepot {
    #[serde(default)]
    entries: Vec<StoredInvEntry>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct StoredProf {
    #[serde(default)]
    levels: Vec<u8>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct StoredShrines {
    #[serde(default)]
    used: Vec<u32>,
    #[serde(default = "default_shrine_continuity")]
    continuity: u8,
}

fn default_shrine_continuity() -> u8 {
    100
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct MailEntry {
    pub id: i64,
    pub sender: String,
    pub content: String,
    pub created_at: i64,
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct ClanInfo {
    pub id: i64,
    pub name: String,
    pub leader_id: i64,
    pub members: Vec<(String, i32)>,
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct AccountRecord {
    pub id: i64,
    pub email: String,
    pub is_admin: bool,
    pub paid_till: i64,
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct CharacterRecord {
    pub id: i64,
    pub account_id: i64,
    pub name: String,
    pub class_id: i32,
    pub level: i32,
    pub hp: i32,
    pub max_hp: i32,
    pub mana: i32,
    pub max_mana: i32,
    pub endurance: i32,
    pub max_endurance: i32,
    pub lifeshield: i32,
    pub exp: u32,
    pub exp_used: u32,
    pub mil_exp: u32,
    pub gold: u32,
    pub x: i32,
    pub y: i32,
    pub sprite: u32,
    pub dir: u8,
    pub is_admin: bool,
    pub base_values: [i16; V_MAX],
    pub eff_values: [i16; V_MAX],
    pub inventory: Vec<Option<ItemInstance>>,
    pub citem: Option<ItemInstance>,
    pub speed_mode: u8,
    pub fight_mode: u8,
    pub has_saved_inventory: bool,
    pub area_id: u16,
    pub bank_gold: u32,
    pub depot: Vec<Option<ItemInstance>>,
    pub prof: [u8; P_MAX],
    pub shrine_used: [u32; 8],
    pub shrine_continuity: u8,
    pub clan_id: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuestState {
    NotStarted,
    Active,
    Completed,
}

pub trait Store {
    fn authenticate(
        &self,
        char_name: &str,
        password: &str,
    ) -> Result<Option<(AccountRecord, CharacterRecord)>, String>;
    fn create_character(
        &self,
        char_name: &str,
        password: &str,
        email: &str,
        class_id: i32,
        female: bool,
    ) -> Result<i64, String>;
    fn delete_character(&self, char_name: &str, password: &str) -> Result<bool, String>;
    fn save_character(&self, ch: &CharacterRecord) -> Result<(), String>;
    fn load_rates(&self) -> Result<WorldRates, String>;
    fn save_rates(&self, rates: &WorldRates) -> Result<(), String>;
    fn load_flags(&self, char_id: i64) -> Result<HashSet<String>, String>;
    fn add_flag(&self, char_id: i64, flag: &str) -> Result<(), String>;
    fn get_quest_state(&self, char_id: i64, quest_id: &str) -> Result<QuestState, String>;
    fn set_quest_state(
        &self,
        char_id: i64,
        quest_id: &str,
        state: QuestState,
    ) -> Result<(), String>;
    fn get_quest_progress(&self, char_id: i64, quest_id: &str)
        -> Result<(QuestState, u32), String>;
    fn set_quest_progress(
        &self,
        char_id: i64,
        quest_id: &str,
        state: QuestState,
        progress: u32,
    ) -> Result<(), String>;
    fn seed_defaults(&self) -> Result<(), String>;
}

pub struct SqliteStore {
    conn: Connection,
}

fn unix_now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

/// Lightweight deterministic salted hash for local SQLite accounts.
/// Keeps zero external crypto dependencies during Phase 1.
fn hash_password(name: &str, password: &str) -> String {
    let salt = name.to_ascii_lowercase();
    let mut h1: u64 = 0xcbf29ce484222325;
    let mut h2: u64 = 0x84222325cbf29ce4;
    for b in salt.bytes().chain(*b":").chain(password.bytes()) {
        h1 ^= b as u64;
        h1 = h1.wrapping_mul(0x100000001b3);
        h2 = h2.wrapping_add(b as u64).rotate_left(7).wrapping_mul(0x9e3779b97f4a7c15);
    }
    format!("{h1:016x}{h2:016x}")
}

struct SeedAccount<'a> {
    name: &'a str,
    password: &'a str,
    email: &'a str,
    class_id: i32,
    level: i32,
    hp: i32,
    mana: i32,
    gold: u32,
    sprite: u32,
    is_admin: bool,
}

impl SqliteStore {
    pub fn open<P: AsRef<Path>>(path: P) -> Result<Self, String> {
        let conn = Connection::open(path).map_err(|e| format!("sqlite open failed: {e}"))?;
        let store = Self { conn };
        store.init_schema()?;
        Ok(store)
    }

    #[cfg(test)]
    pub fn open_in_memory() -> Result<Self, String> {
        let conn =
            Connection::open_in_memory().map_err(|e| format!("sqlite mem open failed: {e}"))?;
        let store = Self { conn };
        store.init_schema()?;
        Ok(store)
    }

    fn init_schema(&self) -> Result<(), String> {
        self.conn
            .execute_batch(
                "
                PRAGMA journal_mode = WAL;
                PRAGMA foreign_keys = ON;

                CREATE TABLE IF NOT EXISTS accounts (
                    id            INTEGER PRIMARY KEY AUTOINCREMENT,
                    email         TEXT NOT NULL DEFAULT '',
                    password_hash TEXT NOT NULL,
                    is_admin      INTEGER NOT NULL DEFAULT 0,
                    paid_till     INTEGER NOT NULL DEFAULT 0,
                    created_at    INTEGER NOT NULL
                );

                CREATE TABLE IF NOT EXISTS characters (
                    id            INTEGER PRIMARY KEY AUTOINCREMENT,
                    account_id    INTEGER NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
                    name          TEXT NOT NULL UNIQUE COLLATE NOCASE,
                    class_id      INTEGER NOT NULL DEFAULT 1,
                    level         INTEGER NOT NULL DEFAULT 1,
                    hp            INTEGER NOT NULL DEFAULT 25,
                    max_hp        INTEGER NOT NULL DEFAULT 25,
                    mana          INTEGER NOT NULL DEFAULT 15,
                    max_mana      INTEGER NOT NULL DEFAULT 15,
                    endurance     INTEGER NOT NULL DEFAULT 12,
                    max_endurance INTEGER NOT NULL DEFAULT 12,
                    lifeshield    INTEGER NOT NULL DEFAULT 0,
                    exp           INTEGER NOT NULL DEFAULT 0,
                    exp_used      INTEGER NOT NULL DEFAULT 0,
                    mil_exp       INTEGER NOT NULL DEFAULT 0,
                    gold          INTEGER NOT NULL DEFAULT 50,
                    x             INTEGER NOT NULL DEFAULT 126,
                    y             INTEGER NOT NULL DEFAULT 178,
                    sprite        INTEGER NOT NULL DEFAULT 20101,
                    dir           INTEGER NOT NULL DEFAULT 2,
                    updated_at    INTEGER NOT NULL
                );

                CREATE TABLE IF NOT EXISTS world_rates (
                    id                  INTEGER PRIMARY KEY CHECK (id = 1),
                    exp_multiplier      INTEGER NOT NULL DEFAULT 1,
                    gold_multiplier     INTEGER NOT NULL DEFAULT 1,
                    military_multiplier INTEGER NOT NULL DEFAULT 1,
                    player_speed_bonus  INTEGER NOT NULL DEFAULT 0,
                    skill_max           INTEGER NOT NULL DEFAULT 500,
                    auto_vip            INTEGER NOT NULL DEFAULT 1,
                    no_fog_of_war       INTEGER NOT NULL DEFAULT 1
                );

                CREATE TABLE IF NOT EXISTS char_flags (
                    char_id INTEGER NOT NULL REFERENCES characters(id) ON DELETE CASCADE,
                    flag    TEXT NOT NULL,
                    PRIMARY KEY (char_id, flag)
                );

                CREATE TABLE IF NOT EXISTS quest_progress (
                    char_id    INTEGER NOT NULL REFERENCES characters(id) ON DELETE CASCADE,
                    quest_id   TEXT NOT NULL,
                    state      TEXT NOT NULL,
                    updated_at INTEGER NOT NULL,
                    PRIMARY KEY (char_id, quest_id)
                );

                CREATE TABLE IF NOT EXISTS notes (
                    id         INTEGER PRIMARY KEY AUTOINCREMENT,
                    char_id    INTEGER NOT NULL,
                    kind       INTEGER NOT NULL DEFAULT 0,
                    content    TEXT NOT NULL,
                    created_at INTEGER NOT NULL
                );

                CREATE TABLE IF NOT EXISTS legacy_storage (
                    id      INTEGER PRIMARY KEY,
                    content BLOB NOT NULL
                );

                CREATE TABLE IF NOT EXISTS legacy_clanlog (
                    id      INTEGER PRIMARY KEY,
                    time    INTEGER NOT NULL,
                    clan    INTEGER NOT NULL,
                    serial  INTEGER NOT NULL,
                    char_id INTEGER NOT NULL,
                    prio    INTEGER NOT NULL,
                    content TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS legacy_constants (
                    name TEXT PRIMARY KEY,
                    val  INTEGER NOT NULL
                );

                CREATE TABLE IF NOT EXISTS clans (
                    id         INTEGER PRIMARY KEY AUTOINCREMENT,
                    name       TEXT NOT NULL UNIQUE COLLATE NOCASE,
                    leader_id  INTEGER NOT NULL,
                    created_at INTEGER NOT NULL
                );

                CREATE TABLE IF NOT EXISTS clan_members (
                    char_id INTEGER PRIMARY KEY REFERENCES characters(id) ON DELETE CASCADE,
                    clan_id INTEGER NOT NULL REFERENCES clans(id) ON DELETE CASCADE,
                    rank    INTEGER NOT NULL DEFAULT 0
                );

                CREATE TABLE IF NOT EXISTS mail (
                    id         INTEGER PRIMARY KEY AUTOINCREMENT,
                    to_name    TEXT NOT NULL COLLATE NOCASE,
                    from_name  TEXT NOT NULL,
                    content    TEXT NOT NULL,
                    created_at INTEGER NOT NULL
                );

                INSERT OR IGNORE INTO world_rates (
                    id, exp_multiplier, gold_multiplier, military_multiplier,
                    player_speed_bonus, skill_max, auto_vip
                ) VALUES (1, 1, 1, 1, 0, 500, 1);
                ",
            )
            .map_err(|e| format!("sqlite schema init failed: {e}"))?;

        // Safe additive migrations for existing SQLite databases.
        for ddl in [
            "ALTER TABLE characters ADD COLUMN legacy_chr BLOB",
            "ALTER TABLE characters ADD COLUMN legacy_item BLOB",
            "ALTER TABLE characters ADD COLUMN legacy_ppd BLOB",
            "ALTER TABLE characters ADD COLUMN legacy_area INTEGER NOT NULL DEFAULT 1",
            "ALTER TABLE characters ADD COLUMN skills_toml TEXT",
            "ALTER TABLE characters ADD COLUMN inventory_toml TEXT",
            "ALTER TABLE characters ADD COLUMN area_id INTEGER NOT NULL DEFAULT 1",
            "ALTER TABLE characters ADD COLUMN bank_gold INTEGER NOT NULL DEFAULT 0",
            "ALTER TABLE characters ADD COLUMN depot_toml TEXT",
            "ALTER TABLE characters ADD COLUMN prof_toml TEXT",
            "ALTER TABLE characters ADD COLUMN shrine_toml TEXT",
            "ALTER TABLE quest_progress ADD COLUMN progress INTEGER NOT NULL DEFAULT 0",
            "ALTER TABLE world_rates ADD COLUMN no_fog_of_war INTEGER NOT NULL DEFAULT 1",
        ] {
            let _ = self.conn.execute(ddl, []);
        }
        Ok(())
    }

    pub fn upsert_imported_account(
        &self,
        legacy_sub_id: i64,
        email: &str,
        char_name: &str,
        plain_password: &str,
        is_admin: bool,
        paid_till: i64,
    ) -> Result<i64, String> {
        let hash = hash_password(char_name, plain_password);
        let now = unix_now();
        // Give each imported character its own account row when one legacy subscriber owns multiple characters
        // (because `hash_password` salts by character name).
        let existing: Option<i64> = self
            .conn
            .query_row(
                "SELECT account_id FROM characters WHERE name = ?1",
                params![char_name],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        if let Some(acc_id) = existing {
            self.conn
                .execute(
                    "UPDATE accounts SET email = ?1, password_hash = ?2, is_admin = ?3, paid_till = ?4 WHERE id = ?5",
                    params![email, hash, is_admin as i32, paid_till, acc_id],
                )
                .map_err(|e| e.to_string())?;
            return Ok(acc_id);
        }
        let _ = legacy_sub_id;
        self.conn
            .execute(
                "INSERT INTO accounts (email, password_hash, is_admin, paid_till, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![email, hash, is_admin as i32, paid_till, now],
            )
            .map_err(|e| e.to_string())?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn upsert_imported_character(
        &self,
        ch: &CharacterRecord,
        legacy_chr: &[u8],
        legacy_item: &[u8],
        legacy_ppd: &[u8],
        legacy_area: i32,
    ) -> Result<(), String> {
        let now = unix_now();
        self.conn
            .execute(
                "INSERT INTO characters (
                    account_id, name, class_id, level, hp, max_hp, mana, max_mana,
                    endurance, max_endurance, lifeshield, exp, exp_used, mil_exp, gold,
                    x, y, sprite, dir, updated_at, legacy_chr, legacy_item, legacy_ppd, legacy_area
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24)
                 ON CONFLICT(name) DO UPDATE SET
                    account_id = excluded.account_id,
                    class_id = excluded.class_id,
                    level = excluded.level,
                    hp = excluded.hp,
                    max_hp = excluded.max_hp,
                    mana = excluded.mana,
                    max_mana = excluded.max_mana,
                    endurance = excluded.endurance,
                    max_endurance = excluded.max_endurance,
                    lifeshield = excluded.lifeshield,
                    exp = excluded.exp,
                    exp_used = excluded.exp_used,
                    gold = excluded.gold,
                    x = excluded.x,
                    y = excluded.y,
                    sprite = excluded.sprite,
                    dir = excluded.dir,
                    updated_at = excluded.updated_at,
                    legacy_chr = excluded.legacy_chr,
                    legacy_item = excluded.legacy_item,
                    legacy_ppd = excluded.legacy_ppd,
                    legacy_area = excluded.legacy_area",
                params![
                    ch.account_id,
                    ch.name,
                    ch.class_id,
                    ch.level,
                    ch.hp,
                    ch.max_hp,
                    ch.mana,
                    ch.max_mana,
                    ch.endurance,
                    ch.max_endurance,
                    ch.lifeshield,
                    ch.exp as i64,
                    ch.exp_used as i64,
                    ch.mil_exp as i64,
                    ch.gold as i64,
                    ch.x,
                    ch.y,
                    ch.sprite as i64,
                    ch.dir as i32,
                    now,
                    legacy_chr,
                    legacy_item,
                    legacy_ppd,
                    legacy_area
                ],
            )
            .map_err(|e| format!("upsert_imported_character failed: {e}"))?;
        Ok(())
    }

    pub fn upsert_legacy_storage(&self, id: i64, content: &[u8]) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT INTO legacy_storage (id, content) VALUES (?1, ?2)
                 ON CONFLICT(id) DO UPDATE SET content = excluded.content",
                params![id, content],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn upsert_legacy_clanlog(
        &self,
        id: i64,
        time: i64,
        clan: i64,
        serial: i64,
        char_id: i64,
        prio: i64,
        content: &str,
    ) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT INTO legacy_clanlog (id, time, clan, serial, char_id, prio, content)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                 ON CONFLICT(id) DO UPDATE SET content = excluded.content",
                params![id, time, clan, serial, char_id, prio, content],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn set_admin(&self, char_name: &str, is_admin: bool) -> Result<bool, String> {
        let updated = self
            .conn
            .execute(
                "UPDATE accounts SET is_admin = ?1
                 WHERE id IN (SELECT account_id FROM characters WHERE name = ?2)",
                params![is_admin as i32, char_name],
            )
            .map_err(|e| e.to_string())?;
        Ok(updated > 0)
    }

    /// Create a consistent SQLite snapshot using `VACUUM INTO`.
    pub fn backup_to<P: AsRef<Path>>(&self, dest: P) -> Result<(), String> {
        let path_str = dest.as_ref().to_string_lossy().replace('\'', "''");
        let _ = std::fs::remove_file(dest.as_ref());
        self.conn
            .execute(&format!("VACUUM INTO '{path_str}'"), [])
            .map_err(|e| format!("sqlite backup failed: {e}"))?;
        Ok(())
    }

    pub fn create_clan(&self, leader_id: i64, name: &str) -> Result<u8, String> {
        let nm = name.trim();
        if nm.len() < 3 || nm.len() > 24 {
            return Err("Clan name must be 3-24 characters.".into());
        }
        self.conn
            .execute(
                "INSERT INTO clans (name, leader_id, created_at) VALUES (?1, ?2, ?3)",
                params![nm, leader_id, unix_now()],
            )
            .map_err(|e| format!("Could not create clan '{nm}': {e}"))?;
        let cid = self.conn.last_insert_rowid();
        self.conn
            .execute(
                "INSERT OR REPLACE INTO clan_members (char_id, clan_id, rank) VALUES (?1, ?2, 4)",
                params![leader_id, cid],
            )
            .map_err(|e| e.to_string())?;
        Ok(cid.clamp(1, 250) as u8)
    }

    pub fn join_clan(&self, char_id: i64, name: &str) -> Result<u8, String> {
        let cid: Option<i64> = self
            .conn
            .query_row("SELECT id FROM clans WHERE name = ?1", params![name.trim()], |r| r.get(0))
            .optional()
            .map_err(|e| e.to_string())?;
        let Some(cid) = cid else {
            return Err(format!("Clan '{name}' not found."));
        };
        self.conn
            .execute(
                "INSERT OR REPLACE INTO clan_members (char_id, clan_id, rank) VALUES (?1, ?2, 0)",
                params![char_id, cid],
            )
            .map_err(|e| e.to_string())?;
        Ok(cid.clamp(1, 250) as u8)
    }

    pub fn leave_clan(&self, char_id: i64) -> Result<(), String> {
        self.conn
            .execute("DELETE FROM clan_members WHERE char_id = ?1", params![char_id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn get_char_clan_id(&self, char_id: i64) -> Result<u8, String> {
        let cid: Option<i64> = self
            .conn
            .query_row(
                "SELECT clan_id FROM clan_members WHERE char_id = ?1",
                params![char_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        Ok(cid.map(|v| v.clamp(0, 250) as u8).unwrap_or(0))
    }

    pub fn get_clan_info(&self, clan_id: i64) -> Result<Option<ClanInfo>, String> {
        let row: Option<(i64, String, i64)> = self
            .conn
            .query_row(
                "SELECT id, name, leader_id FROM clans WHERE id = ?1",
                params![clan_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        let Some((id, name, leader_id)) = row else {
            return Ok(None);
        };
        let mut stmt = self
            .conn
            .prepare(
                "SELECT c.name, m.rank FROM clan_members m
                 JOIN characters c ON c.id = m.char_id
                 WHERE m.clan_id = ?1 ORDER BY m.rank DESC, c.name ASC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i32>(1)?)))
            .map_err(|e| e.to_string())?;
        let mut members = Vec::new();
        for m in rows {
            members.push(m.map_err(|e| e.to_string())?);
        }
        Ok(Some(ClanInfo { id, name, leader_id, members }))
    }

    pub fn send_mail(&self, from_name: &str, to_name: &str, content: &str) -> Result<(), String> {
        let to = to_name.trim();
        let body = content.trim();
        if to.is_empty() || body.is_empty() {
            return Err("Recipient and message cannot be empty.".into());
        }
        self.conn
            .execute(
                "INSERT INTO mail (to_name, from_name, content, created_at) VALUES (?1, ?2, ?3, ?4)",
                params![to, from_name, body, unix_now()],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn list_mail(&self, to_name: &str) -> Result<Vec<MailEntry>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, from_name, content, created_at FROM mail
                 WHERE to_name = ?1 ORDER BY id DESC LIMIT 20",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![to_name.trim()], |r| {
                Ok(MailEntry {
                    id: r.get(0)?,
                    sender: r.get(1)?,
                    content: r.get(2)?,
                    created_at: r.get(3)?,
                })
            })
            .map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| e.to_string())?);
        }
        Ok(out)
    }

    pub fn clear_mail(&self, to_name: &str) -> Result<usize, String> {
        self.conn
            .execute("DELETE FROM mail WHERE to_name = ?1", params![to_name.trim()])
            .map_err(|e| e.to_string())
    }

    pub fn upsert_legacy_constant(&self, name: &str, val: i64) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT INTO legacy_constants (name, val) VALUES (?1, ?2)
                 ON CONFLICT(name) DO UPDATE SET val = excluded.val",
                params![name, val],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    fn seed_account(&self, acct: SeedAccount<'_>) -> Result<(), String> {
        let SeedAccount {
            name,
            password,
            email,
            class_id,
            level,
            hp,
            mana,
            gold,
            sprite,
            is_admin,
        } = acct;
        let exists: Option<i64> = self
            .conn
            .query_row("SELECT id FROM characters WHERE name = ?1", params![name], |r| r.get(0))
            .optional()
            .map_err(|e| e.to_string())?;
        if exists.is_some() {
            return Ok(());
        }
        let now = unix_now();
        let hash = hash_password(name, password);
        let vip_end = now + 365 * 24 * 3600;
        self.conn
            .execute(
                "INSERT INTO accounts (email, password_hash, is_admin, paid_till, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![email, hash, is_admin as i32, vip_end, now],
            )
            .map_err(|e| e.to_string())?;
        let acc_id = self.conn.last_insert_rowid();
        self.conn
            .execute(
                "INSERT INTO characters (
                    account_id, name, class_id, level, hp, max_hp, mana, max_mana,
                    endurance, max_endurance, lifeshield, exp, exp_used, mil_exp, gold,
                    x, y, sprite, dir, updated_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?5, ?6, ?6, 12, 12, 0, 0, 0, 0, ?7, 126, 178, ?8, 2, ?9)",
                params![acc_id, name, class_id, level, hp, mana, gold, sprite, now],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }
}

impl Store for SqliteStore {
    fn authenticate(
        &self,
        char_name: &str,
        password: &str,
    ) -> Result<Option<(AccountRecord, CharacterRecord)>, String> {
        let row = self
            .conn
            .query_row(
                "SELECT a.id, a.email, a.password_hash, a.is_admin, a.paid_till,
                        c.id, c.name, c.class_id, c.level, c.hp, c.max_hp, c.mana, c.max_mana,
                        c.endurance, c.max_endurance, c.lifeshield, c.exp, c.exp_used, c.mil_exp,
                        c.gold, c.x, c.y, c.sprite, c.dir,
                        c.skills_toml, c.inventory_toml, c.legacy_chr, c.legacy_item,
                        c.area_id, c.bank_gold, c.depot_toml, c.prof_toml, c.shrine_toml, c.legacy_ppd
                 FROM characters c
                 JOIN accounts a ON a.id = c.account_id
                 WHERE c.name = ?1",
                params![char_name],
                |r| {
                    let stored_hash: String = r.get(2)?;
                    let is_admin: i32 = r.get(3)?;
                    let acc = AccountRecord {
                        id: r.get(0)?,
                        email: r.get(1)?,
                        is_admin: is_admin != 0,
                        paid_till: r.get(4)?,
                    };
                    let class_id: i32 = r.get(7)?;
                    let level: i32 = r.get(8)?;
                    let skills_toml: Option<String> = r.get(24)?;
                    let inv_toml: Option<String> = r.get(25)?;
                    let legacy_chr: Option<Vec<u8>> = r.get(26)?;
                    let legacy_item: Option<Vec<u8>> = r.get(27)?;
                    let area_id: i64 = r.get(28)?;
                    let bank_gold: i64 = r.get(29)?;
                    let depot_toml: Option<String> = r.get(30)?;
                    let prof_toml: Option<String> = r.get(31)?;
                    let shrine_toml: Option<String> = r.get(32)?;
                    let legacy_ppd: Option<Vec<u8>> = r.get(33)?;

                    let (shrine_used, shrine_continuity) = if let Some(ref s) = shrine_toml {
                        let mut arr = [0u32; 8];
                        if let Ok(st) = toml::from_str::<StoredShrines>(s) {
                            let n = st.used.len().min(8);
                            arr[..n].copy_from_slice(&st.used[..n]);
                            (arr, st.continuity)
                        } else {
                            (arr, 100)
                        }
                    } else {
                        ([0u32; 8], 100)
                    };

                    let prof = if let Some(ref s) = prof_toml {
                        let mut arr = [0u8; P_MAX];
                        if let Ok(st) = toml::from_str::<StoredProf>(s) {
                            let n = st.levels.len().min(P_MAX);
                            arr[..n].copy_from_slice(&st.levels[..n]);
                        }
                        arr
                    } else if let Some(ref chr_b) = legacy_chr {
                        let mut arr = [0u8; P_MAX];
                        if chr_b.len() >= 1092 {
                            arr.copy_from_slice(&chr_b[1072..1092]);
                        }
                        arr
                    } else {
                        [0u8; P_MAX]
                    };

                    let base_values = if let Some(ref s) = skills_toml {
                        toml::from_str::<StoredSkills>(s)
                            .ok()
                            .filter(|st| st.values.len() == V_MAX)
                            .map(|st| {
                                let mut arr = [0i16; V_MAX];
                                arr.copy_from_slice(&st.values);
                                arr
                            })
                            .unwrap_or_else(|| default_class_skills(class_id, level))
                    } else if let Some(ref chr_b) = legacy_chr {
                        decode_legacy_skills(chr_b)
                            .unwrap_or_else(|| default_class_skills(class_id, level))
                    } else {
                        default_class_skills(class_id, level)
                    };

                    let (inventory, citem, has_saved_inventory) = if let Some(ref s) = inv_toml {
                        if let Ok(st) = toml::from_str::<StoredInventory>(s) {
                            let mut slots = vec![None; INVENTORYSIZE];
                            for entry in st.entries {
                                if entry.slot < INVENTORYSIZE {
                                    slots[entry.slot] = Some(entry.item);
                                }
                            }
                            (slots, st.citem, true)
                        } else {
                            (vec![None; INVENTORYSIZE], None, false)
                        }
                    } else if let (Some(ref chr_b), Some(ref itm_b)) = (legacy_chr, legacy_item) {
                        if chr_b.len() >= 1092 && !itm_b.is_empty() {
                            let (slots, ci) = decode_legacy_inventory(chr_b, itm_b);
                            let any_item = slots.iter().any(|o| o.is_some()) || ci.is_some();
                            (slots, ci, any_item)
                        } else {
                            (vec![None; INVENTORYSIZE], None, false)
                        }
                    } else {
                        (vec![None; INVENTORYSIZE], None, false)
                    };

                    let depot = if let Some(ref s) = depot_toml {
                        let mut slots = vec![None; MAXDEPOT];
                        if let Ok(st) = toml::from_str::<StoredDepot>(s) {
                            for entry in st.entries {
                                if entry.slot < MAXDEPOT {
                                    slots[entry.slot] = Some(entry.item);
                                }
                            }
                        }
                        slots
                    } else if let Some(ref ppd_b) = legacy_ppd {
                        decode_legacy_depot(ppd_b).unwrap_or_else(|| vec![None; MAXDEPOT])
                    } else {
                        vec![None; MAXDEPOT]
                    };

                    let ch = CharacterRecord {
                        id: r.get(5)?,
                        account_id: acc.id,
                        name: r.get(6)?,
                        class_id,
                        level,
                        hp: r.get(9)?,
                        max_hp: r.get(10)?,
                        mana: r.get(11)?,
                        max_mana: r.get(12)?,
                        endurance: r.get(13)?,
                        max_endurance: r.get(14)?,
                        lifeshield: r.get(15)?,
                        exp: r.get::<_, i64>(16)? as u32,
                        exp_used: r.get::<_, i64>(17)? as u32,
                        mil_exp: r.get::<_, i64>(18)? as u32,
                        gold: r.get::<_, i64>(19)? as u32,
                        x: r.get(20)?,
                        y: r.get(21)?,
                        sprite: r.get::<_, i64>(22)? as u32,
                        dir: r.get::<_, i32>(23)? as u8,
                        is_admin: is_admin != 0,
                        base_values,
                        eff_values: base_values,
                        inventory,
                        citem,
                        speed_mode: 0,
                        fight_mode: 0,
                        has_saved_inventory,
                        area_id: area_id.max(1) as u16,
                        bank_gold: bank_gold.max(0) as u32,
                        depot,
                        prof,
                        shrine_used,
                        shrine_continuity,
                        clan_id: 0,
                    };
                    Ok((stored_hash, acc, ch))
                },
            )
            .optional()
            .map_err(|e| format!("auth query failed: {e}"))?;

        let Some((stored_hash, acc, ch)) = row else {
            return Ok(None);
        };
        if stored_hash != hash_password(&ch.name, password) {
            return Ok(None);
        }
        Ok(Some((acc, ch)))
    }

    fn create_character(
        &self,
        char_name: &str,
        password: &str,
        email: &str,
        class_id: i32,
        female: bool,
    ) -> Result<i64, String> {
        let name = char_name.trim();
        if name.len() < 3 || name.len() > 24 || !name.chars().all(|c| c.is_ascii_alphanumeric()) {
            return Err("Character name must be 3-24 alphanumeric characters.".into());
        }
        if password.len() < 4 || password.len() > 16 {
            return Err("Password must be 4-16 characters.".into());
        }
        let exists: Option<i64> = self
            .conn
            .query_row("SELECT id FROM characters WHERE name = ?1", params![name], |r| r.get(0))
            .optional()
            .map_err(|e| e.to_string())?;
        if exists.is_some() {
            return Err(format!("Character '{name}' already exists."));
        }
        let now = unix_now();
        let rates = self.load_rates()?;
        let paid_till = if rates.auto_vip { now + 365 * 24 * 3600 } else { now };
        let hash = hash_password(name, password);
        self.conn
            .execute(
                "INSERT INTO accounts (email, password_hash, is_admin, paid_till, created_at) VALUES (?1, ?2, 0, ?3, ?4)",
                params![email.trim(), hash, paid_till, now],
            )
            .map_err(|e| e.to_string())?;
        let acc_id = self.conn.last_insert_rowid();
        let (hp, mana, sprite) = match (class_id, female) {
            (2, false) => (22, 32, 76u32), // Mage M
            (2, true) => (22, 32, 76u32),  // Mage F
            (_, true) => (30, 12, 86u32),  // Warrior F
            _ => (30, 12, 86u32),          // Warrior M
        };
        self.conn
            .execute(
                "INSERT INTO characters (
                    account_id, name, class_id, level, hp, max_hp, mana, max_mana,
                    endurance, max_endurance, lifeshield, exp, exp_used, mil_exp, gold,
                    x, y, sprite, dir, updated_at
                 ) VALUES (?1, ?2, ?3, 1, ?4, ?4, ?5, ?5, 12, 12, 0, 0, 0, 0, 50, 126, 178, ?6, 2, ?7)",
                params![acc_id, name, class_id, hp, mana, sprite, now],
            )
            .map_err(|e| e.to_string())?;
        Ok(self.conn.last_insert_rowid())
    }

    fn delete_character(&self, char_name: &str, password: &str) -> Result<bool, String> {
        let Some((acc, _)) = self.authenticate(char_name, password)? else {
            return Ok(false);
        };
        self.conn
            .execute("DELETE FROM accounts WHERE id = ?1", params![acc.id])
            .map_err(|e| e.to_string())?;
        Ok(true)
    }

    fn save_character(&self, ch: &CharacterRecord) -> Result<(), String> {
        let skills_toml =
            toml::to_string(&StoredSkills { values: ch.base_values.to_vec() }).unwrap_or_default();
        let entries: Vec<StoredInvEntry> = ch
            .inventory
            .iter()
            .enumerate()
            .filter_map(|(slot, opt)| {
                opt.as_ref().map(|item| StoredInvEntry { slot, item: item.clone() })
            })
            .collect();
        let inv_toml = toml::to_string(&StoredInventory { entries, citem: ch.citem.clone() })
            .unwrap_or_default();
        let depot_entries: Vec<StoredInvEntry> = ch
            .depot
            .iter()
            .enumerate()
            .filter_map(|(slot, opt)| {
                opt.as_ref().map(|item| StoredInvEntry { slot, item: item.clone() })
            })
            .collect();
        let depot_toml =
            toml::to_string(&StoredDepot { entries: depot_entries }).unwrap_or_default();
        let prof_toml =
            toml::to_string(&StoredProf { levels: ch.prof.to_vec() }).unwrap_or_default();
        let shrine_toml = toml::to_string(&StoredShrines {
            used: ch.shrine_used.to_vec(),
            continuity: ch.shrine_continuity,
        })
        .unwrap_or_default();

        self.conn
            .execute(
                "UPDATE characters SET
                    level = ?1, hp = ?2, max_hp = ?3, mana = ?4, max_mana = ?5,
                    endurance = ?6, max_endurance = ?7, lifeshield = ?8,
                    exp = ?9, exp_used = ?10, mil_exp = ?11, gold = ?12,
                    x = ?13, y = ?14, dir = ?15, updated_at = ?16,
                    skills_toml = ?17, inventory_toml = ?18,
                    area_id = ?19, bank_gold = ?20, depot_toml = ?21, prof_toml = ?22,
                    shrine_toml = ?23
                 WHERE id = ?24",
                params![
                    ch.level,
                    ch.hp,
                    ch.max_hp,
                    ch.mana,
                    ch.max_mana,
                    ch.endurance,
                    ch.max_endurance,
                    ch.lifeshield,
                    ch.exp as i64,
                    ch.exp_used as i64,
                    ch.mil_exp as i64,
                    ch.gold as i64,
                    ch.x,
                    ch.y,
                    ch.dir as i32,
                    unix_now(),
                    skills_toml,
                    inv_toml,
                    ch.area_id as i64,
                    ch.bank_gold as i64,
                    depot_toml,
                    prof_toml,
                    shrine_toml,
                    ch.id
                ],
            )
            .map_err(|e| format!("save_character failed: {e}"))?;
        Ok(())
    }

    fn load_rates(&self) -> Result<WorldRates, String> {
        let row = self
            .conn
            .query_row(
                "SELECT exp_multiplier, gold_multiplier, military_multiplier, player_speed_bonus, skill_max, auto_vip, no_fog_of_war
                 FROM world_rates WHERE id = 1",
                [],
                |r| {
                    Ok(WorldRates {
                        exp_multiplier: r.get::<_, i64>(0)? as u32,
                        gold_multiplier: r.get::<_, i64>(1)? as u32,
                        military_multiplier: r.get::<_, i64>(2)? as u32,
                        player_speed_bonus: r.get::<_, i64>(3)? as u32,
                        skill_max: r.get::<_, i64>(4)? as u32,
                        auto_vip: r.get::<_, i32>(5)? != 0,
                        no_fog_of_war: r.get::<_, i32>(6)? != 0,
                    })
                },
            )
            .optional()
            .map_err(|e| e.to_string())?;
        let mut rates = row.unwrap_or_default();
        rates.clamp_all();
        Ok(rates)
    }

    fn save_rates(&self, rates: &WorldRates) -> Result<(), String> {
        let mut r = *rates;
        r.clamp_all();
        self.conn
            .execute(
                "UPDATE world_rates SET
                    exp_multiplier = ?1, gold_multiplier = ?2, military_multiplier = ?3,
                    player_speed_bonus = ?4, skill_max = ?5, auto_vip = ?6, no_fog_of_war = ?7
                 WHERE id = 1",
                params![
                    r.exp_multiplier as i64,
                    r.gold_multiplier as i64,
                    r.military_multiplier as i64,
                    r.player_speed_bonus as i64,
                    r.skill_max as i64,
                    r.auto_vip as i32,
                    r.no_fog_of_war as i32
                ],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    fn load_flags(&self, char_id: i64) -> Result<HashSet<String>, String> {
        let mut stmt = self
            .conn
            .prepare("SELECT flag FROM char_flags WHERE char_id = ?1")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![char_id], |r| r.get::<_, String>(0))
            .map_err(|e| e.to_string())?;
        let mut set = HashSet::new();
        for f in rows {
            set.insert(f.map_err(|e| e.to_string())?);
        }
        Ok(set)
    }

    fn add_flag(&self, char_id: i64, flag: &str) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT OR IGNORE INTO char_flags (char_id, flag) VALUES (?1, ?2)",
                params![char_id, flag],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    fn get_quest_state(&self, char_id: i64, quest_id: &str) -> Result<QuestState, String> {
        Ok(self.get_quest_progress(char_id, quest_id)?.0)
    }

    fn set_quest_state(
        &self,
        char_id: i64,
        quest_id: &str,
        state: QuestState,
    ) -> Result<(), String> {
        self.set_quest_progress(char_id, quest_id, state, 0)
    }

    fn get_quest_progress(
        &self,
        char_id: i64,
        quest_id: &str,
    ) -> Result<(QuestState, u32), String> {
        let val: Option<(String, i64)> = self
            .conn
            .query_row(
                "SELECT state, progress FROM quest_progress WHERE char_id = ?1 AND quest_id = ?2",
                params![char_id, quest_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        Ok(match val {
            Some((s, p)) => {
                let st = match s.as_str() {
                    "active" => QuestState::Active,
                    "completed" => QuestState::Completed,
                    _ => QuestState::NotStarted,
                };
                (st, p.max(0) as u32)
            }
            None => (QuestState::NotStarted, 0),
        })
    }

    fn set_quest_progress(
        &self,
        char_id: i64,
        quest_id: &str,
        state: QuestState,
        progress: u32,
    ) -> Result<(), String> {
        let s = match state {
            QuestState::NotStarted => "not_started",
            QuestState::Active => "active",
            QuestState::Completed => "completed",
        };
        self.conn
            .execute(
                "INSERT INTO quest_progress (char_id, quest_id, state, progress, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(char_id, quest_id) DO UPDATE SET state = excluded.state, progress = excluded.progress, updated_at = excluded.updated_at",
                params![char_id, quest_id, s, progress as i64, unix_now()],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    fn seed_defaults(&self) -> Result<(), String> {
        // Dedicated QA accounts matching AGENTS.md
        self.seed_account(SeedAccount {
            name: "QATest",
            password: "qatest",
            email: "qa@local",
            class_id: 1,
            level: 10,
            hp: 42,
            mana: 16,
            gold: 250,
            sprite: 86,
            is_admin: true,
        })?;
        self.seed_account(SeedAccount {
            name: "QAMage",
            password: "qamage",
            email: "qamage@local",
            class_id: 2,
            level: 23,
            hp: 22,
            mana: 32,
            gold: 526,
            sprite: 76,
            is_admin: true,
        })?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sqlite_auth_create_delete_and_rates() {
        let store = SqliteStore::open_in_memory().unwrap();
        store.seed_defaults().unwrap();

        let (acc, ch) = store.authenticate("QAMage", "qamage").unwrap().unwrap();
        assert!(acc.is_admin);
        assert_eq!(ch.level, 23);
        assert!(store.authenticate("QAMage", "wrong").unwrap().is_none());

        let rates = store.load_rates().unwrap();
        assert_eq!(rates, WorldRates::default());
        assert_eq!(rates.exp_multiplier, 1);
        assert_eq!(rates.skill_max, 500);
        assert!(rates.auto_vip);

        let mut updated = rates;
        updated.exp_multiplier = 25;
        updated.auto_vip = false;
        store.save_rates(&updated).unwrap();
        assert_eq!(store.load_rates().unwrap(), updated);

        let cid = store.create_character("HeroOne", "secret1", "h@local", 1, false).unwrap();
        assert!(cid > 0);
        let (_, mut hero) = store.authenticate("heroone", "secret1").unwrap().unwrap();
        hero.base_values[astonia_proto::V_ATTACK] = 17;
        hero.inventory[astonia_proto::WN_RHAND] = Some(ItemInstance {
            template_key: "sword1q1".into(),
            name: "Sword".into(),
            sprite: 10200,
            flags: astonia_proto::IF_TAKE | astonia_proto::IF_WNRHAND,
            ..ItemInstance::default()
        });
        hero.area_id = 3;
        hero.bank_gold = 1234;
        hero.prof[astonia_proto::P_ATHLETE] = 5;
        hero.shrine_used[0] = 0x05;
        hero.shrine_continuity = 85;
        hero.depot[0] = Some(ItemInstance {
            template_key: "healing_potion1".into(),
            name: "Healing Potion".into(),
            sprite: 10292,
            flags: astonia_proto::IF_TAKE,
            ..ItemInstance::default()
        });
        store.save_character(&hero).unwrap();
        let (_, reloaded) = store.authenticate("HeroOne", "secret1").unwrap().unwrap();
        assert_eq!(reloaded.base_values[astonia_proto::V_ATTACK], 17);
        assert_eq!(reloaded.area_id, 3);
        assert_eq!(reloaded.bank_gold, 1234);
        assert_eq!(reloaded.prof[astonia_proto::P_ATHLETE], 5);
        assert_eq!(reloaded.shrine_used[0], 0x05);
        assert_eq!(reloaded.shrine_continuity, 85);
        store.set_quest_progress(reloaded.id, "bear_hunt", QuestState::Active, 3).unwrap();
        assert_eq!(
            store.get_quest_progress(reloaded.id, "bear_hunt").unwrap(),
            (QuestState::Active, 3)
        );

        let clan_id = store.create_clan(reloaded.id, "IronGuard").unwrap();
        assert_eq!(store.get_char_clan_id(reloaded.id).unwrap(), clan_id);
        let cinfo = store.get_clan_info(clan_id as i64).unwrap().unwrap();
        assert_eq!(cinfo.name, "IronGuard");
        assert_eq!(cinfo.members.len(), 1);
        store.leave_clan(reloaded.id).unwrap();
        assert_eq!(store.get_char_clan_id(reloaded.id).unwrap(), 0);

        store.send_mail("Alice", "HeroOne", "Meet at Aston!").unwrap();
        let inbox = store.list_mail("heroone").unwrap();
        assert_eq!(inbox.len(), 1);
        assert_eq!(inbox[0].content, "Meet at Aston!");
        assert_eq!(store.clear_mail("HeroOne").unwrap(), 1);
        assert!(store.list_mail("HeroOne").unwrap().is_empty());
        assert_eq!(reloaded.depot[0].as_ref().map(|i| i.sprite), Some(10292));
        assert_eq!(
            reloaded.inventory[astonia_proto::WN_RHAND].as_ref().map(|i| i.sprite),
            Some(10200)
        );
        assert!(reloaded.has_saved_inventory);
        assert!(store.delete_character("HeroOne", "secret1").unwrap());
        assert!(store.authenticate("HeroOne", "secret1").unwrap().is_none());
    }

    #[test]
    fn authenticate_bootstraps_depot_from_legacy_ppd() {
        let store = SqliteStore::open_in_memory().unwrap();
        store.create_character("LegacyHero", "pw123", "l@h.com", 1, false).unwrap();
        let mut payload = vec![0u8; crate::items::ITEM_DISK32_SIZE];
        payload[0..8].copy_from_slice(&astonia_proto::IF_TAKE.to_le_bytes());
        payload[8..14].copy_from_slice(b"Dagger");
        payload[220..224].copy_from_slice(&10205u32.to_le_bytes());
        let mut tlv = Vec::new();
        tlv.extend_from_slice(&crate::items::DRD_DEPOT_PPD.to_le_bytes());
        tlv.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        tlv.extend_from_slice(&payload);
        store
            .conn
            .execute(
                "UPDATE characters SET depot_toml = NULL, legacy_ppd = ?1 WHERE name = 'LegacyHero'",
                params![tlv],
            )
            .unwrap();

        let (_, ch) = store.authenticate("LegacyHero", "pw123").unwrap().unwrap();
        assert_eq!(ch.depot[0].as_ref().map(|i| i.name.as_str()), Some("Dagger"));
        assert_eq!(ch.depot[0].as_ref().map(|i| i.sprite), Some(10205));
    }
}
