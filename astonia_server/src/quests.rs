//! Declarative TOML quest loader & evaluator (zero compiled quest scripts!).

use std::collections::HashSet;
use std::fs;
use std::path::Path;

use astonia_proto::WorldRates;
use serde::Deserialize;

use crate::db::QuestState;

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
    pub start_text: String,
    pub complete_text: String,
    #[serde(default)]
    pub already_done_text: String,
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
    },
    Completed {
        quest_id: String,
        npc: String,
        text: String,
        exp_awarded: u32,
        gold_awarded: u32,
        grants_flags: Vec<String>,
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
    pub fn handle_speech(
        &self,
        said: &str,
        player_level: i32,
        flags: &HashSet<String>,
        rates: &WorldRates,
        state_lookup: impl Fn(&str) -> QuestState,
    ) -> Option<QuestOutcome> {
        let lower = said.to_ascii_lowercase();
        let words: Vec<&str> = lower
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|w| !w.is_empty())
            .collect();

        // First check completion words on active quests.
        for q in &self.quests {
            if state_lookup(&q.id) == QuestState::Active
                && q.complete_words
                    .iter()
                    .any(|kw| words.iter().any(|w| w.eq_ignore_ascii_case(kw)))
            {
                return Some(QuestOutcome::Completed {
                    quest_id: q.id.clone(),
                    npc: q.npc.clone(),
                    text: q.complete_text.clone(),
                    exp_awarded: q.reward_exp.saturating_mul(rates.exp_multiplier),
                    gold_awarded: q.reward_gold.saturating_mul(rates.gold_multiplier),
                    grants_flags: q.grants_flags.clone(),
                });
            }
        }

        // Next check trigger words on unstarted quests matching requirements.
        for q in &self.quests {
            let matches = q
                .trigger_words
                .iter()
                .any(|kw| words.iter().any(|w| w.eq_ignore_ascii_case(kw)));
            if !matches {
                continue;
            }
            if player_level < q.requires_level {
                continue;
            }
            if !q.requires_flags.iter().all(|f| flags.contains(f)) {
                continue;
            }
            match state_lookup(&q.id) {
                QuestState::NotStarted => {
                    return Some(QuestOutcome::Started {
                        quest_id: q.id.clone(),
                        npc: q.npc.clone(),
                        text: q.start_text.clone(),
                    });
                }
                QuestState::Completed if !q.already_done_text.is_empty() => {
                    return Some(QuestOutcome::AlreadyDone {
                        npc: q.npc.clone(),
                        text: q.already_done_text.clone(),
                    });
                }
                _ => {}
            }
        }

        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
            start_text = "Start!"
            complete_text = "Done!"
            grants_flags = ["test_done"]
            "#,
        )
        .unwrap();

        let flags = HashSet::new();
        let rates = WorldRates {
            exp_multiplier: 10,
            gold_multiplier: 3,
            ..WorldRates::default()
        };

        let o1 = cat
            .handle_speech("Hello James!", 1, &flags, &rates, |_| QuestState::NotStarted)
            .unwrap();
        assert_eq!(
            o1,
            QuestOutcome::Started {
                quest_id: "test_q".into(),
                npc: "James".into(),
                text: "Start!".into(),
            }
        );

        let o2 = cat
            .handle_speech("done", 1, &flags, &rates, |_| QuestState::Active)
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
            }
        );
    }
}
