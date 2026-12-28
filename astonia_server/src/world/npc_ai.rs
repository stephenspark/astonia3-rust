//! NPC ambient AI and legacy driver behaviors:
//!   - Quest givers: face nearby players and greet with their declarative quest keyword
//!   - Merchants (`driver == 6`): face customers and greet on approach/click
//!   - Guards / townsfolk / named NPCs: idle facing, tight home patrol, rare ambient chatter
//!   - Hostile monsters: idle pacing around spawn and occasional humanoid aggro barks

use super::*;
use crate::quests::QuestCatalog;

const GREET_COOLDOWN_TICKS: u32 = 90 * TICKS;
const BARK_COOLDOWN_TICKS: u32 = 30 * TICKS;

#[inline]
fn contains_ascii_icase(haystack: &str, needle: &str) -> bool {
    let h = haystack.as_bytes();
    let n = needle.as_bytes();
    if n.is_empty() {
        return true;
    }
    if n.len() > h.len() {
        return false;
    }
    h.windows(n.len()).any(|w| w.eq_ignore_ascii_case(n))
}

pub(crate) fn is_guard_npc(name: &str, driver: u16) -> bool {
    driver == 62
        || (contains_ascii_icase(name, "guard") && !contains_ascii_icase(name, "thief"))
        || contains_ascii_icase(name, "watch")
}

pub fn is_banker_npc(name: &str, _driver: u16) -> bool {
    contains_ascii_icase(name, "bank")
        || contains_ascii_icase(name, "teller")
        || contains_ascii_icase(name, "keramond")
}

pub fn is_clan_clerk_npc(name: &str, driver: u16) -> bool {
    driver == 28 || contains_ascii_icase(name, "clerk")
}

pub fn is_military_npc(name: &str, driver: u16) -> bool {
    driver == 43
        || contains_ascii_icase(name, "governor")
        || contains_ascii_icase(name, "officer")
        || contains_ascii_icase(name, "commander")
        || contains_ascii_icase(name, "sergeant")
        || contains_ascii_icase(name, "lieutenant")
        || contains_ascii_icase(name, "captain")
}

pub fn is_healer_npc(name: &str, _driver: u16) -> bool {
    contains_ascii_icase(name, "healer")
        || contains_ascii_icase(name, "priest")
        || contains_ascii_icase(name, "cleric")
        || contains_ascii_icase(name, "doctor")
}

fn is_humanoid_bandit(name: &str) -> bool {
    contains_ascii_icase(name, "thief")
        || contains_ascii_icase(name, "robber")
        || contains_ascii_icase(name, "bandit")
        || contains_ascii_icase(name, "assassin")
        || contains_ascii_icase(name, "mercenary")
        || contains_ascii_icase(name, "brigand")
}

fn merchant_greeting(seed: u32) -> &'static str {
    const LINES: &[&str] = &[
        "Care to browse my wares? Right-click me to trade.",
        "Fine goods for fair coin, traveler.",
        "Step right up! Fresh stock in today.",
        "Looking to buy or sell? Just click on me.",
    ];
    LINES[(seed as usize) % LINES.len()]
}

fn guard_chatter(seed: u32) -> &'static str {
    const LINES: &[&str] = &[
        "All quiet on this post.",
        "Keep your weapon sharp beyond the gates.",
        "Move along, citizen — stay safe out there.",
        "The Bastion stands watch.",
    ];
    LINES[(seed as usize) % LINES.len()]
}

fn townsfolk_chatter(seed: u32) -> &'static str {
    const LINES: &[&str] = &[
        "Safe travels, adventurer.",
        "The roads grow more dangerous every night.",
        "Mind the shadows past the courtyard wall.",
        "Another fine day in Astonia... or as fine as it gets.",
    ];
    LINES[(seed as usize) % LINES.len()]
}

fn bandit_bark(seed: u32) -> &'static str {
    const LINES: &[&str] = &[
        "Your coin or your life!",
        "An intruder! Get 'em!",
        "You wandered into the wrong hideout!",
        "Halt! Empty your pockets!",
    ];
    LINES[(seed as usize) % LINES.len()]
}

impl World {
    pub(crate) fn can_npc_step_to(
        &self,
        tx: i32,
        ty: i32,
        player_positions: &std::collections::HashSet<(i32, i32)>,
    ) -> bool {
        if self.map.is_blocked(tx, ty) {
            return false;
        }
        if let Some(wi) = self.items.get(&(tx, ty))
            && (wi.item.flags & IF_MOVEBLOCK) != 0
            && !wi.is_door_open
        {
            return false;
        }
        !self.npc_pos.contains_key(&(tx, ty)) && !player_positions.contains(&(tx, ty))
    }

    /// Like `can_npc_step_to`, also preventing diagonal steps from cutting through solid wall
    /// corners or closed doors.
    pub(crate) fn can_npc_step_from(
        &self,
        fx: i32,
        fy: i32,
        tx: i32,
        ty: i32,
        player_positions: &std::collections::HashSet<(i32, i32)>,
    ) -> bool {
        if !self.can_npc_step_to(tx, ty, player_positions) {
            return false;
        }
        if fx != tx && fy != ty {
            let corner_blocked = |bx: i32, by: i32| {
                self.map.is_blocked(bx, by)
                    || self
                        .items
                        .get(&(bx, by))
                        .map(|wi| (wi.item.flags & IF_MOVEBLOCK) != 0 && !wi.is_door_open)
                        .unwrap_or(false)
            };
            if corner_blocked(tx, fy) || corner_blocked(fx, ty) {
                return false;
            }
        }
        true
    }

    /// Run ambient life for friendly NPCs, idle hostile pacing, and humanoid aggro barks.
    pub fn tick_npc_ambient(
        &mut self,
        tick: u32,
        players: &[(u16, i32, i32)], // (session_cn, x, y)
        quests: &QuestCatalog,
    ) -> Vec<NpcSpeechEvent> {
        let mut speech = Vec::new();
        if players.is_empty() {
            return speech;
        }
        let player_positions: std::collections::HashSet<(i32, i32)> =
            players.iter().map(|&(_, px, py)| (px, py)).collect();

        for idx in 0..self.npcs.len() {
            if !self.npcs[idx].is_alive() {
                continue;
            }
            if tick < self.npcs[idx].frozen_until_tick || tick < self.npcs[idx].stunned_until_tick {
                continue;
            }

            let (nx, ny) = (self.npcs[idx].x, self.npcs[idx].y);
            let nearest = players
                .iter()
                .map(|&(pcn, px, py)| ((px - nx).abs().max((py - ny).abs()), pcn, px, py))
                .min_by_key(|t| t.0);
            let Some((dist, pcn, px, py)) = nearest else {
                continue;
            };
            // Skip distant NPCs entirely to keep 60 Hz ticks cheap in large zones.
            if dist > 16 {
                continue;
            }

            // Hostile NPCs: occasional aggro bark when alerted/engaged, or idle pacing near home.
            if self.npcs[idx].is_hostile {
                if self.npcs[idx].target_player_cn.is_some() {
                    if is_humanoid_bandit(&self.npcs[idx].name)
                        && tick >= self.npcs[idx].last_bark_tick
                        && dist <= 8
                    {
                        self.npcs[idx].last_bark_tick = tick + BARK_COOLDOWN_TICKS;
                        let seed = tick.wrapping_add(self.npcs[idx].cn as u32 * 31);
                        speech.push(NpcSpeechEvent {
                            npc_name: self.npcs[idx].name.clone(),
                            x: nx,
                            y: ny,
                            text: bandit_bark(seed).to_string(),
                        });
                    }
                    continue;
                }
                if tick >= self.npcs[idx].next_ambient_tick
                    && tick >= self.npcs[idx].cooldown_until_tick
                {
                    let wait = 10 * TICKS + (self.next_rand() % (12 * TICKS));
                    self.npcs[idx].next_ambient_tick = tick + wait;
                    self.try_npc_idle_step(idx, 2, tick, &player_positions);
                }
                continue;
            }

            // Friendly NPCs (guards, quest givers, merchants, service NPCs, townsfolk).
            let has_name = (self.npcs[idx].flags & CF_HASNAME) != 0;
            let is_merchant = self.npcs[idx].is_merchant;
            let driver = self.npcs[idx].driver;
            let is_guard = is_guard_npc(&self.npcs[idx].name, driver);

            // Guard combat AI: town & newbie guards intercept hostile mobs kited near their post.
            if is_guard && tick >= self.npcs[idx].cooldown_until_tick {
                let (hx, hy) = (self.npcs[idx].home_x, self.npcs[idx].home_y);
                let mut host: Option<(usize, i32, i32, i32)> = None;
                self.for_each_npc_in_radius(nx, ny, 8, |j| {
                    if j == idx {
                        return;
                    }
                    let other = &self.npcs[j];
                    if !other.is_alive()
                        || !other.is_hostile
                        || (other.x - hx).abs().max((other.y - hy).abs()) > 12
                    {
                        return;
                    }
                    let d = (other.x - nx).abs().max((other.y - ny).abs());
                    if host.is_some_and(|(_, _, _, best_d)| d >= best_d) {
                        return;
                    }
                    if self
                        .map
                        .has_los(nx, ny, other.x, other.y, |bx, by| self.tile_blocks_sight(bx, by))
                    {
                        host = Some((j, other.x, other.y, d));
                    }
                });
                let host = host.map(|(j, x, y, _)| (j, x, y));
                if let Some((hidx, tx, ty)) = host {
                    let hdist = (tx - nx).abs().max((ty - ny).abs());
                    self.npcs[idx].dir = dir_from_delta(tx - nx, ty - ny);
                    if tick >= self.npcs[idx].last_bark_tick {
                        self.npcs[idx].last_bark_tick = tick + BARK_COOLDOWN_TICKS;
                        speech.push(NpcSpeechEvent {
                            npc_name: self.npcs[idx].name.clone(),
                            x: nx,
                            y: ny,
                            text: "Halt, foul creature! To arms!".into(),
                        });
                    }
                    if hdist <= 1 {
                        let dmg =
                            (4 + self.npcs[idx].weapon_dmg / 2 + self.npcs[idx].level / 2).max(3);
                        let d = ticks_from_legacy(12);
                        self.npcs[idx].action = AC_ATTACK1;
                        self.npcs[idx].duration = d as u8;
                        self.npcs[idx].action_end_tick = tick + d;
                        self.npcs[idx].cooldown_until_tick = tick + ticks_from_legacy(20);
                        self.npcs[hidx].hp = (self.npcs[hidx].hp - dmg).max(0);
                        if self.npcs[hidx].hp <= 0 {
                            self.clear_npc_walk_dest(hidx);
                            let (mx, my, mname, mspr, mdir) = (
                                self.npcs[hidx].x,
                                self.npcs[hidx].y,
                                self.npcs[hidx].name.clone(),
                                self.npcs[hidx].sprite,
                                self.npcs[hidx].dir,
                            );
                            self.npc_pos.remove(&(mx, my));
                            self.npcs[hidx].dead_until_tick =
                                Some(tick + self.npcs[hidx].respawn_ticks);
                            self.npcs[hidx].action = AC_IDLE;
                            self.npcs[hidx].step = 0;
                            self.npcs[hidx].target_player_cn = None;
                            self.npcs[hidx].aggro_ready_tick = 0;
                            self.npcs[hidx].frozen_until_tick = 0;
                            self.npcs[hidx].stunned_until_tick = 0;
                            self.npcs[hidx].burn_until_tick = 0;
                            let hcn = self.npcs[hidx].cn;
                            self.clear_char_debuffs(hcn);
                            self.spawn_corpse(mx, my, &mname, mspr, mdir, tick);
                        }
                    } else if self.npcs[idx].action == AC_IDLE {
                        let sx = nx + (tx - nx).signum();
                        let sy = ny + (ty - ny).signum();
                        if self.can_npc_step_from(nx, ny, sx, sy, &player_positions) {
                            self.begin_npc_walk(
                                idx,
                                sx,
                                sy,
                                ticks_from_legacy(10),
                                ticks_from_legacy(12),
                                tick,
                            );
                        }
                    }
                    continue;
                } else if self.npcs[idx].action == AC_IDLE
                    && (nx, ny) != (hx, hy)
                    && (nx - hx).abs().max((ny - hy).abs()) > 2
                {
                    let sx = nx + (hx - nx).signum();
                    let sy = ny + (hy - ny).signum();
                    if self.can_npc_step_from(nx, ny, sx, sy, &player_positions) {
                        self.begin_npc_walk(
                            idx,
                            sx,
                            sy,
                            ticks_from_legacy(12),
                            ticks_from_legacy(14),
                            tick,
                        );
                    }
                    continue;
                }
            }

            let is_quest_npc = quests.has_npc_greeting(&self.npcs[idx].name);

            // Turn to face a nearby player (merchants, quest givers, named NPCs).
            if dist <= 5 && (is_merchant || is_quest_npc || has_name) {
                self.npcs[idx].dir = dir_from_delta(px - nx, py - ny);
            }

            // Approach greeting once per 90s per player (only formats quest string when greeting).
            if dist <= 4 && (is_quest_npc || is_merchant) {
                let last = self.npcs[idx].greeted_at.get(&pcn).copied();
                let should_greet = match last {
                    None => true,
                    Some(prev) => tick.saturating_sub(prev) >= GREET_COOLDOWN_TICKS,
                };
                if should_greet {
                    self.npcs[idx].greeted_at.insert(pcn, tick);
                    let text = if is_quest_npc {
                        quests.greeting_for_npc(&self.npcs[idx].name).unwrap_or_else(|| {
                            merchant_greeting(tick + self.npcs[idx].cn as u32).into()
                        })
                    } else {
                        merchant_greeting(tick + self.npcs[idx].cn as u32).into()
                    };
                    speech.push(NpcSpeechEvent {
                        npc_name: self.npcs[idx].name.clone(),
                        x: nx,
                        y: ny,
                        text,
                    });
                    // Push ambient chatter back so greeting + idle line never double-fire.
                    self.npcs[idx].next_ambient_tick = tick + 45 * TICKS;
                    continue;
                }
            }

            // Periodic idle behavior: ambient chatter (only if player nearby) and gentle patrol.
            if tick >= self.npcs[idx].next_ambient_tick {
                let wait = 18 * TICKS + (self.next_rand() % (22 * TICKS));
                self.npcs[idx].next_ambient_tick = tick + wait;

                // Merchants and quest givers stay at their post; guards/townsfolk pace gently.
                if !is_merchant && !is_quest_npc {
                    self.try_npc_idle_step(idx, 2, tick, &player_positions);
                }

                // Rare ambient line for guards and named townsfolk when player is within 7 tiles.
                if dist <= 7 && (has_name || is_guard) {
                    let seed = tick.wrapping_add(self.npcs[idx].cn as u32 * 17);
                    if seed.is_multiple_of(3) {
                        let line =
                            if is_guard { guard_chatter(seed) } else { townsfolk_chatter(seed) };
                        speech.push(NpcSpeechEvent {
                            npc_name: self.npcs[idx].name.clone(),
                            x: self.npcs[idx].x,
                            y: self.npcs[idx].y,
                            text: line.to_string(),
                        });
                    }
                }
            }
        }

        speech
    }

    fn try_npc_idle_step(
        &mut self,
        idx: usize,
        max_radius: i32,
        tick: u32,
        player_positions: &std::collections::HashSet<(i32, i32)>,
    ) {
        if self.npcs[idx].action != AC_IDLE {
            return;
        }
        const DIRS: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
        let (nx, ny) = (self.npcs[idx].x, self.npcs[idx].y);
        let (hx, hy) = (self.npcs[idx].home_x, self.npcs[idx].home_y);
        let pick = (self.next_rand() as usize) % DIRS.len();
        let (dx, dy) = DIRS[pick];
        let tx = nx + dx;
        let ty = ny + dy;
        if (tx - hx).abs().max((ty - hy).abs()) > max_radius {
            return;
        }
        if !self.can_npc_step_to(tx, ty, player_positions) {
            return;
        }
        self.begin_npc_walk(idx, tx, ty, ticks_from_legacy(14), 0, tick);
    }

    /// Evaluate non-quest lore, service NPC, and conversational speech near friendly NPCs.
    /// Returns `Some((npc_name, reply_text, heal_player))`.
    pub fn handle_npc_lore_speech(
        &self,
        ch: &CharacterRecord,
        text: &str,
        mil_rank: &str,
    ) -> Option<(String, String, bool)> {
        let lower = text.trim().to_ascii_lowercase();
        if lower.is_empty() {
            return None;
        }
        // Find the closest living friendly named/service NPC within 6 tiles.
        let npc = self
            .npcs
            .iter()
            .filter(|n| {
                n.is_alive() && n.is_friendly() && (n.x - ch.x).abs().max((n.y - ch.y).abs()) <= 6
            })
            .min_by_key(|n| (n.x - ch.x).abs().max((n.y - ch.y).abs()))?;

        let nlow = npc.name.to_ascii_lowercase();
        let wants_heal = lower.contains("heal") || lower.contains("cure") || lower.contains("mend");
        if wants_heal
            && (is_healer_npc(&npc.name, npc.driver)
                || ((nlow == "james" || nlow == "lydia") && ch.level <= 10))
        {
            return Some((
                npc.name.clone(),
                "May strength return to you, traveler. Your wounds are mended!".into(),
                true,
            ));
        }

        if is_banker_npc(&npc.name, npc.driver)
            && (lower.contains("bank")
                || lower.contains("balance")
                || lower.contains("deposit")
                || lower.contains("withdraw")
                || lower.contains("hello")
                || lower.contains("hi"))
        {
            return Some((
                npc.name.clone(),
                format!(
                    "Your vault currently holds {} silver. Use /deposit <n> or /withdraw <n> anytime.",
                    ch.bank_gold
                ),
                false,
            ));
        }

        if is_clan_clerk_npc(&npc.name, npc.driver)
            && (lower.contains("clan")
                || lower.contains("hello")
                || lower.contains("hi")
                || lower.contains("help"))
        {
            return Some((
                npc.name.clone(),
                "I handle clan charters! Use /clan create <name>, /clan join <name>, or /clan say <msg>."
                    .into(),
                false,
            ));
        }

        if is_military_npc(&npc.name, npc.driver)
            && (lower.contains("rank")
                || lower.contains("military")
                || lower.contains("hello")
                || lower.contains("hi"))
        {
            return Some((
                npc.name.clone(),
                format!(
                    "At ease, {mil_rank}! You have {} Military EXP. Defeat higher-tier threats to earn promotions.",
                    ch.mil_exp
                ),
                false,
            ));
        }

        // Dwarven Miners (`driver == 108`, Zone 31 Deep Mines)
        if npc.driver == 108
            && (lower.contains("hello")
                || lower.contains("hi")
                || lower.contains("mine")
                || lower.contains("ore")
                || lower.contains("silver")
                || lower.contains("gold"))
        {
            return Some((
                npc.name.clone(),
                "Strike the gleaming silver and gold veins along the cavern walls! Train Miner in Aston to haul richer ore, and use /enhance to forge bonuses onto your gear."
                    .into(),
                false,
            ));
        }

        // Rat Hunters (`driver == 116`, Zone 34 Fire/Hell Rat tunnels)
        if npc.driver == 116
            && (lower.contains("hello")
                || lower.contains("hi")
                || lower.contains("rat")
                || lower.contains("reward")
                || lower.contains("hunt"))
        {
            return Some((
                npc.name.clone(),
                "Those Fire Rats and Hell Rats breed like wildfire down here! Thin their ranks and watch out for their blazing packs."
                    .into(),
                false,
            ));
        }

        // Iconic Cameron & Aston NPC lore dialogue.
        let reply: Option<&str> = match nlow.as_str() {
            "james" => {
                if lower.contains("cameron") || lower.contains("town") {
                    Some(
                        "Cameron is a quiet frontier town, though skeletons and robbers have grown bold outside the walls.",
                    )
                } else if lower.contains("aston") {
                    Some(
                        "Aston is the great capital to the east. Use the arcane teleport pad once you're ready to travel.",
                    )
                } else if lower.contains("thieves") || lower.contains("robber") {
                    Some(
                        "The Thieves Guild lurks in the woods and tunnels near Cameron. Watch your purse and bring a sturdy blade.",
                    )
                } else if lower.contains("help") || lower.contains("who") || lower.contains("name")
                {
                    Some(
                        "I am James, quartermaster of the courtyard. Say 'hello' for your orientation, or 'heal' if you're battered.",
                    )
                } else {
                    None
                }
            }
            "lydia" => {
                if lower.contains("hello") || lower.contains("hi") || lower.contains("help") {
                    Some(
                        "Greetings! My father's castle has been overrun with mad knights and skeletons. Say 'heal' if you need aid.",
                    )
                } else if lower.contains("castle") || lower.contains("knight") {
                    Some(
                        "The Mad Knights once served the realm honorably before the curse took hold.",
                    )
                } else {
                    None
                }
            }
            "yoakin" => {
                if lower.contains("hello") || lower.contains("hi") || lower.contains("help") {
                    Some("Careful in the woods, hunter. Bears and wolves roam south of the road.")
                } else {
                    None
                }
            }
            "gwendylon" => {
                if lower.contains("hello")
                    || lower.contains("hi")
                    || lower.contains("magic")
                    || lower.contains("spell")
                {
                    Some(
                        "Magic demands discipline: raise Duration for longer spells and Immunity to shrug off enemy curses.",
                    )
                } else {
                    None
                }
            }
            "nook" | "talaman" | "guiwynn" | "asturin" | "reskin" | "logain" | "darkin"
            | "terion" => {
                if lower.contains("hello") || lower.contains("hi") || lower.contains("help") {
                    Some(
                        "Well met, traveler! Ask around Cameron for work — every blade and spell helps keep the dark at bay.",
                    )
                } else {
                    None
                }
            }
            "carlos" | "loisan" | "sanoa" => {
                if lower.contains("hello") || lower.contains("hi") || lower.contains("aston") {
                    Some(
                        "Welcome to Aston. Trade in the square, store valuables in the depot, and mind the sewers below.",
                    )
                } else {
                    None
                }
            }
            "arenamaster" | "arenamanager" => {
                if lower.contains("hello") || lower.contains("hi") || lower.contains("arena") {
                    Some(
                        "The Aston Arena tests steel and sorcery alike! Say 'fight' or use /arena to summon a challenger, or /duel <player> for PvP.",
                    )
                } else {
                    None
                }
            }
            _ => {
                if lower.contains("hello") || lower.contains("hi") {
                    if npc.is_merchant {
                        Some("Welcome! Right-click me to browse my wares or sell your loot.")
                    } else if is_guard_npc(&npc.name, npc.driver) {
                        Some(
                            "Keep the peace inside the walls, traveler. I'll handle any monsters that wander too close.",
                        )
                    } else {
                        Some("Good day to you, traveler.")
                    }
                } else {
                    None
                }
            }
        };

        reply.map(|r| (npc.name.clone(), r.to_string(), false))
    }
}
