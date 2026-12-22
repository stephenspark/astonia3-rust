//! SQLite persistence layer (WAL mode, zero domains/shards/mirrors).
//! Abstracted behind `Store` so Postgres can be added later without touching gameplay code.

use std::collections::HashSet;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use astonia_proto::WorldRates;
use rusqlite::{params, Connection, OptionalExtension};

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
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuestState {
    NotStarted,
    Active,
    Completed,
}

pub trait Store {
    fn authenticate(&self, char_name: &str, password: &str) -> Result<Option<(AccountRecord, CharacterRecord)>, String>;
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
    fn set_quest_state(&self, char_id: i64, quest_id: &str, state: QuestState) -> Result<(), String>;
    fn seed_defaults(&self) -> Result<(), String>;
}

pub struct SqliteStore {
    conn: Connection,
}

fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Lightweight deterministic salted hash for local SQLite accounts.
/// Keeps zero external crypto dependencies during Phase 1.
fn hash_password(name: &str, password: &str) -> String {
    let salt = name.to_ascii_lowercase();
    let mut h1: u64 = 0xcbf29ce484222325;
    let mut h2: u64 = 0x84222325cbf29ce4;
    for b in salt.bytes().chain([b':']).chain(password.bytes()) {
        h1 ^= b as u64;
        h1 = h1.wrapping_mul(0x100000001b3);
        h2 = h2.wrapping_add(b as u64).rotate_left(7).wrapping_mul(0x9e3779b97f4a7c15);
    }
    format!("{h1:016x}{h2:016x}")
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
        let conn = Connection::open_in_memory().map_err(|e| format!("sqlite mem open failed: {e}"))?;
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
                    auto_vip            INTEGER NOT NULL DEFAULT 1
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

                INSERT OR IGNORE INTO world_rates (
                    id, exp_multiplier, gold_multiplier, military_multiplier,
                    player_speed_bonus, skill_max, auto_vip
                ) VALUES (1, 1, 1, 1, 0, 500, 1);
                ",
            )
            .map_err(|e| format!("sqlite schema init failed: {e}"))?;

        // Safe additive migrations for existing SQLite databases to preserve legacy MariaDB blobs.
        for ddl in [
            "ALTER TABLE characters ADD COLUMN legacy_chr BLOB",
            "ALTER TABLE characters ADD COLUMN legacy_item BLOB",
            "ALTER TABLE characters ADD COLUMN legacy_ppd BLOB",
            "ALTER TABLE characters ADD COLUMN legacy_area INTEGER NOT NULL DEFAULT 1",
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

    fn seed_account(
        &self,
        name: &str,
        password: &str,
        email: &str,
        class_id: i32,
        level: i32,
        hp: i32,
        mana: i32,
        gold: u32,
        sprite: u32,
        is_admin: bool,
    ) -> Result<(), String> {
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
    fn authenticate(&self, char_name: &str, password: &str) -> Result<Option<(AccountRecord, CharacterRecord)>, String> {
        let row = self
            .conn
            .query_row(
                "SELECT a.id, a.email, a.password_hash, a.is_admin, a.paid_till,
                        c.id, c.name, c.class_id, c.level, c.hp, c.max_hp, c.mana, c.max_mana,
                        c.endurance, c.max_endurance, c.lifeshield, c.exp, c.exp_used, c.mil_exp,
                        c.gold, c.x, c.y, c.sprite, c.dir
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
                    let ch = CharacterRecord {
                        id: r.get(5)?,
                        account_id: acc.id,
                        name: r.get(6)?,
                        class_id: r.get(7)?,
                        level: r.get(8)?,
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
        self.conn
            .execute(
                "UPDATE characters SET
                    level = ?1, hp = ?2, max_hp = ?3, mana = ?4, max_mana = ?5,
                    endurance = ?6, max_endurance = ?7, lifeshield = ?8,
                    exp = ?9, exp_used = ?10, mil_exp = ?11, gold = ?12,
                    x = ?13, y = ?14, dir = ?15, updated_at = ?16
                 WHERE id = ?17",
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
                "SELECT exp_multiplier, gold_multiplier, military_multiplier, player_speed_bonus, skill_max, auto_vip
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
                    player_speed_bonus = ?4, skill_max = ?5, auto_vip = ?6
                 WHERE id = 1",
                params![
                    r.exp_multiplier as i64,
                    r.gold_multiplier as i64,
                    r.military_multiplier as i64,
                    r.player_speed_bonus as i64,
                    r.skill_max as i64,
                    r.auto_vip as i32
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
        let val: Option<String> = self
            .conn
            .query_row(
                "SELECT state FROM quest_progress WHERE char_id = ?1 AND quest_id = ?2",
                params![char_id, quest_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        Ok(match val.as_deref() {
            Some("active") => QuestState::Active,
            Some("completed") => QuestState::Completed,
            _ => QuestState::NotStarted,
        })
    }

    fn set_quest_state(&self, char_id: i64, quest_id: &str, state: QuestState) -> Result<(), String> {
        let s = match state {
            QuestState::NotStarted => "not_started",
            QuestState::Active => "active",
            QuestState::Completed => "completed",
        };
        self.conn
            .execute(
                "INSERT INTO quest_progress (char_id, quest_id, state, updated_at)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(char_id, quest_id) DO UPDATE SET state = excluded.state, updated_at = excluded.updated_at",
                params![char_id, quest_id, s, unix_now()],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    fn seed_defaults(&self) -> Result<(), String> {
        // Dedicated QA accounts matching AGENTS.md
        self.seed_account("QATest", "qatest", "qa@local", 1, 10, 42, 16, 250, 86, true)?;
        self.seed_account("QAMage", "qamage", "qamage@local", 2, 23, 22, 32, 526, 76, true)?;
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
        assert!(store.authenticate("heroone", "secret1").unwrap().is_some());
        assert!(store.delete_character("HeroOne", "secret1").unwrap());
        assert!(store.authenticate("HeroOne", "secret1").unwrap().is_none());
    }
}
