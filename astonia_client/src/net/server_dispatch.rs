//! Server-to-client packet stream dispatchers (`process` and `prefetch`).
//! Direct ABI-compatible port of the dispatch loops in `Astonia_3_Client/moac/client.c`.

use crate::net::protocol::{sv_ping, svl_conname, svl_exit, svl_name, svl_ping, svl_text};
use crate::net::server_effects::{sv_ceffect, sv_name, sv_ueffect, svl_ceffect};
use crate::net::server_map::{
    auto_tick, sv_map01, sv_map10, sv_map11, sv_scroll_down, sv_scroll_left, sv_scroll_leftdown,
    sv_scroll_leftup, sv_scroll_right, sv_scroll_rightdown, sv_scroll_rightup, sv_scroll_up,
};
use crate::net::server_state::{
    sv_act, sv_companion, sv_concnt, sv_conname, sv_container, sv_contype, sv_cprice, sv_cycles,
    sv_endurance, sv_exit, sv_exp, sv_exp_used, sv_fightmode, sv_gold, sv_itemprice, sv_lifeshield,
    sv_logindone, sv_lookinv, sv_mil_exp, sv_mirror, sv_price, sv_prof, sv_questlog, sv_realtime,
    sv_server, sv_setcitem, sv_sethp, sv_setitem, sv_setmana, sv_setorigin, sv_setrage, sv_settick,
    sv_setval, sv_special, sv_speedmode, sv_teleport, sv_text, sv_tickrate,
};
use crate::net::{sv_unique, SYNC, WORLD};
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

const SV_MAP01: u8 = 64;
const SV_MAP10: u8 = 128;
const SV_MAP11: u8 = 64 + 128;

const QUESTLOG_LEN: usize = 101 + std::mem::size_of::<CShrinePpd>();
const COMPANION_LEN: usize = 20;
const Q_SIZE: usize = 16;

#[repr(C)]
pub struct CQueueSlot {
    pub buf: [u8; 131_072],
    pub size: i32,
}

const _: () = assert!(std::mem::size_of::<CQueueSlot>() == 131_076);

pub fn process(mut buf: *const u8, mut size: i32) {
    if buf.is_null() {
        return;
    }
    let mut panic_cnt = 0i32;
    let mut last = -1i32;
    unsafe {
        while size > 0 && panic_cnt < 20_000 {
            panic_cnt += 1;
            let op = *buf;
            let map_tag = op & (64 + 128);
            let len = if map_tag == SV_MAP01 {
                WORLD.with_borrow_mut(|w| sv_map01(buf, &mut last, w.map.as_mut_ptr()))
            } else if map_tag == SV_MAP10 {
                WORLD.with_borrow_mut(|w| sv_map10(buf, &mut last, w.map.as_mut_ptr()))
            } else if map_tag == SV_MAP11 {
                WORLD.with_borrow_mut(|w| sv_map11(buf, &mut last, w.map.as_mut_ptr()))
            } else {
                match op {
                    SV_SCROLL_UP => {
                        WORLD.with_borrow_mut(|w| sv_scroll_up(w.map.as_mut_ptr()));
                        1
                    }
                    SV_SCROLL_DOWN => {
                        WORLD.with_borrow_mut(|w| sv_scroll_down(w.map.as_mut_ptr()));
                        1
                    }
                    SV_SCROLL_LEFT => {
                        WORLD.with_borrow_mut(|w| sv_scroll_left(w.map.as_mut_ptr()));
                        1
                    }
                    SV_SCROLL_RIGHT => {
                        WORLD.with_borrow_mut(|w| sv_scroll_right(w.map.as_mut_ptr()));
                        1
                    }
                    SV_SCROLL_LEFTUP => {
                        WORLD.with_borrow_mut(|w| sv_scroll_leftup(w.map.as_mut_ptr()));
                        1
                    }
                    SV_SCROLL_LEFTDOWN => {
                        WORLD.with_borrow_mut(|w| sv_scroll_leftdown(w.map.as_mut_ptr()));
                        1
                    }
                    SV_SCROLL_RIGHTUP => {
                        WORLD.with_borrow_mut(|w| sv_scroll_rightup(w.map.as_mut_ptr()));
                        1
                    }
                    SV_SCROLL_RIGHTDOWN => {
                        WORLD.with_borrow_mut(|w| sv_scroll_rightdown(w.map.as_mut_ptr()));
                        1
                    }

                    SV_SETVAL0 => {
                        sv_setval(buf, 0);
                        4
                    }
                    SV_SETVAL1 => {
                        sv_setval(buf, 1);
                        4
                    }

                    SV_SETHP => {
                        sv_sethp(buf);
                        3
                    }
                    SV_SETMANA => {
                        sv_setmana(buf);
                        3
                    }
                    SV_SETRAGE => {
                        sv_setrage(buf);
                        3
                    }
                    SV_ENDURANCE => {
                        sv_endurance(buf);
                        3
                    }
                    SV_LIFESHIELD => {
                        sv_lifeshield(buf);
                        3
                    }

                    SV_SETITEM => {
                        sv_setitem(buf);
                        10
                    }
                    SV_SETORIGIN => {
                        sv_setorigin(buf);
                        5
                    }
                    SV_SETTICK => {
                        sv_settick(buf);
                        5
                    }
                    SV_SETCITEM => {
                        sv_setcitem(buf);
                        9
                    }

                    SV_ACT => {
                        sv_act(buf);
                        7
                    }
                    SV_EXIT => sv_exit(buf),
                    SV_TEXT => sv_text(buf),
                    SV_NAME => sv_name(buf),

                    SV_CONTAINER => {
                        sv_container(buf);
                        6
                    }
                    SV_PRICE => {
                        sv_price(buf);
                        6
                    }
                    SV_CPRICE => {
                        sv_cprice(buf);
                        5
                    }
                    SV_CONCNT => {
                        sv_concnt(buf);
                        2
                    }
                    SV_ITEMPRICE => {
                        sv_itemprice(buf);
                        6
                    }
                    SV_CONTYPE => {
                        sv_contype(buf);
                        2
                    }
                    SV_CONNAME => sv_conname(buf),

                    SV_GOLD => {
                        sv_gold(buf);
                        5
                    }
                    SV_EXP => {
                        sv_exp(buf);
                        5
                    }
                    SV_EXP_USED => {
                        sv_exp_used(buf);
                        5
                    }
                    SV_MIL_EXP => {
                        sv_mil_exp(buf);
                        5
                    }
                    SV_LOOKINV => {
                        sv_lookinv(buf);
                        17 + 12 * 4
                    }
                    SV_CYCLES => {
                        sv_cycles(buf);
                        5
                    }
                    SV_CEFFECT => sv_ceffect(buf),
                    SV_UEFFECT => {
                        sv_ueffect(buf);
                        9
                    }

                    SV_SERVER => {
                        sv_server(buf);
                        7
                    }
                    SV_REALTIME => {
                        sv_realtime(buf);
                        5
                    }
                    SV_SPEEDMODE => {
                        sv_speedmode(buf);
                        2
                    }
                    SV_FIGHTMODE => {
                        sv_fightmode(buf);
                        2
                    }
                    SV_LOGINDONE => {
                        sv_logindone();
                        1
                    }
                    SV_SPECIAL => {
                        sv_special(buf);
                        13
                    }
                    SV_TELEPORT => {
                        sv_teleport(buf);
                        13
                    }
                    SV_MIRROR => {
                        sv_mirror(buf);
                        5
                    }
                    SV_PROF => {
                        sv_prof(buf);
                        21
                    }
                    SV_PING => sv_ping(buf),
                    SV_UNIQUE => {
                        sv_unique(buf);
                        5
                    }
                    SV_QUESTLOG => {
                        sv_questlog(buf);
                        QUESTLOG_LEN as i32
                    }
                    SV_COMPANION => {
                        sv_companion(buf);
                        COMPANION_LEN as i32
                    }
                    SV_TICKRATE => {
                        sv_tickrate(buf);
                        2
                    }

                    _ => return,
                }
            };
            size -= len;
            buf = buf.add(len as usize);
        }

        if size != 0 {
            eprintln!("PANIC! size={size}");
            std::process::exit(1);
        }
    }
}

pub fn prefetch(mut buf: *const u8, mut size: i32) {
    if buf.is_null() {
        return;
    }
    let mut panic_cnt = 0i32;
    let mut last = -1i32;
    unsafe {
        WORLD.with_borrow_mut(|w| {
            let target_map = w.map2.as_mut_ptr();
            while size > 0 && panic_cnt < 20_000 {
                panic_cnt += 1;
                let op = *buf;
                let map_tag = op & (64 + 128);
                let len = if map_tag == SV_MAP01 {
                    sv_map01(buf, &mut last, target_map)
                } else if map_tag == SV_MAP10 {
                    sv_map10(buf, &mut last, target_map)
                } else if map_tag == SV_MAP11 {
                    sv_map11(buf, &mut last, target_map)
                } else {
                    match op {
                        SV_SCROLL_UP => {
                            sv_scroll_up(target_map);
                            1
                        }
                        SV_SCROLL_DOWN => {
                            sv_scroll_down(target_map);
                            1
                        }
                        SV_SCROLL_LEFT => {
                            sv_scroll_left(target_map);
                            1
                        }
                        SV_SCROLL_RIGHT => {
                            sv_scroll_right(target_map);
                            1
                        }
                        SV_SCROLL_LEFTUP => {
                            sv_scroll_leftup(target_map);
                            1
                        }
                        SV_SCROLL_LEFTDOWN => {
                            sv_scroll_leftdown(target_map);
                            1
                        }
                        SV_SCROLL_RIGHTUP => {
                            sv_scroll_rightup(target_map);
                            1
                        }
                        SV_SCROLL_RIGHTDOWN => {
                            sv_scroll_rightdown(target_map);
                            1
                        }

                        SV_SETVAL0 | SV_SETVAL1 => 4,
                        SV_SETHP | SV_SETMANA | SV_SETRAGE | SV_ENDURANCE | SV_LIFESHIELD => 3,
                        SV_SETITEM => 10,
                        SV_SETORIGIN | SV_SETTICK => 5,
                        SV_SETCITEM => 9,
                        SV_ACT => 7,

                        SV_TEXT => svl_text(buf),
                        SV_EXIT => svl_exit(buf),
                        SV_NAME => svl_name(buf),

                        SV_CONTAINER | SV_PRICE | SV_ITEMPRICE => 6,
                        SV_CPRICE | SV_MIRROR | SV_GOLD | SV_EXP | SV_EXP_USED | SV_MIL_EXP
                        | SV_CYCLES | SV_REALTIME | SV_UNIQUE => 5,
                        SV_CONCNT | SV_CONTYPE | SV_SPEEDMODE | SV_FIGHTMODE => 2,
                        SV_CONNAME => svl_conname(buf),
                        SV_LOOKINV => 17 + 12 * 4,
                        SV_CEFFECT => svl_ceffect(buf),
                        SV_UEFFECT => 9,
                        SV_SERVER => 7,
                        SV_LOGINDONE => 1,
                        SV_SPECIAL | SV_TELEPORT => 13,
                        SV_PROF => 21,
                        SV_PING => svl_ping(buf),
                        SV_QUESTLOG => QUESTLOG_LEN as i32,
                        SV_COMPANION => COMPANION_LEN as i32,
                        SV_TICKRATE => 2,

                        _ => {
                            crate::log_note!("got illegal command {}", op as i32);
                            std::process::exit(1);
                        }
                    }
                };
                size -= len;
                buf = buf.add(len as usize);
            }
        });

        if size != 0 {
            eprintln!("2 PANIC! size={size}");
            std::process::exit(1);
        }
    }
}

pub fn do_tick() -> i32 {
    let Some((idx, pkt)) = SYNC.with_borrow(|s| {
        if s.q_size <= 0 {
            return None;
        }
        let idx = (s.q_out.max(0) as usize) % Q_SIZE;
        let slot = &s.queue[idx];
        let n = slot.size.max(0) as usize;
        Some((idx, slot.buf[..n].to_vec()))
    }) else {
        return 0;
    };

    WORLD.with_borrow_mut(|w| auto_tick(w.map.as_mut_ptr()));
    process(pkt.as_ptr(), pkt.len() as i32);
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
