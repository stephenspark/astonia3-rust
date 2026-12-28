//! Declarative TOML quest loader & evaluator (zero compiled quest scripts!).
//! Supports speech triggers, kill-count objectives, `CL_GIVE` item turn-ins,
//! item/key rewards, flags, and `SV_QUESTLOG` slot mapping.

use std::collections::HashSet;
use std::fs;
use std::path::Path;

use astonia_proto::{MAXQUEST, QF_DONE, QF_OPEN, WorldRates, pack_cquest};
use serde::Deserialize;

use crate::db::QuestState;
use crate::items::ItemInstance;

#[derive(Clone, Debug, Deserialize)]
pub struct QuestFile {
    #[serde(default)]
    pub quest: Vec<QuestDef>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct QuestDef {
    pub id: String,
    pub title: String,
    pub description: String,
    pub npc: String,
    #[serde(default)]
    pub trigger_words: Vec<String>,
    #[serde(default)]
    pub complete_words: Vec<String>,
    #[serde(default = "default_level")]
    pub requires_level: i32,
    #[serde(default)]
    pub requires_flags: Vec<String>,
    #[serde(default)]
    pub grants_flags: Vec<String>,
    #[serde(default)]
    pub reward_exp: u32,
    #[serde(default)]
    pub reward_gold: u32,
    #[serde(default)]
    pub start_items: Vec<String>,
    #[serde(default)]
    pub reward_items: Vec<String>,
    #[serde(default)]
    pub target_npc: Option<String>,
    #[serde(default)]
    pub target_kills: u32,
    #[serde(default)]
    pub turnin_npc: Option<String>,
    #[serde(default)]
    pub turnin_item: Option<String>,
    #[serde(default)]
    pub turnin_item_id: Option<u32>,
    pub start_text: String,
    pub complete_text: String,
    #[serde(default)]
    pub already_done_text: String,
    #[serde(default)]
    pub questlog_index: Option<usize>,
}

fn default_level() -> i32 {
    1
}

#[derive(Clone, Debug, Default)]
pub struct QuestCatalog {
    pub quests: Vec<QuestDef>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QuestOutcome {
    Started {
        quest_id: String,
        npc: String,
        text: String,
        start_items: Vec<String>,
    },
    Progress {
        npc: String,
        text: String,
    },
    Completed {
        quest_id: String,
        npc: String,
        text: String,
        exp_awarded: u32,
        gold_awarded: u32,
        grants_flags: Vec<String>,
        reward_items: Vec<String>,
    },
    AlreadyDone {
        npc: String,
        text: String,
    },
}

impl QuestCatalog {
    pub fn load_dir<P: AsRef<Path>>(dir: P) -> Result<Self, String> {
        let dir = dir.as_ref();
        if !dir.is_dir() {
            return Ok(Self::default());
        }
        let mut entries: Vec<_> = fs::read_dir(dir)
            .map_err(|e| format!("failed to read quest dir {}: {e}", dir.display()))?
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("toml"))
            .collect();
        entries.sort();

        let mut quests = Vec::new();
        for path in entries {
            let text = fs::read_to_string(&path)
                .map_err(|e| format!("failed to read {}: {e}", path.display()))?;
            let parsed: QuestFile = toml::from_str(&text)
                .map_err(|e| format!("failed to parse {}: {e}", path.display()))?;
            quests.extend(parsed.quest);
        }
        Ok(Self { quests })
    }

    #[cfg(test)]
    pub fn from_toml(toml_str: &str) -> Result<Self, String> {
        let parsed: QuestFile = toml::from_str(toml_str).map_err(|e| e.to_string())?;
        Ok(Self { quests: parsed.quest })
    }

    /// Evaluate player chat against declarative quests for nearby NPCs.
    #[cfg(test)]
    pub fn handle_speech(
        &self,
        said: &str,
        player_level: i32,
        flags: &HashSet<String>,
        rates: &WorldRates,
        npc_near: impl Fn(&str) -> bool,
        progress_lookup: impl Fn(&str) -> (QuestState, u32),
    ) -> Option<QuestOutcome> {
        self.handle_speech_ranked(
            said,
            player_level,
            flags,
            rates,
            |npc| npc_near(npc).then_some(0),
            progress_lookup,
        )
    }

    /// Evaluate player chat against declarative quests, preferring the closest LOS-visible NPC.
    pub fn handle_speech_ranked(
        &self,
        said: &str,
        player_level: i32,
        flags: &HashSet<String>,
        rates: &WorldRates,
        npc_dist: impl Fn(&str) -> Option<i32>,
        progress_lookup: impl Fn(&str) -> (QuestState, u32),
    ) -> Option<QuestOutcome> {
        let lower = said.to_ascii_lowercase();
        let words: Vec<&str> =
            lower.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()).collect();

        let mut ranked: Vec<(i32, &QuestDef)> =
            self.quests.iter().filter_map(|q| npc_dist(&q.npc).map(|d| (d, q))).collect();
        ranked.sort_by_key(|(d, _)| *d);

        // First check active quests matching completion words near that quest's NPC.
        for &(_, q) in &ranked {
            let (st, prog) = progress_lookup(&q.id);
            if st != QuestState::Active {
                continue;
            }
            let kw_match =
                q.complete_words.iter().any(|kw| words.iter().any(|w| w.eq_ignore_ascii_case(kw)));
            if !kw_match {
                continue;
            }
            // Item turn-in quests require handing the item via CL_GIVE.
            if q.turnin_item.is_some() || q.turnin_item_id.is_some() {
                let item_hint = q.turnin_item.as_deref().unwrap_or("the requested item");
                let target_npc = q.turnin_npc.as_deref().unwrap_or(&q.npc);
                let recipient = if target_npc.eq_ignore_ascii_case(&q.npc) {
                    "me".to_string()
                } else {
                    target_npc.to_string()
                };
                return Some(QuestOutcome::Progress {
                    npc: q.npc.clone(),
                    text: format!(
                        "Bring '{item_hint}' and use Give on {recipient} to finish {}.",
                        q.title
                    ),
                });
            }
            // Kill-count quests gate completion until target_kills is met.
            if q.target_kills > 0 && prog < q.target_kills {
                let tgt = q.target_npc.as_deref().unwrap_or("foes");
                return Some(QuestOutcome::Progress {
                    npc: q.npc.clone(),
                    text: format!(
                        "You have defeated {prog}/{} {tgt}. Keep hunting!",
                        q.target_kills
                    ),
                });
            }
            return Some(QuestOutcome::Completed {
                quest_id: q.id.clone(),
                npc: q.npc.clone(),
                text: q.complete_text.clone(),
                exp_awarded: q.reward_exp.saturating_mul(rates.exp_multiplier),
                gold_awarded: q.reward_gold.saturating_mul(rates.gold_multiplier),
                grants_flags: q.grants_flags.clone(),
                reward_items: q.reward_items.clone(),
            });
        }

        // Next check trigger words on unstarted/completed quests near that quest's NPC.
        // Prefer any eligible `NotStarted` quest so multi-quest chains on the same NPC
        // (e.g. Gwendylon, Guiwynn, Seymour, Sir Jones) never deadlock on an earlier
        // completed quest sharing `"hello"` / `"quest"`.
        let mut already_done_fallback: Option<QuestOutcome> = None;
        for &(_, q) in &ranked {
            let matches = q.trigger_words.iter().any(|kw| {
                words.iter().any(|w| {
                    w.eq_ignore_ascii_case(kw)
                        || (kw.eq_ignore_ascii_case("hello") && w.eq_ignore_ascii_case("hi"))
                        || (kw.eq_ignore_ascii_case("hi") && w.eq_ignore_ascii_case("hello"))
                })
            });
            if !matches || player_level < q.requires_level {
                continue;
            }
            if !q.requires_flags.iter().all(|f| flags.contains(f)) {
                continue;
            }
            match progress_lookup(&q.id).0 {
                QuestState::NotStarted => {
                    return Some(QuestOutcome::Started {
                        quest_id: q.id.clone(),
                        npc: q.npc.clone(),
                        text: q.start_text.clone(),
                        start_items: q.start_items.clone(),
                    });
                }
                QuestState::Completed
                    if !q.already_done_text.is_empty() && already_done_fallback.is_none() =>
                {
                    already_done_fallback = Some(QuestOutcome::AlreadyDone {
                        npc: q.npc.clone(),
                        text: q.already_done_text.clone(),
                    });
                }
                _ => {}
            }
        }

        already_done_fallback
    }

    /// Increment progress for active kill-count quests matching `npc_name` or `npc_template`.
    /// Returns `(quest_id, title, new_progress, target_kills, giver_npc)`.
    pub fn on_npc_killed(
        &self,
        npc_name: &str,
        npc_template: &str,
        progress_lookup: impl Fn(&str) -> (QuestState, u32),
    ) -> Vec<(String, String, u32, u32, String)> {
        let name_low = npc_name.to_ascii_lowercase();
        let tpl_low = npc_template.to_ascii_lowercase();
        let mut updates = Vec::new();
        for q in &self.quests {
            if q.target_kills == 0 {
                continue;
            }
            let Some(ref tgt) = q.target_npc else { continue };
            let tgt_low = tgt.to_ascii_lowercase();
            if !name_low.contains(&tgt_low) && !tpl_low.contains(&tgt_low) {
                continue;
            }
            let (st, prog) = progress_lookup(&q.id);
            if st == QuestState::Active && prog < q.target_kills {
                updates.push((
                    q.id.clone(),
                    q.title.clone(),
                    prog + 1,
                    q.target_kills,
                    q.npc.clone(),
                ));
            }
        }
        updates
    }

    /// Evaluate handing `item` to `npc_name` via `CL_GIVE`.
    pub fn handle_item_turnin(
        &self,
        npc_name: &str,
        item: &ItemInstance,
        rates: &WorldRates,
        state_lookup: impl Fn(&str) -> QuestState,
    ) -> Option<QuestOutcome> {
        for q in &self.quests {
            let target_npc = q.turnin_npc.as_deref().unwrap_or(&q.npc);
            if !target_npc.eq_ignore_ascii_case(npc_name) {
                continue;
            }
            if q.turnin_item.is_none() && q.turnin_item_id.is_none() {
                continue;
            }
            let st = state_lookup(&q.id);
            if st == QuestState::Completed {
                continue;
            }
            if st == QuestState::NotStarted && !q.trigger_words.is_empty() {
                continue;
            }
            let id_match = q.turnin_item_id.map(|id| item.id == id).unwrap_or(false);
            let name_match = q
                .turnin_item
                .as_deref()
                .map(|want| {
                    item.template_key.eq_ignore_ascii_case(want)
                        || item.name.eq_ignore_ascii_case(want)
                })
                .unwrap_or(false);
            if id_match || name_match {
                return Some(QuestOutcome::Completed {
                    quest_id: q.id.clone(),
                    npc: target_npc.to_string(),
                    text: q.complete_text.clone(),
                    exp_awarded: q.reward_exp.saturating_mul(rates.exp_multiplier),
                    gold_awarded: q.reward_gold.saturating_mul(rates.gold_multiplier),
                    grants_flags: q.grants_flags.clone(),
                    reward_items: q.reward_items.clone(),
                });
            }
        }
        None
    }

    /// Fast non-allocating check for whether `npc_name` has any quest greeting.
    pub fn has_npc_greeting(&self, npc_name: &str) -> bool {
        self.quests.iter().any(|q| q.npc.eq_ignore_ascii_case(npc_name))
    }

    /// Build a natural greeting hinting this quest NPC's first speech trigger keyword.
    pub fn greeting_for_npc(&self, npc_name: &str) -> Option<String> {
        let q = self.quests.iter().find(|q| q.npc.eq_ignore_ascii_case(npc_name))?;
        if let Some(word) = q.trigger_words.first() {
            Some(format!("Hail, traveler! Say '{word}' if you want to hear about {}.", q.title))
        } else {
            Some(format!("Hail, traveler! Speak to me about {}.", q.title))
        }
    }

    /// Progress-aware greeting for a quest NPC: reminds active quest objectives, hints the next
    /// eligible unstarted quest in a chain, or returns an already-done farewell if all are finished.
    pub fn greeting_for_npc_progress(
        &self,
        npc_name: &str,
        player_level: i32,
        flags: &HashSet<String>,
        progress_lookup: impl Fn(&str) -> (QuestState, u32),
    ) -> Option<String> {
        let npc_quests: Vec<&QuestDef> =
            self.quests.iter().filter(|q| q.npc.eq_ignore_ascii_case(npc_name)).collect();
        if npc_quests.is_empty() {
            return None;
        }
        // 1. Active quest reminder.
        for q in &npc_quests {
            let (st, prog) = progress_lookup(&q.id);
            if st == QuestState::Active {
                if let Some(ref item) = q.turnin_item {
                    let target_npc = q.turnin_npc.as_deref().unwrap_or(&q.npc);
                    let item_label = if item.starts_with("treasure_") {
                        format!("the item for {}", q.title)
                    } else {
                        format!("'{item}'")
                    };
                    if target_npc.eq_ignore_ascii_case(&q.npc) {
                        return Some(format!(
                            "Still working on {}? Bring me {item_label} and use Give on me.",
                            q.title
                        ));
                    }
                    return Some(format!(
                        "Still working on {}? Bring {item_label} to {target_npc} and use Give.",
                        q.title
                    ));
                }
                if q.target_kills > 0 && prog < q.target_kills {
                    let tgt = q.target_npc.as_deref().unwrap_or("foes");
                    return Some(format!(
                        "You have defeated {prog}/{} {tgt} for {}. Keep at it!",
                        q.target_kills, q.title
                    ));
                }
                if let Some(cw) = q.complete_words.first() {
                    return Some(format!(
                        "Ready to finish {}? Say '{cw}' when you are done.",
                        q.title
                    ));
                }
                return Some(format!("How goes {}?", q.title));
            }
        }
        // 2. Next eligible unstarted quest.
        for q in &npc_quests {
            if progress_lookup(&q.id).0 == QuestState::NotStarted
                && player_level >= q.requires_level
                && q.requires_flags.iter().all(|f| flags.contains(f))
            {
                if let Some(word) = q.trigger_words.first() {
                    return Some(format!(
                        "Hail, traveler! Say '{word}' if you want to hear about {}.",
                        q.title
                    ));
                }
                return Some(format!("Hail, traveler! Speak to me about {}.", q.title));
            }
        }
        // 3. Unstarted quest gated by level/flag, or completed farewell.
        if let Some(locked) =
            npc_quests.iter().find(|q| progress_lookup(&q.id).0 == QuestState::NotStarted)
            && player_level < locked.requires_level
        {
            return Some(format!(
                "Return when you reach level {} if you seek further work ({}).",
                locked.requires_level, locked.title
            ));
        }
        if let Some(done) = npc_quests.iter().rev().find(|q| !q.already_done_text.is_empty()) {
            return Some(done.already_done_text.clone());
        }
        Some("Good to see you again, traveler!".into())
    }

    /// Build the 100-byte `CQuest` array for `SV_QUESTLOG`.
    /// When multiple quests share a slot, preserve the highest state (`Completed > Active > NotStarted`).
    pub fn build_questlog_bytes(
        &self,
        state_lookup: impl Fn(&str) -> QuestState,
    ) -> [u8; MAXQUEST] {
        let mut out = [0u8; MAXQUEST];
        let mut rank = [0u8; MAXQUEST];
        for q in &self.quests {
            let Some(slot) = q.questlog_index else { continue };
            if slot >= MAXQUEST {
                continue;
            }
            let (r, val) = match state_lookup(&q.id) {
                QuestState::NotStarted => (0u8, 0u8),
                QuestState::Active => (1u8, pack_cquest(0, QF_OPEN)),
                QuestState::Completed => (2u8, pack_cquest(1, QF_DONE)),
            };
            if r >= rank[slot] {
                rank[slot] = r;
                out[slot] = val;
            }
        }
        out
    }

    /// Find a quest ID mapped to a `SV_QUESTLOG` slot index.
    pub fn quest_id_by_slot(&self, slot: usize) -> Option<&str> {
        self.quests.iter().find(|q| q.questlog_index == Some(slot)).map(|q| q.id.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn toml_quest_start_and_scaled_completion() {
        let cat = QuestCatalog::from_toml(
            r#"
            [[quest]]
            id = "test_q"
            title = "Test"
            description = "Desc"
            npc = "James"
            trigger_words = ["hello"]
            complete_words = ["done"]
            reward_exp = 100
            reward_gold = 50
            reward_items = ["wood_key"]
            start_text = "Start!"
            complete_text = "Done!"
            grants_flags = ["test_done"]
            "#,
        )
        .unwrap();

        let flags = HashSet::new();
        let rates = WorldRates { exp_multiplier: 10, gold_multiplier: 3, ..WorldRates::default() };

        let o1 = cat
            .handle_speech(
                "Hello James!",
                1,
                &flags,
                &rates,
                |npc| npc == "James",
                |_| (QuestState::NotStarted, 0),
            )
            .unwrap();
        assert_eq!(
            o1,
            QuestOutcome::Started {
                quest_id: "test_q".into(),
                npc: "James".into(),
                text: "Start!".into(),
                start_items: vec![],
            }
        );

        let o2 = cat
            .handle_speech(
                "done",
                1,
                &flags,
                &rates,
                |npc| npc == "James",
                |_| (QuestState::Active, 0),
            )
            .unwrap();
        assert_eq!(
            o2,
            QuestOutcome::Completed {
                quest_id: "test_q".into(),
                npc: "James".into(),
                text: "Done!".into(),
                exp_awarded: 1000,
                gold_awarded: 150,
                grants_flags: vec!["test_done".into()],
                reward_items: vec!["wood_key".into()],
            }
        );
    }

    #[test]
    fn kill_quest_and_item_turnin_work() {
        let cat = QuestCatalog::from_toml(
            r#"
            [[quest]]
            id = "bear_hunt"
            title = "Bear Hunt"
            description = "Slay 3 bears"
            npc = "Yoakin"
            trigger_words = ["bear", "hunt"]
            complete_words = ["done"]
            target_npc = "Bear"
            target_kills = 3
            reward_exp = 600
            reward_gold = 100
            start_text = "Hunt 3 bears!"
            complete_text = "Well hunted!"

            [[quest]]
            id = "skull_turnin"
            title = "Find Skull"
            description = "Give Skull to Gwendylon"
            npc = "Gwendylon"
            trigger_words = ["skull"]
            turnin_item = "skel_skull"
            reward_exp = 300
            reward_items = ["mana_potion2"]
            start_text = "Bring me the skull."
            complete_text = "Thank you!"
            "#,
        )
        .unwrap();

        let rates = WorldRates::default();
        let flags = HashSet::new();

        // Not enough kills yet -> Progress reminder
        let p = cat
            .handle_speech(
                "done",
                1,
                &flags,
                &rates,
                |npc| npc == "Yoakin",
                |id| {
                    if id == "bear_hunt" {
                        (QuestState::Active, 1)
                    } else {
                        (QuestState::NotStarted, 0)
                    }
                },
            )
            .unwrap();
        assert!(matches!(p, QuestOutcome::Progress { .. }));

        // Kill matching
        let updates = cat.on_npc_killed("Baby Bear", "south_wood_baby_bear", |id| {
            if id == "bear_hunt" { (QuestState::Active, 2) } else { (QuestState::NotStarted, 0) }
        });
        assert_eq!(updates.len(), 1);
        assert_eq!(updates[0].2, 3);

        // Item turn-in
        let skull = ItemInstance {
            template_key: "skel_skull".into(),
            name: "Skull".into(),
            sprite: 50007,
            ..ItemInstance::default()
        };
        let done =
            cat.handle_item_turnin("Gwendylon", &skull, &rates, |_| QuestState::Active).unwrap();
        assert!(matches!(done, QuestOutcome::Completed { .. }));
    }

    #[test]
    fn loads_all_repo_quest_tomls() {
        let dir =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).parent().unwrap().join("data").join("quests");
        let cat = QuestCatalog::load_dir(dir).unwrap();
        assert!(cat.quests.len() >= 20, "expected >= 20 quests, got {}", cat.quests.len());
        let mut seen_ids = HashSet::new();
        for q in &cat.quests {
            assert!(seen_ids.insert(&q.id), "duplicate quest id: {}", q.id);
            if let Some(idx) = q.questlog_index {
                assert!(idx < MAXQUEST, "questlog_index out of range for {}", q.id);
            }
        }
    }

    #[test]
    fn build_questlog_bytes_preserves_highest_state_on_shared_slot() {
        let cat = QuestCatalog {
            quests: vec![
                QuestDef {
                    id: "first".into(),
                    title: "First".into(),
                    description: "".into(),
                    npc: "James".into(),
                    trigger_words: vec![],
                    complete_words: vec![],
                    requires_level: 1,
                    requires_flags: vec![],
                    grants_flags: vec![],
                    reward_exp: 0,
                    reward_gold: 0,
                    start_items: vec![],
                    reward_items: vec![],
                    target_npc: None,
                    target_kills: 0,
                    turnin_npc: None,
                    turnin_item: None,
                    turnin_item_id: None,
                    start_text: "".into(),
                    complete_text: "".into(),
                    already_done_text: "".into(),
                    questlog_index: Some(0),
                },
                QuestDef {
                    id: "second".into(),
                    title: "Second".into(),
                    description: "".into(),
                    npc: "James".into(),
                    trigger_words: vec![],
                    complete_words: vec![],
                    requires_level: 1,
                    requires_flags: vec![],
                    grants_flags: vec![],
                    reward_exp: 0,
                    reward_gold: 0,
                    start_items: vec![],
                    reward_items: vec![],
                    target_npc: None,
                    target_kills: 0,
                    turnin_npc: None,
                    turnin_item: None,
                    turnin_item_id: None,
                    start_text: "".into(),
                    complete_text: "".into(),
                    already_done_text: "".into(),
                    questlog_index: Some(0),
                },
            ],
        };
        let bytes = cat.build_questlog_bytes(|id| {
            if id == "first" { QuestState::Completed } else { QuestState::NotStarted }
        });
        assert_eq!(bytes[0], pack_cquest(1, QF_DONE));

        let bytes_open = cat.build_questlog_bytes(|id| {
            if id == "first" { QuestState::Active } else { QuestState::NotStarted }
        });
        assert_eq!(bytes_open[0], pack_cquest(0, QF_OPEN));
    }

    #[test]
    fn quest_chain_does_not_deadlock_on_shared_hello_and_updates_greeting() {
        let cat = QuestCatalog::from_toml(
            r#"
            [[quest]]
            id = "chain_1"
            title = "First Task"
            description = "Part 1"
            npc = "Gwendylon"
            trigger_words = ["hello", "quest"]
            complete_words = ["done"]
            start_text = "Start 1"
            complete_text = "Done 1"
            already_done_text = "You already did part 1."
            grants_flags = ["chain_1_done"]

            [[quest]]
            id = "chain_2"
            title = "Second Task"
            description = "Part 2"
            npc = "Gwendylon"
            trigger_words = ["hello", "quest"]
            complete_words = ["done"]
            requires_flags = ["chain_1_done"]
            start_text = "Start 2"
            complete_text = "Done 2"
            already_done_text = "All tasks complete!"
            "#,
        )
        .unwrap();

        let rates = WorldRates::default();
        let mut flags = HashSet::new();
        flags.insert("chain_1_done".to_string());

        // With chain_1 completed and chain_2 eligible, saying "hello" must start chain_2.
        let out = cat
            .handle_speech(
                "hello",
                5,
                &flags,
                &rates,
                |n| n == "Gwendylon",
                |id| {
                    if id == "chain_1" {
                        (QuestState::Completed, 0)
                    } else {
                        (QuestState::NotStarted, 0)
                    }
                },
            )
            .unwrap();
        assert_eq!(
            out,
            QuestOutcome::Started {
                quest_id: "chain_2".into(),
                npc: "Gwendylon".into(),
                text: "Start 2".into(),
                start_items: vec![],
            }
        );

        // Progress-aware greeting hints chain_2 next, then farewell when both are done.
        let g2 = cat
            .greeting_for_npc_progress("Gwendylon", 5, &flags, |id| {
                if id == "chain_1" {
                    (QuestState::Completed, 0)
                } else {
                    (QuestState::NotStarted, 0)
                }
            })
            .unwrap();
        assert!(g2.contains("Second Task"), "expected Second Task hint, got: {g2}");

        let g_done = cat
            .greeting_for_npc_progress("Gwendylon", 5, &flags, |_| (QuestState::Completed, 0))
            .unwrap();
        assert_eq!(g_done, "All tasks complete!");
    }
}
