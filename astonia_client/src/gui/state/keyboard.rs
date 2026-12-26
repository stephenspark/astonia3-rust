//! Clipboard paste and keyboard key event dispatch.

use super::*;

pub fn insert_text() {
    if input().vk_shift == 0 {
        return;
    }
    let Some(text) = platform::read_clipboard_text() else {
        return;
    };
    for ch in text.chars() {
        let code = ch as u32;
        if (32..=126).contains(&code) || (160..=255).contains(&code) {
            cmd_proc(code as i32);
        }
    }
}

pub fn gui_keyproc(mut wparam: i32) -> bool {
    match wparam {
        VK_ESCAPE => {
            if crate::render_cfg().chat_focused != 0 {
                crate::gui::cmd::CMD_STATE.with_borrow_mut(|c| {
                    c.cmdline[0] = 0;
                });
                with_render_cfg(|c| c.chat_focused = 0);
                return true;
            }
            if crate::render_cfg().show_overlay != 0 {
                with_render_cfg(|c| c.show_overlay = 0);
                return true;
            }
            if crate::hd_armed_spell().is_some() {
                crate::hd_set_armed_spell(None);
                return true;
            }
            if crate::hd_close_info_card() || crate::hd_close_zone_map() {
                return true;
            }
            let dismissed = POPUP_STATE.with_borrow_mut(|pop| {
                if pop.show_color != 0 {
                    pop.show_color = 0;
                    true
                } else if pop.teleporter != 0 {
                    pop.teleporter = 0;
                    true
                } else if pop.show_tutor != 0 {
                    pop.show_tutor = 0;
                    true
                } else {
                    false
                }
            });
            if dismissed {
                return true;
            }
            let gp = gui_panel();
            if gp.show_look != 0 {
                with_gui_panel(|p| p.show_look = 0);
                return true;
            }
            if gp.display_help != 0 || gp.display_quest != 0 {
                with_gui_panel(|p| {
                    p.display_help = 0;
                    p.display_quest = 0;
                });
                return true;
            }
            cmd_stop();
            with_gui_panel(|p| {
                p.show_look = 0;
                p.display_help = 0;
                p.display_quest = 0;
            });
            with_player_state(|p| p.display_gfx = 0);
            POPUP_STATE.with_borrow_mut(|pop| {
                pop.teleporter = 0;
                pop.show_tutor = 0;
                pop.show_color = 0;
            });
            let mut tl = TARGET_LOCK.get();
            tl.kind = 0;
            tl.cn = 0;
            TARGET_LOCK.set(tl);
            with_render_cfg(|c| {
                c.drawer_mode = 0;
                c.chat_focused = 0;
            });
            true
        }
        VK_F1 => {
            if GUI_RT.with_borrow(|r| r.fkeyitem[0]) != 0 {
                exec_cmd(CMD_USE_FKEYITEM, 0);
            }
            true
        }
        VK_F2 => {
            if GUI_RT.with_borrow(|r| r.fkeyitem[1]) != 0 {
                exec_cmd(CMD_USE_FKEYITEM, 1);
            }
            true
        }
        VK_F3 => {
            if GUI_RT.with_borrow(|r| r.fkeyitem[2]) != 0 {
                exec_cmd(CMD_USE_FKEYITEM, 2);
            }
            true
        }
        VK_F4 => {
            if GUI_RT.with_borrow(|r| r.fkeyitem[3]) != 0 {
                exec_cmd(CMD_USE_FKEYITEM, 3);
            }
            true
        }
        VK_F5 => {
            cmd_speed(1);
            true
        }
        VK_F6 => {
            cmd_speed(0);
            true
        }
        VK_F7 => {
            cmd_speed(2);
            true
        }
        VK_F8 => {
            with_gui_cfg(|c| c.nocut ^= 1);
            true
        }
        VK_F9 => {
            with_gui_panel(|p| {
                if p.display_quest != 0 {
                    p.display_quest = 0;
                } else {
                    p.display_help = 0;
                    p.display_quest = 1;
                }
            });
            true
        }
        VK_F11 => {
            with_gui_panel(|p| {
                if p.display_help != 0 {
                    p.display_help = 0;
                } else {
                    p.display_quest = 0;
                    p.display_help = 1;
                }
            });
            true
        }
        VK_F12 => {
            APP.with_borrow_mut(|app| app.quit = 1);
            true
        }
        VK_RETURN => {
            if POPUP_STATE.with_borrow(|p| p.show_color != 0)
                && render_cfg().chat_focused == 0
                && crate::gui::cmd::CMD_STATE.with_borrow(|c| c.cmdline[0] == 0)
            {
                crate::gui::popups::cmd_color(8);
                return true;
            }
            cmd_proc(CMD_RETURN);
            if render_cfg().action_keys != 0 {
                with_render_cfg(|c| c.chat_focused = 0);
            }
            true
        }
        VK_DELETE => {
            if render_cfg().action_keys == 0 || render_cfg().chat_focused != 0 {
                cmd_proc(CMD_DELETE);
                return true;
            }
            false
        }
        VK_BACK => {
            if render_cfg().action_keys == 0 || render_cfg().chat_focused != 0 {
                cmd_proc(CMD_BACK);
                return true;
            }
            false
        }
        VK_LEFT => {
            if render_cfg().action_keys == 0 || render_cfg().chat_focused != 0 {
                cmd_proc(CMD_LEFT);
                return true;
            }
            false
        }
        VK_RIGHT => {
            if render_cfg().action_keys == 0 || render_cfg().chat_focused != 0 {
                cmd_proc(CMD_RIGHT);
                return true;
            }
            false
        }
        VK_HOME => {
            if render_cfg().action_keys == 0 || render_cfg().chat_focused != 0 {
                cmd_proc(CMD_HOME);
                return true;
            }
            false
        }
        VK_END => {
            if render_cfg().action_keys == 0 || render_cfg().chat_focused != 0 {
                cmd_proc(CMD_END);
                return true;
            }
            false
        }
        VK_UP => {
            if render_cfg().action_keys == 0 || render_cfg().chat_focused != 0 {
                cmd_proc(CMD_UP);
                return true;
            }
            false
        }
        VK_DOWN => {
            if render_cfg().action_keys == 0 || render_cfg().chat_focused != 0 {
                cmd_proc(CMD_DOWN);
                return true;
            }
            false
        }
        VK_INSERT => {
            if render_cfg().action_keys == 0 || render_cfg().chat_focused != 0 {
                insert_text();
                return true;
            }
            false
        }
        VK_PRIOR => {
            dd_text_pageup();
            true
        }
        VK_NEXT => {
            dd_text_pagedown();
            true
        }
        _ => {
            if (VK_NUMPAD0..=VK_NUMPAD9).contains(&wparam) {
                wparam = wparam - 96 + b'0' as i32;
            }
            if !((b'0' as i32..=b'9' as i32).contains(&wparam)
                || (b'A' as i32..=b'Z' as i32).contains(&wparam))
            {
                return false;
            }
            let inp = input();
            if inp.vk_item == 0 && inp.vk_char == 0 && inp.vk_spell == 0 {
                return false;
            }
            let n = (max_keytab as usize).min(30);
            let matched = KEYTAB.with_borrow(|kts| {
                for (idx, kt) in kts.iter().enumerate().take(n) {
                    if kt.keycode != wparam && kt.userdef != wparam {
                        continue;
                    }
                    if (kt.vk_item != 0) != (inp.vk_item != 0) {
                        continue;
                    }
                    if (kt.vk_char != 0) != (inp.vk_char != 0) {
                        continue;
                    }
                    if (kt.vk_spell != 0) != (inp.vk_spell != 0) {
                        continue;
                    }
                    return Some((idx, kt.cl_spell, kt.tgt));
                }
                None
            });
            if let Some((idx, cl_spell, tgt)) = matched {
                if cl_spell != 0 {
                    match tgt {
                        TGT_MAP => exec_cmd(CMD_MAP_CAST_K, cl_spell),
                        TGT_CHR => exec_cmd(CMD_CHR_CAST_K, cl_spell),
                        TGT_SLF => exec_cmd(CMD_SLF_CAST_K, cl_spell),
                        _ => return true,
                    }
                    let now = GUI_RT.with_borrow(|r| r.now);
                    KEYTAB.with_borrow_mut(|kts| kts[idx].usetime = now);
                }
                return true;
            }
            false
        }
    }
}
