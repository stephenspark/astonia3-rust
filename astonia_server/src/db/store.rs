//! Store trait implementation for SqliteStore.

use super::*;

impl SqliteStore {
    /// Save `ch` only if no newer synchronous or queued save has superseded `expected_epoch`.
    /// Releases the epoch lock BEFORE executing SQLite I/O so the 60 Hz tick thread never blocks
    /// on background disk writes.
    pub fn save_character_if_current(
        &self,
        ch: &CharacterRecord,
        expected_epoch: u64,
    ) -> Result<bool, String> {
        let is_current = {
            let guard = save_epoch_table().lock().unwrap_or_else(|e| e.into_inner());
            guard.get(&ch.id).copied().unwrap_or(0) == expected_epoch
        };
        if !is_current {
            return Ok(false);
        }
        self.write_character_row(ch)?;
        Ok(true)
    }

    fn write_character_row(&self, ch: &CharacterRecord) -> Result<(), String> {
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
                    shrine_toml = ?23, companion_kind = ?24, companion_stance = ?25,
                    rest_area = ?26, rest_x = ?27, rest_y = ?28, auto_loot = ?29,
                    class_id = ?30, sprite = ?31, c1 = ?32, c2 = ?33, c3 = ?34
                 WHERE id = ?35",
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
                    ch.companion_kind as i64,
                    ch.companion_stance as i64,
                    ch.rest_area as i64,
                    ch.rest_x,
                    ch.rest_y,
                    ch.auto_loot as i64,
                    ch.class_id as i64,
                    ch.sprite as i64,
                    ch.c1 as i64,
                    ch.c2 as i64,
                    ch.c3 as i64,
                    ch.id
                ],
            )
            .map_err(|e| format!("save_character failed: {e}"))?;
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
                        c.skills_toml, c.inventory_toml,
                        c.area_id, c.bank_gold, c.depot_toml, c.prof_toml, c.shrine_toml,
                        c.companion_kind, c.companion_stance, c.rest_area, c.rest_x, c.rest_y, c.auto_loot, c.is_female,
                        c.c1, c.c2, c.c3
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
                    let area_id: i64 = r.get(26)?;
                    let bank_gold: i64 = r.get(27)?;
                    let depot_toml: Option<String> = r.get(28)?;
                    let prof_toml: Option<String> = r.get(29)?;
                    let shrine_toml: Option<String> = r.get(30)?;
                    let companion_kind: i64 = r.get(31)?;
                    let companion_stance: i64 = r.get(32)?;
                    let rest_area: i64 = r.get(33)?;
                    let rest_x: i32 = r.get(34)?;
                    let rest_y: i32 = r.get(35)?;
                    let auto_loot: i64 = r.get(36)?;
                    let is_female: i64 = r.get(37)?;
                    let c1: i64 = r.get(38)?;
                    let c2: i64 = r.get(39)?;
                    let c3: i64 = r.get(40)?;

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
                        companion_kind: companion_kind.clamp(0, 3) as u8,
                        companion_stance: companion_stance.clamp(0, 2) as u8,
                        rest_area: rest_area.max(1) as u16,
                        rest_x: rest_x.clamp(1, 254),
                        rest_y: rest_y.clamp(1, 254),
                        auto_loot: auto_loot.clamp(0, 3) as u8,
                        is_female: is_female != 0,
                        c1: c1.clamp(0, u16::MAX as i64) as u16,
                        c2: c2.clamp(0, u16::MAX as i64) as u16,
                        c3: c3.clamp(0, u16::MAX as i64) as u16,
                    };
                    Ok((stored_hash, acc, ch))
                },
            )
            .optional()
            .map_err(|e| format!("auth query failed: {e}"))?;

        let Some((stored_hash, acc, ch)) = row else {
            return Ok(None);
        };
        let (ok, needs_rehash) = verify_password(&ch.name, password, &stored_hash);
        if !ok {
            return Ok(None);
        }
        if needs_rehash && let Ok(new_hash) = hash_password(password) {
            let _ = self.conn.execute(
                "UPDATE accounts SET password_hash = ?1 WHERE id = ?2",
                params![new_hash, acc.id],
            );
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
        let hash = hash_password(password)?;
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
            (_, true) => (30, 0, 86u32),   // Warrior F
            _ => (30, 0, 86u32),           // Warrior M
        };
        self.conn
            .execute(
                "INSERT INTO characters (
                    account_id, name, class_id, level, hp, max_hp, mana, max_mana,
                    endurance, max_endurance, lifeshield, exp, exp_used, mil_exp, gold,
                    x, y, sprite, dir, updated_at, is_female
                 ) VALUES (?1, ?2, ?3, 1, ?4, ?4, ?5, ?5, 12, 12, 0, 0, 0, 0, 50, 126, 178, ?6, 2, ?7, ?8)",
                params![acc_id, name, class_id, hp, mana, sprite, now, female as i32],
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
        next_char_save_epoch(ch.id);
        self.write_character_row(ch)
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

    fn load_all_quest_progress(
        &self,
        char_id: i64,
    ) -> Result<HashMap<String, (QuestState, u32)>, String> {
        let mut stmt = self
            .conn
            .prepare("SELECT quest_id, state, progress FROM quest_progress WHERE char_id = ?1")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![char_id], |r| {
                let qid: String = r.get(0)?;
                let st: String = r.get(1)?;
                let prog: i64 = r.get(2)?;
                let parsed = match st.as_str() {
                    "active" => QuestState::Active,
                    "completed" => QuestState::Completed,
                    _ => QuestState::NotStarted,
                };
                Ok((qid, parsed, prog.max(0) as u32))
            })
            .map_err(|e| e.to_string())?;
        let mut out = HashMap::new();
        for row in rows {
            let (qid, st, prog) = row.map_err(|e| e.to_string())?;
            out.insert(qid, (st, prog));
        }
        Ok(out)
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

    fn seed_qa_accounts(&self, qa_password: &str, qa_mage_password: &str) -> Result<(), String> {
        // Dedicated QA accounts (non-admin by default; only seeded when `--seed-qa` is passed
        // with passwords supplied via environment variables or CSPRNG).
        self.seed_account(SeedAccount {
            name: "QATest",
            password: qa_password,
            email: "qa@local",
            class_id: 1,
            level: 10,
            hp: 42,
            mana: 16,
            gold: 250,
            sprite: 86,
            is_admin: false,
        })?;
        self.seed_account(SeedAccount {
            name: "QAMage",
            password: qa_mage_password,
            email: "qamage@local",
            class_id: 2,
            level: 23,
            hp: 32,
            mana: 32,
            gold: 526,
            sprite: 76,
            is_admin: false,
        })?;
        Ok(())
    }
}
