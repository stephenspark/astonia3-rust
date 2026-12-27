//! Server-to-client packet stream dispatchers (`process` and `prefetch`).
//! Bounds-checked slice parsers that reject malformed or truncated server frames safely.

use crate::net::protocol::{sv_ping, svl_conname, svl_exit, svl_name, svl_ping, svl_text};
use crate::net::server_effects::{sv_ceffect, sv_name, sv_ueffect, svl_ceffect};
use crate::net::server_map::{
    auto_tick, sv_map01, sv_map10, sv_map11, sv_scroll_down, sv_scroll_left, sv_scroll_leftdown,
    sv_scroll_leftup, sv_scroll_right, sv_scroll_rightdown, sv_scroll_rightup, sv_scroll_up,
};
use crate::net::server_state::{
    sv_act, sv_companion, sv_concnt, sv_conname, sv_container, sv_contype, sv_cprice, sv_cycles,
    sv_endurance, sv_equip, sv_exit, sv_exp, sv_exp_used, sv_fightmode, sv_gold, sv_itemprice,
    sv_lifeshield, sv_logindone, sv_lookinv, sv_mil_exp, sv_mirror, sv_price, sv_prof, sv_questlog,
    sv_realtime, sv_server, sv_setcitem, sv_sethp, sv_setitem, sv_setmana, sv_setorigin,
    sv_setrage, sv_settick, sv_setval, sv_special, sv_speedmode, sv_teleport, sv_text, sv_tickrate,
};
use crate::net::{NET, SYNC, WORLD, sv_unique};
use crate::questlog::CShrinePpd;

const SV_SCROLL_UP: u8 = 1;
const SV_SCROLL_DOWN: u8 = 2;
const SV_SCROLL_LEFT: u8 = 3;
const SV_SCROLL_RIGHT: u8 = 4;
const SV_SCROLL_LEFTUP: u8 = 5;
const SV_SCROLL_RIGHTUP: u8 = 6;
const SV_SCROLL_LEFTDOWN: u8 = 7;
const SV_SCROLL_RIGHTDOWN: u8 = 8;
const SV_TEXT: u8 = 9;
const SV_SETVAL0: u8 = 10;
const SV_SETVAL1: u8 = 11;
const SV_SETHP: u8 = 12;
const SV_SETMANA: u8 = 13;
const SV_SETITEM: u8 = 14;
const SV_SETORIGIN: u8 = 15;
const SV_SETTICK: u8 = 16;
const SV_SETCITEM: u8 = 17;
const SV_ACT: u8 = 18;
const SV_EXIT: u8 = 19;
const SV_NAME: u8 = 20;
const SV_SERVER: u8 = 21;
const SV_CONTAINER: u8 = 22;
const SV_CONCNT: u8 = 23;
const SV_ENDURANCE: u8 = 24;
const SV_LIFESHIELD: u8 = 25;
const SV_EXP: u8 = 26;
const SV_EXP_USED: u8 = 27;
const SV_PRICE: u8 = 28;
const SV_CPRICE: u8 = 29;
const SV_GOLD: u8 = 30;
const SV_LOOKINV: u8 = 31;
const SV_ITEMPRICE: u8 = 32;
const SV_CYCLES: u8 = 33;
const SV_CEFFECT: u8 = 34;
const SV_UEFFECT: u8 = 35;
const SV_REALTIME: u8 = 36;
const SV_SPEEDMODE: u8 = 37;
const SV_FIGHTMODE: u8 = 38;
const SV_CONTYPE: u8 = 39;
const SV_CONNAME: u8 = 40;
const SV_LOGINDONE: u8 = 43;
const SV_SPECIAL: u8 = 44;
const SV_TELEPORT: u8 = 45;
const SV_SETRAGE: u8 = 46;
const SV_MIRROR: u8 = 47;
const SV_PROF: u8 = 48;
const SV_PING: u8 = 49;
const SV_UNIQUE: u8 = 50;
const SV_MIL_EXP: u8 = 51;
const SV_QUESTLOG: u8 = 52;
const SV_COMPANION: u8 = 53;
const SV_TICKRATE: u8 = 54;
const SV_EQUIP: u8 = 55;

const SV_MAP01: u8 = 64;
const SV_MAP10: u8 = 128;
const SV_MAP11: u8 = 64 + 128;

const QUESTLOG_LEN: usize = 101 + std::mem::size_of::<CShrinePpd>();
const COMPANION_LEN: usize = 20;
const Q_SIZE: usize = 16;

pub struct CQueueSlot {
    pub buf: Box<[u8]>,
    pub size: i32,
}

impl CQueueSlot {
    pub fn new() -> Self {
        Self { buf: vec![0u8; 131_072].into_boxed_slice(), size: 0 }
    }
}

#[inline]
fn fixed_len(rem: &[u8], needed: usize) -> Option<usize> {
    (rem.len() >= needed).then_some(needed)
}

/// Parse and apply a decompressed server frame safely. Returns `false` if truncated or malformed.
pub fn process(mut rem: &[u8]) -> bool {
    let mut panic_cnt = 0i32;
    let mut last = -1i32;
    while !rem.is_empty() && panic_cnt < 20_000 {
        panic_cnt += 1;
        let op = rem[0];
        let map_tag = op & (64 + 128);
        let len_opt = if map_tag == SV_MAP01 {
            WORLD.with_borrow_mut(|w| sv_map01(rem, &mut last, &mut w.map))
        } else if map_tag == SV_MAP10 {
            WORLD.with_borrow_mut(|w| sv_map10(rem, &mut last, &mut w.map))
        } else if map_tag == SV_MAP11 {
            WORLD.with_borrow_mut(|w| sv_map11(rem, &mut last, &mut w.map))
        } else {
            match op {
                SV_SCROLL_UP => {
                    WORLD.with_borrow_mut(|w| sv_scroll_up(&mut w.map));
                    Some(1)
                }
                SV_SCROLL_DOWN => {
                    WORLD.with_borrow_mut(|w| sv_scroll_down(&mut w.map));
                    Some(1)
                }
                SV_SCROLL_LEFT => {
                    WORLD.with_borrow_mut(|w| sv_scroll_left(&mut w.map));
                    Some(1)
                }
                SV_SCROLL_RIGHT => {
                    WORLD.with_borrow_mut(|w| sv_scroll_right(&mut w.map));
                    Some(1)
                }
                SV_SCROLL_LEFTUP => {
                    WORLD.with_borrow_mut(|w| sv_scroll_leftup(&mut w.map));
                    Some(1)
                }
                SV_SCROLL_LEFTDOWN => {
                    WORLD.with_borrow_mut(|w| sv_scroll_leftdown(&mut w.map));
                    Some(1)
                }
                SV_SCROLL_RIGHTUP => {
                    WORLD.with_borrow_mut(|w| sv_scroll_rightup(&mut w.map));
                    Some(1)
                }
                SV_SCROLL_RIGHTDOWN => {
                    WORLD.with_borrow_mut(|w| sv_scroll_rightdown(&mut w.map));
                    Some(1)
                }

                SV_SETVAL0 => sv_setval(rem, 0),
                SV_SETVAL1 => sv_setval(rem, 1),
                SV_SETHP => sv_sethp(rem),
                SV_SETMANA => sv_setmana(rem),
                SV_SETRAGE => sv_setrage(rem),
                SV_ENDURANCE => sv_endurance(rem),
                SV_LIFESHIELD => sv_lifeshield(rem),
                SV_SETITEM => sv_setitem(rem),
                SV_SETORIGIN => sv_setorigin(rem),
                SV_SETTICK => sv_settick(rem),
                SV_SETCITEM => sv_setcitem(rem),
                SV_ACT => sv_act(rem),
                SV_EXIT => sv_exit(rem),
                SV_TEXT => sv_text(rem),
                SV_NAME => sv_name(rem),
                SV_CONTAINER => sv_container(rem),
                SV_PRICE => sv_price(rem),
                SV_CPRICE => sv_cprice(rem),
                SV_CONCNT => sv_concnt(rem),
                SV_ITEMPRICE => sv_itemprice(rem),
                SV_CONTYPE => sv_contype(rem),
                SV_CONNAME => sv_conname(rem),
                SV_GOLD => sv_gold(rem),
                SV_EXP => sv_exp(rem),
                SV_EXP_USED => sv_exp_used(rem),
                SV_MIL_EXP => sv_mil_exp(rem),
                SV_LOOKINV => sv_lookinv(rem),
                SV_CYCLES => sv_cycles(rem),
                SV_CEFFECT => sv_ceffect(rem),
                SV_UEFFECT => sv_ueffect(rem),
                SV_SERVER => sv_server(rem),
                SV_REALTIME => sv_realtime(rem),
                SV_SPEEDMODE => sv_speedmode(rem),
                SV_FIGHTMODE => sv_fightmode(rem),
                SV_LOGINDONE => {
                    sv_logindone();
                    Some(1)
                }
                SV_SPECIAL => sv_special(rem),
                SV_TELEPORT => sv_teleport(rem),
                SV_MIRROR => sv_mirror(rem),
                SV_PROF => sv_prof(rem),
                SV_PING => sv_ping(rem),
                SV_UNIQUE => sv_unique(rem),
                SV_QUESTLOG => sv_questlog(rem),
                SV_COMPANION => sv_companion(rem),
                SV_TICKRATE => sv_tickrate(rem),
                SV_EQUIP => sv_equip(rem),
                _ => {
                    crate::log_note!("process: unknown opcode {}", op as i32);
                    None
                }
            }
        };

        let Some(len) = len_opt else {
            crate::log_note!("process: rejected malformed/truncated packet op={}", op as i32);
            NET.with_borrow_mut(|n| n.kicked_out = 1);
            return false;
        };
        if len == 0 || len > rem.len() {
            NET.with_borrow_mut(|n| n.kicked_out = 1);
            return false;
        }
        rem = &rem[len..];
    }

    if !rem.is_empty() {
        crate::log_note!("process: command count cap exceeded ({} bytes remaining)", rem.len());
        NET.with_borrow_mut(|n| n.kicked_out = 1);
        return false;
    }
    true
}

/// Validate and apply map-lookahead updates on `map2` safely. Returns `false` on malformed input.
pub fn prefetch(mut rem: &[u8]) -> bool {
    let mut panic_cnt = 0i32;
    let mut last = -1i32;
    let ok = WORLD.with_borrow_mut(|w| {
        let target_map = &mut w.map2;
        while !rem.is_empty() && panic_cnt < 20_000 {
            panic_cnt += 1;
            let op = rem[0];
            let map_tag = op & (64 + 128);
            let len_opt = if map_tag == SV_MAP01 {
                sv_map01(rem, &mut last, target_map)
            } else if map_tag == SV_MAP10 {
                sv_map10(rem, &mut last, target_map)
            } else if map_tag == SV_MAP11 {
                sv_map11(rem, &mut last, target_map)
            } else {
                match op {
                    SV_SCROLL_UP => {
                        sv_scroll_up(target_map);
                        Some(1)
                    }
                    SV_SCROLL_DOWN => {
                        sv_scroll_down(target_map);
                        Some(1)
                    }
                    SV_SCROLL_LEFT => {
                        sv_scroll_left(target_map);
                        Some(1)
                    }
                    SV_SCROLL_RIGHT => {
                        sv_scroll_right(target_map);
                        Some(1)
                    }
                    SV_SCROLL_LEFTUP => {
                        sv_scroll_leftup(target_map);
                        Some(1)
                    }
                    SV_SCROLL_LEFTDOWN => {
                        sv_scroll_leftdown(target_map);
                        Some(1)
                    }
                    SV_SCROLL_RIGHTUP => {
                        sv_scroll_rightup(target_map);
                        Some(1)
                    }
                    SV_SCROLL_RIGHTDOWN => {
                        sv_scroll_rightdown(target_map);
                        Some(1)
                    }

                    SV_SETVAL0 | SV_SETVAL1 => fixed_len(rem, 4),
                    SV_SETHP | SV_SETMANA | SV_SETRAGE | SV_ENDURANCE | SV_LIFESHIELD => {
                        fixed_len(rem, 3)
                    }
                    SV_SETITEM => fixed_len(rem, 10),
                    SV_SETORIGIN | SV_SETTICK => fixed_len(rem, 5),
                    SV_SETCITEM => fixed_len(rem, 9),
                    SV_ACT => fixed_len(rem, 7),

                    SV_TEXT => svl_text(rem),
                    SV_EXIT => svl_exit(rem),
                    SV_NAME => svl_name(rem),

                    SV_CONTAINER | SV_PRICE | SV_ITEMPRICE => fixed_len(rem, 6),
                    SV_CPRICE | SV_MIRROR | SV_GOLD | SV_EXP | SV_EXP_USED | SV_MIL_EXP
                    | SV_CYCLES | SV_REALTIME | SV_UNIQUE => fixed_len(rem, 5),
                    SV_CONCNT | SV_CONTYPE | SV_SPEEDMODE | SV_FIGHTMODE => fixed_len(rem, 2),
                    SV_CONNAME => svl_conname(rem),
                    SV_LOOKINV => fixed_len(rem, 17 + 12 * 4),
                    SV_CEFFECT => svl_ceffect(rem),
                    SV_UEFFECT => fixed_len(rem, 9),
                    SV_SERVER => fixed_len(rem, 7),
                    SV_LOGINDONE => fixed_len(rem, 1),
                    SV_SPECIAL | SV_TELEPORT => fixed_len(rem, 13),
                    SV_PROF => fixed_len(rem, 21),
                    SV_PING => svl_ping(rem),
                    SV_QUESTLOG => fixed_len(rem, QUESTLOG_LEN),
                    SV_COMPANION => fixed_len(rem, COMPANION_LEN),
                    SV_TICKRATE => fixed_len(rem, 2),
                    SV_EQUIP => fixed_len(rem, 5),

                    _ => {
                        crate::log_note!("got illegal command {}", op as i32);
                        None
                    }
                }
            };
            let Some(len) = len_opt else {
                return false;
            };
            if len == 0 || len > rem.len() {
                return false;
            }
            rem = &rem[len..];
        }
        rem.is_empty()
    });

    if !ok {
        crate::log_note!("prefetch: rejected malformed/truncated server frame");
        NET.with_borrow_mut(|n| n.kicked_out = 1);
    }
    ok
}

pub fn do_tick() -> i32 {
    let Some((idx, pkt)) = SYNC.with_borrow(|s| {
        if s.q_size <= 0 {
            return None;
        }
        let idx = (s.q_out.max(0) as usize) % Q_SIZE;
        let slot = &s.queue[idx];
        let n = (slot.size.max(0) as usize).min(slot.buf.len());
        Some((idx, slot.buf[..n].to_vec()))
    }) else {
        return 0;
    };

    WORLD.with_borrow_mut(|w| auto_tick(&mut w.map));
    process(&pkt);
    SYNC.with_borrow_mut(|s| {
        s.q_out = ((idx + 1) % Q_SIZE) as i32;
        s.q_size -= 1;

        s.tick += 1;
        if s.tick % s.tickrate.clamp(12, 120) == 0 {
            s.realtime += 1;
        }
    });
    1
}
