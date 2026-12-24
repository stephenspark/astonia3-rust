//! Modifier key state tracking and command button state sync.

use super::*;

pub fn gui_is_alt_down() -> i32 {
    if (platform::is_focused() && platform::alt_down()) || crate::autotest::force_alt() {
        1
    } else {
        0
    }
}

pub unsafe fn set_cmd_cursor(cmd: i32) {
    use platform::GameCursor;
    let cursor = match cmd {
        CMD_MAP_MOVE => GameCursor::Default,
        CMD_MAP_DROP | CMD_INV_DROP | CMD_WEA_DROP | CMD_CON_DROP | CMD_CON_FASTDROP
        | CMD_DROP_GOLD => GameCursor::System(CursorIcon::Grabbing),
        CMD_ITM_TAKE | CMD_INV_TAKE | CMD_WEA_TAKE | CMD_CON_TAKE | CMD_CON_FASTTAKE
        | CMD_TAKE_GOLD | CMD_TELEPORT => GameCursor::System(CursorIcon::Grab),
        CMD_ITM_USE | CMD_INV_USE | CMD_WEA_USE | CMD_HELP_NEXT | CMD_HELP_PREV
        | CMD_HELP_CLOSE | CMD_HELP | CMD_QUEST | CMD_EXIT | CMD_NOLOOK | CMD_COLOR => {
            GameCursor::System(CursorIcon::Pointer)
        }
        CMD_ITM_USE_WITH | CMD_INV_USE_WITH | CMD_WEA_USE_WITH => {
            GameCursor::System(CursorIcon::Alias)
        }
        CMD_CHR_ATTACK => GameCursor::Attack,
        CMD_CHR_GIVE => GameCursor::System(CursorIcon::Copy),
        CMD_INV_SWAP | CMD_WEA_SWAP | CMD_CON_SWAP => GameCursor::System(CursorIcon::Move),
        CMD_CON_BUY | CMD_CON_FASTBUY | CMD_CON_SELL | CMD_CON_FASTSELL => {
            GameCursor::System(CursorIcon::Pointer)
        }
        CMD_MAP_LOOK | CMD_ITM_LOOK | CMD_CHR_LOOK | CMD_INV_LOOK | CMD_WEA_LOOK | CMD_CON_LOOK => {
            GameCursor::System(CursorIcon::Help)
        }
        CMD_MAP_CAST_L | CMD_ITM_CAST_L | CMD_CHR_CAST_L | CMD_MAP_CAST_R | CMD_ITM_CAST_R
        | CMD_CHR_CAST_R => GameCursor::Spell,
        CMD_SPL_SET_L | CMD_SPL_SET_R | CMD_SPEED0 | CMD_SPEED1 | CMD_SPEED2 | CMD_COMBAT0
        | CMD_COMBAT1 | CMD_COMBAT2 => GameCursor::System(CursorIcon::Pointer),
        CMD_SKL_RAISE => GameCursor::System(CursorIcon::Cell),
        CMD_SAY_HITSEL => GameCursor::System(CursorIcon::Text),
        CMD_JUNK_ITEM => GameCursor::System(CursorIcon::NotAllowed),
        CMD_HELP_MISC => {
            let s = sel();
            if s.helpsel != -1 || s.questsel != -1 {
                GameCursor::System(CursorIcon::Pointer)
            } else {
                GameCursor::Default
            }
        }
        _ => GameCursor::Default,
    };

    platform::set_game_cursor(cursor);
}

pub fn set_cmd_key_states() {
    let (px, py) = platform::cursor_pos();
    let (mut lx, mut ly) = (px, py);
    dd_window_to_logical(px, py, &mut lx, &mut ly);
    let xo = view().x_offset;
    let yo = view().y_offset;
    with_input(|i| {
        i.vk_shift = if platform::shift_down() { 0x8000 } else { 0 };
        i.vk_control =
            if platform::ctrl_down() || crate::autotest::force_ctrl() { 0x8000 } else { 0 };
        i.vk_alt = if platform::alt_down() || crate::autotest::force_alt() { 0x8000 } else { 0 };

        i.vk_char = i.vk_control;
        i.vk_item = i.vk_shift;
        i.vk_spell = i.vk_alt;

        i.mousex = lx - xo;
        i.mousey = ly - yo;
    });
}

pub unsafe fn set_cmd_states() {
    set_cmd_key_states();
    let tick = SYNC.with_borrow(|s| s.tick);
    WORLD.with_borrow_mut(|w| set_map_values(w.map.as_mut_ptr(), &w.player, tick));

    let cmn = mapmn(MAPDX / 2, MAPDY / 2);
    let (xadd, yadd, step, duration, cn, name_buf) = WORLD.with_borrow(|w| {
        let cell = &w.map[cmn];
        let cn = cell.cn as usize;
        let nb = if cn != 0 && cn < 4096 && w.player[cn].name[0] != 0 {
            Some(w.player[cn].name)
        } else {
            None
        };
        (cell.xadd as i32, cell.yadd as i32, cell.step, cell.duration, cn, nb)
    });
    let _ = cn;
    set_mapadd(-xadd, -yadd);
    let plr_off = PLR_GFX_OFF.get();
    hd_set_cam_subpixel(-(plr_off.fx - xadd as f32), -(plr_off.fy - yadd as f32));
    let cam_wx = (player_state().originx - player_state().originy) as f32 * 20.0 + plr_off.fx;
    let cam_wy = (player_state().originx + player_state().originy) as f32 * 10.0 + plr_off.fy;
    hd_set_cam_world_pos(cam_wx, cam_wy);
    crate::autotest::record_cam_sample(
        (cam_wx, cam_wy),
        crate::render_cfg().subtick_alpha,
        SYNC.with_borrow(|s| s.tick),
        step,
        duration,
        (player_state().originx, player_state().originy),
    );

    if gui_panel().update_skltab != 0 {
        set_skltab();
        with_gui_panel(|p| p.update_skltab = 0);
    }
    let con_cnt = CON.with_borrow(|c| c.cnt);
    if GUI_RT.with_borrow(|r| r.oldconcnt) != con_cnt {
        let (conoff, skloff) = with_gui_panel(|p| {
            p.conoff = 0;
            p.max_conoff = (con_cnt / CONDX) - CONDY;
            (p.conoff, p.skloff)
        });
        GUI_RT.with_borrow_mut(|r| r.oldconcnt = con_cnt);
        set_conoff(0, conoff);
        set_skloff(0, skloff);
    }
    with_gui_panel(|p| p.max_invoff = ((INVENTORYSIZE as i32 - 30) / INVDX) - INVDY);
    set_button_flags();

    with_sel(|s| s.plrmn = cmn as i32);

    let name_bytes: &[u8] = match &name_buf {
        Some(raw) => {
            let len = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
            &raw[..len]
        }
        None => b"Someone",
    };
    let name_str = std::str::from_utf8(name_bytes).unwrap_or("Someone");

    let (srv, port) = NET.with_borrow(|n| (n.target_server as u32, n.target_port as u32));
    let mut buf = [0u8; 256];
    let mut w = &mut buf[..255];
    let _ = write!(
        w,
        "{} - Astonia 3 v{}.{}.{} - ({}.{}.{}.{}:{})",
        name_str,
        (VERSION >> 16) & 255,
        (VERSION >> 8) & 255,
        VERSION & 255,
        (srv >> 24) & 255,
        (srv >> 16) & 255,
        (srv >> 8) & 255,
        srv & 255,
        port
    );
    let len = 255 - w.len();
    buf[len] = 0;
    GUI_RT.with_borrow_mut(|r| {
        if r.title_cache[..=len] != buf[..=len] {
            if let Ok(title) = std::str::from_utf8(&buf[..len]) {
                platform::set_title(title);
            }
            r.title_cache = buf;
        }
    });

    GUI_RT.with_borrow_mut(|r| {
        r.fkeyitem = [0; 4];
        for i in 30..INVENTORYSIZE {
            let c = (i - 2) % 4;
            if r.fkeyitem[c] == 0 && is_fkey_use_item(i as i32) != 0 {
                r.fkeyitem[c] = i as i32;
            }
        }
    });

    let inp = input();
    if sel().capbut != -1 {
        if sel().capbut == BUT_GLD {
            let sign = if inp.mousedy <= 0 { 1 } else { -1 };
            with_sel(|s| {
                s.takegold += (inp.mousedy / 2) * (inp.mousedy / 2) * sign;
                if s.takegold < 0 {
                    s.takegold = 0;
                }
                if s.takegold > vitals().gold {
                    s.takegold = vitals().gold;
                }
            });
            with_input(|i| i.mousedy = 0);
        }
        return;
    }

    with_sel(|s| {
        s.butsel = -1;
        s.mapsel = -1;
        s.itmsel = -1;
        s.chrsel = -1;
        s.invsel = -1;
        s.weasel = -1;
        s.consel = -1;
        s.splsel = -1;
        s.sklsel = -1;
        s.telsel = -1;
        s.helpsel = -1;
        s.colsel = -1;
        s.skl_look_sel = -1;
        s.questsel = -1;
    });

    if hd_overlay_captures_mouse(inp.mousex + view().x_offset, inp.mousey + view().y_offset) != 0 {
        with_sel(|s| {
            s.lcmd = CMD_NONE;
            s.rcmd = CMD_NONE;
        });
        set_cmd_cursor(CMD_NONE);
        return;
    }

    let telsel = get_teleport(inp.mousex, inp.mousey);
    if telsel != -1 {
        with_sel(|s| {
            s.telsel = telsel;
            s.butsel = BUT_TEL;
        });
    }

    let colsel = get_color(inp.mousex, inp.mousey);
    if colsel != -1 {
        with_sel(|s| {
            s.colsel = colsel;
            s.butsel = BUT_COLOR;
        });
    }

    if render_cfg().modern_hud != 0
        && POPUP_STATE.with_borrow(|p| p.show_tutor != 0)
        && sel().butsel == -1
    {
        let sx = inp.mousex + view().x_offset;
        let sy = inp.mousey + view().y_offset;
        let target_active = TARGET_LOCK.get().kind == 1;
        let rect = crate::gui::layout::compute_modern_tutor_rect(
            view().XRES,
            view().YRES,
            target_active,
            3,
        );
        let hit = crate::gui::layout::hit_test_modern_tutor(sx, sy, rect);
        if hit == 1 {
            with_sel(|s| {
                s.butsel = BUT_HELP_MISC;
                s.lcmd = CMD_NONE;
            });
            POPUP_STATE.with_borrow_mut(|p| p.show_tutor = 0);
        } else if hit == 0 {
            with_sel(|s| s.butsel = BUT_HELP_MISC);
        }
    }

    let gp = gui_panel();
    if (gp.display_help != 0 || gp.display_quest != 0) && sel().butsel == -1 {
        if render_cfg().modern_hud != 0 {
            let [px0, py0, px1, py1] = crate::gui::layout::compute_modern_help_quest_rect(
                view().XRES,
                view().YRES,
                view().x_offset,
                view().y_offset,
            );
            let lx = inp.mousex - px0;
            let ly = inp.mousey - py0;
            let (reopen_mask, total_pages) = if gp.display_quest != 0 && gp.display_quest != 10 {
                let snap = crate::questlog::get_quest_page_snapshot(
                    gp.display_quest,
                    crate::gui::layout::MODERN_QUEST_CARDS_PER_PAGE,
                );
                (snap.reopen_mask, snap.total_pages)
            } else {
                (0, 1)
            };
            match crate::gui::layout::hit_test_modern_help_quest(
                (lx, ly),
                (px1 - px0, py1 - py0),
                gp.display_help,
                gp.display_quest,
                reopen_mask,
                total_pages,
            ) {
                crate::gui::layout::HelpQuestHit::None => {}
                crate::gui::layout::HelpQuestHit::Close => with_sel(|s| s.butsel = BUT_HELP_CLOSE),
                crate::gui::layout::HelpQuestHit::Prev => with_sel(|s| s.butsel = BUT_HELP_PREV),
                crate::gui::layout::HelpQuestHit::Next => with_sel(|s| s.butsel = BUT_HELP_NEXT),
                crate::gui::layout::HelpQuestHit::BackToIndex => with_sel(|s| {
                    s.butsel = BUT_HELP_MISC;
                    s.helpsel = 1;
                }),
                crate::gui::layout::HelpQuestHit::TabQuests => with_sel(|s| {
                    s.butsel = BUT_HELP_MISC;
                    s.questsel = -2;
                }),
                crate::gui::layout::HelpQuestHit::TabShrines => with_sel(|s| {
                    s.butsel = BUT_HELP_MISC;
                    s.questsel = -3;
                }),
                crate::gui::layout::HelpQuestHit::HelpTopic(pg) => with_sel(|s| {
                    s.butsel = BUT_HELP_MISC;
                    s.helpsel = pg;
                }),
                crate::gui::layout::HelpQuestHit::QuestReopen(slot) => with_sel(|s| {
                    s.butsel = BUT_HELP_MISC;
                    s.questsel = slot;
                }),
                crate::gui::layout::HelpQuestHit::Inside => {
                    with_sel(|s| s.butsel = BUT_HELP_MISC);
                }
            }
        } else {
            let (hx, hy, close_x, close_y, nav_y, prev_x, next_x) =
                (inp.mousex, inp.mousey, 208, 46, 421, 186, 209);
            if (0..=222).contains(&hx) && (40..=434).contains(&hy) {
                with_sel(|s| s.butsel = BUT_HELP_MISC);

                if gp.display_help == 1
                    && (7..=136).contains(&hx)
                    && (234..=234 + MAXHELP * 10).contains(&hy)
                {
                    let mut hs = (hy - 234) / 10 + 2;
                    if hx > 110 {
                        hs += 12;
                    }
                    if !(2..=MAXHELP).contains(&hs) {
                        hs = -1;
                    }
                    with_sel(|s| s.helpsel = hs);
                }

                if gp.display_quest != 0 && (165..=199).contains(&hx) {
                    let tmp = (hy - 55) / 40;
                    let y = tmp * 40 + 55;
                    if (0..=8).contains(&tmp) && hy >= y && hy <= y + 10 {
                        with_sel(|s| s.questsel = tmp);
                    }
                }
            }
            if (hx - prev_x).abs() <= 18 && (hy - nav_y).abs() <= 9 {
                with_sel(|s| s.butsel = BUT_HELP_PREV);
            }
            if (hx - next_x).abs() <= 18 && (hy - nav_y).abs() <= 9 {
                with_sel(|s| s.butsel = BUT_HELP_NEXT);
            }
            if (hx - close_x).abs() <= 12 && (hy - close_y).abs() <= 12 {
                with_sel(|s| s.butsel = BUT_HELP_CLOSE);
            }
        }
    }

    {
        let top_my = inp.mousey + view().y_offset;
        let mut in_modern_drawer = false;
        if render_cfg().modern_hud == 0 {
            if inp.mousex >= 704 && inp.mousex <= 739 && (22..=30).contains(&top_my) {
                with_sel(|s| s.butsel = BUT_HELP);
            }
            if inp.mousex >= 741 && inp.mousex <= 775 && (22..=30).contains(&top_my) {
                with_sel(|s| s.butsel = BUT_QUEST);
            }
            if inp.mousex >= 704 && inp.mousex <= 723 && (7..=18).contains(&top_my) {
                with_sel(|s| s.butsel = BUT_EXIT);
            }
        } else {
            let (mut bx0, mut by0, mut bx1, mut by1) = (0, 0, 0, 0);
            let (mut cx0, mut cy0, mut cx1, mut cy1) = (0, 0, 0, 0);
            let (mut sx0, mut sy0, mut sx1, mut sy1) = (0, 0, 0, 0);
            gui_get_modern_drawer_rects(
                &mut bx0, &mut by0, &mut bx1, &mut by1, &mut cx0, &mut cy0, &mut cx1, &mut cy1,
                &mut sx0, &mut sy0, &mut sx1, &mut sy1,
            );
            if (render_cfg().drawer_mode == 1 || CON.with_borrow(|c| c.cnt) > 0)
                && inp.mousex >= bx0
                && inp.mousex <= bx1
                && inp.mousey >= by0
                && inp.mousey <= by1
            {
                in_modern_drawer = true;
            }
            if CON.with_borrow(|c| c.cnt) > 0
                && inp.mousex >= cx0
                && inp.mousex <= cx1
                && inp.mousey >= cy0
                && inp.mousey <= cy1
            {
                in_modern_drawer = true;
            }
            if CON.with_borrow(|c| c.cnt) == 0
                && render_cfg().drawer_mode == 2
                && inp.mousex >= sx0
                && inp.mousex <= sx1
                && inp.mousey >= sy0
                && inp.mousey <= sy1
            {
                in_modern_drawer = true;
            }
        }
        let mx = inp.mousex;
        let my = inp.mousey;
        if gui_panel().show_look != 0
            && ((render_cfg().modern_hud != 0
                && (432..=456).contains(&mx)
                && (58..=82).contains(&my))
                || (render_cfg().modern_hud == 0
                    && (643..=650).contains(&mx)
                    && (53..=60).contains(&my)))
        {
            with_sel(|s| s.butsel = BUT_NOLOOK);
        }

        let hit_map = if render_cfg().modern_hud != 0 {
            !in_modern_drawer
                && inp.mousex >= -view().x_offset
                && inp.mousex < view().XRES - view().x_offset
                && inp.mousey >= -view().y_offset
                && inp.mousey < view().YRES - view().y_offset
        } else if render_cfg().widescreen == 0 {
            GUI_BUFS.with_borrow(|b| {
                !b.dot_vec.is_empty()
                    && inp.mousex >= b.dot_vec[DOT_MTL].x
                    && inp.mousey >= b.dot_vec[DOT_MTL].y
                    && inp.mousex < b.dot_vec[DOT_MBR].x
                    && inp.mousey < b.dot_vec[DOT_MBR].y
            })
        } else {
            let mx = inp.mousex;
            inp.mousex >= -view().x_offset
                && inp.mousex < view().XRES - view().x_offset
                && inp.mousey >= -view().y_offset
                && inp.mousey < 600
                && !((0..800).contains(&mx) && (top_my < 39 || inp.mousey >= 437))
        };

        if GUI_RT.with_borrow(|r| r.hitsel[0]) == 0 && sel().butsel == -1 && hit_map {
            let mut wmx = inp.mousex;
            let mut wmy = inp.mousey;
            hd_unproject_world(inp.mousex, inp.mousey, &mut wmx, &mut wmy);
            with_sel(|s| {
                if inp.vk_char != 0 {
                    s.chrsel = get_near_char(wmx, wmy);
                }
                if s.chrsel == -1 && inp.vk_item != 0 {
                    s.itmsel =
                        get_near_item(wmx, wmy, CMF_USE | CMF_TAKE, player_state().csprite as i32);
                }
                if s.chrsel == -1
                    && s.itmsel == -1
                    && inp.vk_char == 0
                    && (inp.vk_item == 0 || player_state().csprite != 0)
                {
                    s.mapsel = get_near_ground(wmx, wmy);
                }
                if s.mapsel != -1 || s.itmsel != -1 || s.chrsel != -1 {
                    s.butsel = BUT_MAP;
                }
            });
        }
    }

    if GUI_RT.with_borrow(|r| r.hitsel[0]) == 0
        && sel().butsel == -1
        && (render_cfg().modern_hud == 0
            || render_cfg().drawer_mode != 0
            || CON.with_borrow(|c| c.cnt) > 0)
    {
        let mut bs = get_near_button(inp.mousex, inp.mousey);
        if render_cfg().modern_hud != 0 && bs != -1 {
            let mut allow = false;
            if (render_cfg().drawer_mode == 1 || CON.with_borrow(|c| c.cnt) > 0)
                && (BUT_WEA_BEG..=BUT_WEA_END).contains(&bs)
            {
                allow = true;
            }
            if (render_cfg().drawer_mode == 1 || CON.with_borrow(|c| c.cnt) > 0)
                && ((BUT_INV_BEG..=BUT_INV_END).contains(&bs)
                    || bs == BUT_GLD
                    || bs == BUT_JNK
                    || bs == BUT_SCR_UP
                    || bs == BUT_SCR_TR
                    || bs == BUT_SCR_DW)
            {
                allow = true;
            }
            if CON.with_borrow(|c| c.cnt) > 0
                && ((BUT_CON_BEG..=BUT_CON_END).contains(&bs)
                    || bs == BUT_SCL_UP
                    || bs == BUT_SCL_TR
                    || bs == BUT_SCL_DW)
            {
                allow = true;
            }
            if CON.with_borrow(|c| c.cnt) == 0
                && render_cfg().drawer_mode == 2
                && ((BUT_SKL_BEG..=BUT_SKL_END).contains(&bs)
                    || bs == BUT_SCL_UP
                    || bs == BUT_SCL_TR
                    || bs == BUT_SCL_DW)
            {
                allow = true;
            }
            if !allow {
                bs = -1;
            }
        }
        let gp = gui_panel();
        with_sel(|s| {
            s.butsel = bs;
            if (BUT_INV_BEG..=BUT_INV_END).contains(&bs) {
                s.invsel = 30 + gp.invoff * INVDX + bs - BUT_INV_BEG;
            } else if (BUT_WEA_BEG..=BUT_WEA_END).contains(&bs) {
                s.weasel = bs - BUT_WEA_BEG;
            } else if (BUT_CON_BEG..=BUT_CON_END).contains(&bs) {
                s.consel = gp.conoff * CONDX + bs - BUT_CON_BEG;
            } else if (BUT_SKL_BEG..=BUT_SKL_END).contains(&bs) {
                s.sklsel = gp.skloff + bs - BUT_SKL_BEG;
            }
        });
    }

    let hitsel0 = GUI_RT.with_borrow(|r| r.hitsel[0]);
    let skl_look_sel = get_skl_look(inp.mousex, inp.mousey);
    with_sel(|s| {
        // set s.lcmd
        s.lcmd = CMD_NONE;
        if s.mapsel != -1 && inp.vk_item == 0 && inp.vk_char == 0 {
            s.lcmd = CMD_MAP_MOVE;
        }
        if s.mapsel != -1 && inp.vk_item != 0 && inp.vk_char == 0 && player_state().csprite != 0 {
            s.lcmd = CMD_MAP_DROP;
        }

        if s.itmsel != -1
            && inp.vk_item != 0
            && inp.vk_char == 0
            && player_state().csprite == 0
            && WORLD.with_borrow(|w| w.map[s.itmsel as usize].flags & CMF_USE) != 0
        {
            s.lcmd = CMD_ITM_USE;
        }
        if s.itmsel != -1
            && inp.vk_item != 0
            && inp.vk_char == 0
            && player_state().csprite == 0
            && WORLD.with_borrow(|w| w.map[s.itmsel as usize].flags & CMF_TAKE) != 0
        {
            s.lcmd = CMD_ITM_TAKE;
        }
        if s.itmsel != -1
            && inp.vk_item != 0
            && inp.vk_char == 0
            && player_state().csprite != 0
            && WORLD.with_borrow(|w| w.map[s.itmsel as usize].flags & CMF_USE) != 0
        {
            s.lcmd = CMD_ITM_USE_WITH;
        }

        if s.chrsel != -1 && inp.vk_item == 0 && inp.vk_char != 0 && player_state().csprite == 0 {
            s.lcmd = CMD_CHR_ATTACK;
        }
        if s.chrsel != -1 && inp.vk_item == 0 && inp.vk_char != 0 && player_state().csprite != 0 {
            s.lcmd = CMD_CHR_GIVE;
        }

        if s.invsel != -1 {
            let has_item = s.invsel >= 0
                && (s.invsel as usize) < INVENTORYSIZE
                && WORLD.with_borrow(|w| w.item[s.invsel as usize]) != 0;
            if inp.vk_item == 0
                && inp.vk_char == 0
                && player_state().csprite == 0
                && (CON.with_borrow(|c| c.kind) == 0 || CON.with_borrow(|c| c.cnt) == 0)
            {
                s.lcmd = CMD_INV_USE;
            }
            if inp.vk_item == 0
                && inp.vk_char == 0
                && player_state().csprite != 0
                && has_item
                && (CON.with_borrow(|c| c.kind) == 0 || CON.with_borrow(|c| c.cnt) == 0)
            {
                s.lcmd = CMD_INV_USE_WITH;
            }
            if inp.vk_item == 0
                && inp.vk_char == 0
                && CON.with_borrow(|c| c.kind) == 2
                && CON.with_borrow(|c| c.cnt) != 0
            {
                s.lcmd = CMD_CON_FASTSELL;
            }
            if inp.vk_item == 0
                && inp.vk_char == 0
                && CON.with_borrow(|c| c.kind) == 1
                && CON.with_borrow(|c| c.cnt) != 0
            {
                s.lcmd = CMD_CON_FASTDROP;
            }
            if inp.vk_item == 0 && inp.vk_char == 0 && player_state().csprite != 0 && !has_item {
                s.lcmd = CMD_INV_USE_WITH;
            }
            if inp.vk_item != 0 && inp.vk_char == 0 && player_state().csprite == 0 {
                s.lcmd = CMD_INV_TAKE;
            }
            if inp.vk_item != 0 && inp.vk_char == 0 && player_state().csprite != 0 && has_item {
                s.lcmd = CMD_INV_SWAP;
            }
            if inp.vk_item != 0 && inp.vk_char == 0 && player_state().csprite != 0 && !has_item {
                s.lcmd = CMD_INV_DROP;
            }
        }

        if s.weasel != -1 {
            let has_item = WORLD.with_borrow(|w| w.item[weatab[s.weasel as usize] as usize]) != 0;
            if inp.vk_item == 0 && inp.vk_char == 0 && player_state().csprite == 0 {
                s.lcmd = CMD_WEA_USE;
            }
            if inp.vk_item == 0 && inp.vk_char == 0 && player_state().csprite != 0 {
                s.lcmd = CMD_WEA_USE_WITH;
            }
            if inp.vk_item != 0 && inp.vk_char == 0 && player_state().csprite == 0 {
                s.lcmd = CMD_WEA_TAKE;
            }
            if inp.vk_item != 0 && inp.vk_char == 0 && player_state().csprite != 0 && has_item {
                s.lcmd = CMD_WEA_SWAP;
            }
            if inp.vk_item != 0 && inp.vk_char == 0 && player_state().csprite != 0 && !has_item {
                s.lcmd = CMD_WEA_DROP;
            }
        }

        if s.consel != -1 {
            let has_con = s.consel >= 0
                && (s.consel as usize) < INVENTORYSIZE
                && CON.with_borrow(|c| c.items[s.consel as usize] != 0);
            if inp.vk_item != 0
                && inp.vk_char == 0
                && player_state().csprite == 0
                && CON.with_borrow(|c| c.kind) == 1
                && CON.with_borrow(|c| c.cnt) != 0
            {
                s.lcmd = CMD_CON_TAKE;
            }
            if inp.vk_item == 0
                && inp.vk_char == 0
                && player_state().csprite == 0
                && CON.with_borrow(|c| c.kind) == 1
                && CON.with_borrow(|c| c.cnt) != 0
            {
                s.lcmd = CMD_CON_FASTTAKE;
            }
            if inp.vk_item != 0
                && inp.vk_char == 0
                && player_state().csprite == 0
                && CON.with_borrow(|c| c.kind) == 2
                && CON.with_borrow(|c| c.cnt) != 0
            {
                s.lcmd = CMD_CON_BUY;
            }
            if inp.vk_item == 0
                && inp.vk_char == 0
                && player_state().csprite == 0
                && CON.with_borrow(|c| c.kind) == 2
                && CON.with_borrow(|c| c.cnt) != 0
            {
                s.lcmd = CMD_CON_FASTBUY;
            }
            if inp.vk_item != 0
                && inp.vk_char == 0
                && player_state().csprite != 0
                && CON.with_borrow(|c| c.kind) == 1
                && CON.with_borrow(|c| c.cnt) != 0
                && has_con
            {
                s.lcmd = CMD_CON_SWAP;
            }
            if inp.vk_item != 0
                && inp.vk_char == 0
                && player_state().csprite != 0
                && CON.with_borrow(|c| c.kind) == 1
                && CON.with_borrow(|c| c.cnt) != 0
                && !has_con
            {
                s.lcmd = CMD_CON_DROP;
            }
            if inp.vk_item != 0
                && inp.vk_char == 0
                && player_state().csprite != 0
                && CON.with_borrow(|c| c.kind) == 2
                && CON.with_borrow(|c| c.cnt) != 0
            {
                s.lcmd = CMD_CON_SELL;
            }
        }

        if s.splsel != -1 && inp.vk_item == 0 && inp.vk_char == 0 {
            s.lcmd = CMD_SPL_SET_L;
        }
        if s.telsel != -1 && s.telsel != 1098 {
            s.lcmd = CMD_TELEPORT;
        }
        if s.colsel != -1 {
            s.lcmd = CMD_COLOR;
        }

        if s.lcmd == CMD_NONE {
            if s.butsel == BUT_SCR_UP {
                s.lcmd = CMD_INV_OFF_UP;
            }
            if s.butsel == BUT_SCR_DW {
                s.lcmd = CMD_INV_OFF_DW;
            }
            if s.butsel == BUT_SCR_TR && inp.vk_lbut == 0 {
                s.lcmd = CMD_INV_OFF_TR;
            }

            if s.butsel == BUT_SCL_UP && CON.with_borrow(|c| c.cnt) == 0 {
                s.lcmd = CMD_SKL_OFF_UP;
            }
            if s.butsel == BUT_SCL_DW && CON.with_borrow(|c| c.cnt) == 0 {
                s.lcmd = CMD_SKL_OFF_DW;
            }
            if s.butsel == BUT_SCL_TR && CON.with_borrow(|c| c.cnt) == 0 && inp.vk_lbut == 0 {
                s.lcmd = CMD_SKL_OFF_TR;
            }

            if s.butsel == BUT_SCL_UP && CON.with_borrow(|c| c.cnt) != 0 {
                s.lcmd = CMD_CON_OFF_UP;
            }
            if s.butsel == BUT_SCL_DW && CON.with_borrow(|c| c.cnt) != 0 {
                s.lcmd = CMD_CON_OFF_DW;
            }
            if s.butsel == BUT_SCL_TR && CON.with_borrow(|c| c.cnt) != 0 && inp.vk_lbut == 0 {
                s.lcmd = CMD_CON_OFF_TR;
            }

            if s.sklsel != -1 {
                s.lcmd = CMD_SKL_RAISE;
            }
            if hitsel0 != 0 {
                s.lcmd = CMD_SAY_HITSEL;
            }

            let cs = player_state().csprite;
            let bs = s.butsel;
            if inp.vk_item != 0 && bs == BUT_GLD && (SPR_GOLD_BEG..=SPR_GOLD_END).contains(&cs) {
                s.lcmd = CMD_DROP_GOLD;
            }
            if inp.vk_item == 0 && bs == BUT_GLD && (SPR_GOLD_BEG..=SPR_GOLD_END).contains(&cs) {
                s.takegold = CON.with_borrow(|c| c.cprice);
                s.lcmd = CMD_TAKE_GOLD;
            }
            if inp.vk_item == 0 && bs == BUT_GLD && cs == 0 {
                s.takegold = 0;
                s.lcmd = CMD_TAKE_GOLD;
            }
            if inp.vk_item != 0 && bs == BUT_JNK {
                s.lcmd = CMD_JUNK_ITEM;
            }

            if (BUT_MOD_WALK0..=BUT_MOD_WALK2).contains(&bs) {
                s.lcmd = CMD_SPEED0 + bs - BUT_MOD_WALK0;
            }
            if (BUT_MOD_COMB0..=BUT_MOD_COMB2).contains(&bs) {
                s.lcmd = CMD_COMBAT0 + bs - BUT_MOD_COMB0;
            }

            if s.butsel == BUT_HELP_MISC {
                s.lcmd = CMD_HELP_MISC;
            }
            if s.butsel == BUT_HELP_PREV {
                s.lcmd = CMD_HELP_PREV;
            }
            if s.butsel == BUT_HELP_NEXT {
                s.lcmd = CMD_HELP_NEXT;
            }
            if s.butsel == BUT_HELP_CLOSE {
                s.lcmd = CMD_HELP_CLOSE;
            }
            if s.butsel == BUT_EXIT {
                s.lcmd = CMD_EXIT;
            }
            if s.butsel == BUT_HELP {
                s.lcmd = CMD_HELP;
            }
            if s.butsel == BUT_QUEST {
                s.lcmd = CMD_QUEST;
            }
            if s.butsel == BUT_NOLOOK {
                s.lcmd = CMD_NOLOOK;
            }
        }

        // set s.rcmd
        s.rcmd = CMD_NONE;
        s.skl_look_sel = skl_look_sel;
        if CON.with_borrow(|c| c.cnt) == 0 && s.skl_look_sel != -1 {
            s.rcmd = CMD_SKL_LOOK;
        } else if inp.vk_spell == 0 {
            if s.mapsel != -1 {
                s.rcmd = CMD_MAP_LOOK;
            }
            if s.itmsel != -1 {
                s.rcmd = CMD_ITM_LOOK;
            }
            if s.chrsel != -1 {
                s.rcmd = CMD_CHR_LOOK;
            }
            if s.invsel != -1 {
                s.rcmd = CMD_INV_LOOK;
            }
            if s.weasel != -1 {
                s.rcmd = CMD_WEA_LOOK;
            }
            if s.consel != -1 {
                s.rcmd = CMD_CON_LOOK;
            }
            if s.splsel != -1 {
                s.rcmd = CMD_SPL_SET_R;
            }
        } else {
            if s.mapsel != -1 {
                s.rcmd = CMD_MAP_CAST_R;
            }
            if s.itmsel != -1 {
                s.rcmd = CMD_ITM_CAST_R;
            }
            if s.chrsel != -1 {
                s.rcmd = CMD_CHR_CAST_R;
            }
            if s.splsel != -1 {
                s.rcmd = CMD_SPL_SET_R;
            }
        }
    });

    let s = sel();
    if inp.vk_rbut != 0 {
        set_cmd_cursor(s.rcmd);
    } else {
        set_cmd_cursor(s.lcmd);
    }
}
