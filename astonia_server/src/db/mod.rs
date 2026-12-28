//! SQLite persistence layer (WAL mode, zero domains/shards/mirrors).
//! Abstracted behind `Store` so Postgres can be added later without touching gameplay code.

mod social;
mod store;

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use argon2::Argon2;
use argon2::password_hash::phc::PasswordHash;
use argon2::password_hash::{PasswordHasher, PasswordVerifier};
use astonia_proto::{INVENTORYSIZE, MAXDEPOT, P_MAX, V_MAX, WorldRates};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use subtle::ConstantTimeEq;

use crate::items::{ItemInstance, default_class_skills};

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

type AsyncCharSaver = Box<dyn Fn(&CharacterRecord) + Send + Sync>;

static CHAR_SAVE_EPOCHS: OnceLock<Mutex<HashMap<i64, u64>>> = OnceLock::new();
static ASYNC_CHAR_SAVER: OnceLock<AsyncCharSaver> = OnceLock::new();

pub(crate) fn save_epoch_table() -> &'static Mutex<HashMap<i64, u64>> {
    CHAR_SAVE_EPOCHS.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Reserve the next monotonic save epoch for `char_id` before queuing an async autosave.
pub fn next_char_save_epoch(char_id: i64) -> u64 {
    let mut guard = save_epoch_table().lock().unwrap_or_else(|e| e.into_inner());
    let entry = guard.entry(char_id).or_insert(0);
    *entry = entry.wrapping_add(1);
    *entry
}

/// Register the server's background `DbWorker` callback so all runtime character saves execute
/// asynchronously off the 60 Hz tick thread.
pub fn register_async_char_saver<F: Fn(&CharacterRecord) + Send + Sync + 'static>(f: F) {
    let _ = ASYNC_CHAR_SAVER.set(Box::new(f));
}

/// Queue an async character save when the server's `DbWorker` is registered, or fall back to
/// synchronous `store.save_character(ch)` in unit tests.
pub fn save_character_async_or_sync(store: &SqliteStore, ch: &CharacterRecord) {
    if let Some(saver) = ASYNC_CHAR_SAVER.get() {
        saver(ch);
    } else {
        let _ = store.save_character(ch);
    }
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
    pub vault_gold: u32,
    pub jewels: u32,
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
    pub clan_id: i64,
    pub companion_kind: u8,
    pub companion_stance: u8,
    pub rest_area: u16,
    pub rest_x: i32,
    pub rest_y: i32,
    pub auto_loot: u8,
    pub is_female: bool,
    pub c1: u16,
    pub c2: u16,
    pub c3: u16,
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
    #[allow(dead_code)]
    fn get_quest_state(&self, char_id: i64, quest_id: &str) -> Result<QuestState, String>;
    #[allow(dead_code)]
    fn set_quest_state(
        &self,
        char_id: i64,
        quest_id: &str,
        state: QuestState,
    ) -> Result<(), String>;
    fn load_all_quest_progress(
        &self,
        char_id: i64,
    ) -> Result<HashMap<String, (QuestState, u32)>, String>;
    #[allow(dead_code)]
    fn get_quest_progress(&self, char_id: i64, quest_id: &str)
    -> Result<(QuestState, u32), String>;
    fn set_quest_progress(
        &self,
        char_id: i64,
        quest_id: &str,
        state: QuestState,
        progress: u32,
    ) -> Result<(), String>;
    fn seed_qa_accounts(&self, qa_password: &str, qa_mage_password: &str) -> Result<(), String>;
}

pub struct SqliteStore {
    conn: Connection,
}

fn unix_now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

/// Hash a password with Argon2id and a 16-byte CSPRNG salt (PHC string format).
pub(crate) fn hash_password(password: &str) -> Result<String, String> {
    let mut salt_bytes = [0u8; 16];
    getrandom::fill(&mut salt_bytes).map_err(|e| format!("CSPRNG failed: {e}"))?;
    Argon2::default()
        .hash_password_with_salt(password.as_bytes(), &salt_bytes)
        .map(|h| h.to_string())
        .map_err(|e| format!("password hashing failed: {e}"))
}

/// Legacy Phase 1 hash kept strictly for one-time transparent upgrade of pre-existing local DBs.
fn legacy_hash_password(name: &str, password: &str) -> String {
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

/// Verify a password against a stored hash. Returns `(is_valid, needs_rehash)`.
pub(crate) fn verify_password(name: &str, password: &str, stored_hash: &str) -> (bool, bool) {
    if stored_hash.starts_with("$argon2") {
        let Ok(parsed) = PasswordHash::new(stored_hash) else {
            return (false, false);
        };
        let ok = Argon2::default().verify_password(password.as_bytes(), &parsed).is_ok();
        (ok, false)
    } else {
        let expected = legacy_hash_password(name, password);
        let ok = expected.len() == stored_hash.len()
            && bool::from(expected.as_bytes().ct_eq(stored_hash.as_bytes()));
        (ok, ok)
    }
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
                PRAGMA synchronous = NORMAL;
                PRAGMA busy_timeout = 5000;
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

                CREATE TABLE IF NOT EXISTS clan_invites (
                    clan_id    INTEGER NOT NULL REFERENCES clans(id) ON DELETE CASCADE,
                    char_id    INTEGER NOT NULL REFERENCES characters(id) ON DELETE CASCADE,
                    invited_by INTEGER NOT NULL,
                    created_at INTEGER NOT NULL,
                    PRIMARY KEY (clan_id, char_id)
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

                CREATE INDEX IF NOT EXISTS idx_characters_account_id ON characters(account_id);
                CREATE INDEX IF NOT EXISTS idx_clan_members_clan_id ON clan_members(clan_id);
                CREATE INDEX IF NOT EXISTS idx_mail_to_name ON mail(to_name, id DESC);
                CREATE INDEX IF NOT EXISTS idx_notes_char_id ON notes(char_id);
                CREATE INDEX IF NOT EXISTS idx_quest_progress_char ON quest_progress(char_id);
                ",
            )
            .map_err(|e| format!("sqlite schema init failed: {e}"))?;

        // Safe additive migrations for existing SQLite databases.
        for ddl in [
            "ALTER TABLE characters ADD COLUMN skills_toml TEXT",
            "ALTER TABLE characters ADD COLUMN inventory_toml TEXT",
            "ALTER TABLE characters ADD COLUMN area_id INTEGER NOT NULL DEFAULT 1",
            "ALTER TABLE characters ADD COLUMN bank_gold INTEGER NOT NULL DEFAULT 0",
            "ALTER TABLE characters ADD COLUMN depot_toml TEXT",
            "ALTER TABLE characters ADD COLUMN prof_toml TEXT",
            "ALTER TABLE characters ADD COLUMN shrine_toml TEXT",
            "ALTER TABLE quest_progress ADD COLUMN progress INTEGER NOT NULL DEFAULT 0",
            "ALTER TABLE world_rates ADD COLUMN no_fog_of_war INTEGER NOT NULL DEFAULT 1",
            "ALTER TABLE clans ADD COLUMN vault_gold INTEGER NOT NULL DEFAULT 0",
            "ALTER TABLE clans ADD COLUMN jewels INTEGER NOT NULL DEFAULT 0",
            "ALTER TABLE characters ADD COLUMN companion_kind INTEGER NOT NULL DEFAULT 0",
            "ALTER TABLE characters ADD COLUMN companion_stance INTEGER NOT NULL DEFAULT 0",
            "ALTER TABLE characters ADD COLUMN rest_area INTEGER NOT NULL DEFAULT 1",
            "ALTER TABLE characters ADD COLUMN rest_x INTEGER NOT NULL DEFAULT 126",
            "ALTER TABLE characters ADD COLUMN rest_y INTEGER NOT NULL DEFAULT 178",
            "ALTER TABLE characters ADD COLUMN auto_loot INTEGER NOT NULL DEFAULT 0",
            "ALTER TABLE characters ADD COLUMN is_female INTEGER NOT NULL DEFAULT 0",
            "ALTER TABLE characters ADD COLUMN c1 INTEGER NOT NULL DEFAULT 0",
            "ALTER TABLE characters ADD COLUMN c2 INTEGER NOT NULL DEFAULT 0",
            "ALTER TABLE characters ADD COLUMN c3 INTEGER NOT NULL DEFAULT 0",
        ] {
            let _ = self.conn.execute(ddl, []);
        }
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
        let hash = hash_password(password)?;
        let vip_end = now + 365 * 24 * 3600;
        self.conn
            .execute(
                "INSERT INTO accounts (email, password_hash, is_admin, paid_till, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![email, hash, is_admin as i32, vip_end, now],
            )
            .map_err(|e| e.to_string())?;
        let acc_id = self.conn.last_insert_rowid();
        let seed_exp: i64 = if level > 1 { (level as i64).pow(4) } else { 0 };
        self.conn
            .execute(
                "INSERT INTO characters (
                    account_id, name, class_id, level, hp, max_hp, mana, max_mana,
                    endurance, max_endurance, lifeshield, exp, exp_used, mil_exp, gold,
                    x, y, sprite, dir, updated_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?5, ?6, ?6, 12, 12, 0, ?10, 0, 0, ?7, 126, 178, ?8, 2, ?9)",
                params![acc_id, name, class_id, level, hp, mana, gold, sprite, now, seed_exp],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
