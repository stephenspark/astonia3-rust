//! Per-client viewport diffing, LOS lighting, and visible character sync.

use super::*;

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct ViewportCell {
    gsprite: u16,
    gsprite2: u16,
    fsprite: u16,
    fsprite2: u16,
    isprite: u32,
    pub(super) flags: u32,
    pub(super) cn: u16,
    csprite: u32,
    action: u8,
    duration: u8,
    step: u8,
    dir: u8,
    health: u8,
    mana: u8,
    shield: u8,
    ef0: u32,
}

/// Snapshot of a character to render inside a client's viewport.
#[derive(Clone, Debug)]
pub struct VisibleChar {
    pub cn: u16,
    pub x: i32,
    pub y: i32,
    pub sprite: u32,
    pub action: u8,
    pub duration: u8,
    pub step: u8,
    pub dir: u8,
    pub hp_pct: u8,
    pub mana_pct: u8,
    pub shield_pct: u8,
    pub level: u8,
    pub name: String,
    pub c1: u16,
    pub c2: u16,
    pub c3: u16,
    pub clan: u8,
    pub pk_status: u8,
    pub rhand_equip: u8,
    pub lhand_equip: u8,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
struct StaticViewportKey {
    ox: i32,
    oy: i32,
    radius: i32,
    player_light: i32,
    outdoor_dim: i32,
    no_fog_of_war: bool,
    items_gen: u64,
    items_len: usize,
}

type KnownCharName = (u8, String, u16, u16, u16, u8, u8);

/// Tracks what each connected client currently sees so we only send deltas.
pub struct ClientViewport {
    pub origin_x: i32,
    pub origin_y: i32,
    pub initialized: bool,
    pub(super) cells: Vec<ViewportCell>,
    last_static_key: Option<StaticViewportKey>,
    last_populated_radius: i32,
    active_char_cells: Vec<usize>,
    active_ef_cells: Vec<usize>,
    next_char_cells_scratch: Vec<usize>,
    next_ef_cells_scratch: Vec<usize>,
    char_grid_scratch: HashMap<usize, usize>,
    tile_ef_grid_scratch: HashMap<usize, u32>,
    local_lights_scratch: Vec<(i32, i32, i32)>,
    pub(super) light_boost_grid: Vec<i8>,
    known_names: HashMap<u16, KnownCharName>,
    known_equip: HashMap<u16, (u8, u8)>,
    sent_val: [[i16; V_MAX]; 2],
    sent_items: [(u32, u32); INVENTORYSIZE],
    sent_citem: (u32, u32),
    sent_hp: i32,
    sent_mana: i32,
    sent_end: i32,
    sent_ls: i32,
    sent_gold: u32,
    sent_exp: u32,
    sent_exp_used: u32,
    sent_mil_exp: u32,
    sent_ceffect: [([i32; 8], usize); MAXEF],
    sent_ueffect: u64,
    sent_companion: Option<[u8; COMPANION_PKT_LEN]>,
    sent_prof: Option<[u8; P_MAX]>,
}

pub struct ViewportParams<'a> {
    pub ox: i32,
    pub oy: i32,
    pub radius: i32,
    pub player_light: i32,
    pub outdoor_dim: i32,
    pub no_fog_of_war: bool,
    pub chars: &'a [VisibleChar],
}

impl ClientViewport {
    pub fn new() -> Self {
        Self {
            origin_x: 0,
            origin_y: 0,
            initialized: false,
            cells: vec![ViewportCell::default(); MAP_CELLS],
            last_static_key: None,
            last_populated_radius: 0,
            active_char_cells: Vec::with_capacity(64),
            active_ef_cells: Vec::with_capacity(32),
            next_char_cells_scratch: Vec::with_capacity(64),
            next_ef_cells_scratch: Vec::with_capacity(32),
            char_grid_scratch: HashMap::with_capacity(64),
            tile_ef_grid_scratch: HashMap::with_capacity(32),
            local_lights_scratch: Vec::with_capacity(64),
            light_boost_grid: vec![0i8; MAP_CELLS],
            known_names: HashMap::new(),
            known_equip: HashMap::new(),
            sent_val: [[i16::MIN; V_MAX]; 2],
            sent_items: [(u32::MAX, u32::MAX); INVENTORYSIZE],
            sent_citem: (u32::MAX, u32::MAX),
            sent_hp: i32::MIN,
            sent_mana: i32::MIN,
            sent_end: i32::MIN,
            sent_ls: i32::MIN,
            sent_gold: u32::MAX,
            sent_exp: u32::MAX,
            sent_exp_used: u32::MAX,
            sent_mil_exp: u32::MAX,
            sent_ceffect: [([0i32; 8], 0usize); MAXEF],
            sent_ueffect: 0,
            sent_companion: None,
            sent_prof: None,
        }
    }

    pub fn clear_cells(&mut self, enc: &mut FrameEncoder) {
        let empty = ViewportCell::default();
        for (idx, prev) in self.cells.iter().enumerate() {
            if *prev == empty {
                continue;
            }
            let dg = (prev.gsprite != 0 || prev.gsprite2 != 0).then_some((0, 0));
            let df = (prev.fsprite != 0 || prev.fsprite2 != 0).then_some((0, 0));
            let di = (prev.isprite != 0).then_some(0);
            let dfl = (prev.flags != 0).then_some(0);
            if dg.is_some() || df.is_some() || di.is_some() || dfl.is_some() {
                enc.push_tile_diff(idx, dg, df, di, dfl);
            }
            if prev.ef0 != 0 {
                enc.push_tile_ef0(idx, 0);
            }
            if prev.cn != 0 || prev.csprite != 0 {
                enc.push_tile_char_clear(idx);
            }
        }
        self.cells.fill(empty);
        self.initialized = false;
        self.last_static_key = None;
        self.last_populated_radius = 0;
        self.active_char_cells.clear();
        self.active_ef_cells.clear();
        self.known_names.clear();
        self.known_equip.clear();
        if self.sent_ueffect != 0 {
            self.sent_ueffect = 0;
            enc.push_ueffect(0);
        }
        self.sent_ceffect = [([0i32; 8], 0usize); MAXEF];
    }

    pub fn sync_effects(&mut self, enc: &mut FrameEncoder, effects: &[ActiveEffect]) {
        let mut mask = 0u64;
        for (slot, ef) in effects.iter().take(MAXEF).enumerate() {
            mask |= 1u64 << slot;
            if self.sent_ceffect[slot] != (ef.words, ef.word_count) {
                enc.push_ceffect(slot as u8, &ef.words[..ef.word_count]);
                self.sent_ceffect[slot] = (ef.words, ef.word_count);
            }
        }
        if mask != self.sent_ueffect {
            enc.push_ueffect(mask);
            self.sent_ueffect = mask;
        }
    }

    pub fn sync_companion(&mut self, enc: &mut FrameEncoder, pkt: [u8; COMPANION_PKT_LEN]) {
        if self.sent_companion != Some(pkt) {
            enc.push_companion(&pkt);
            self.sent_companion = Some(pkt);
        }
    }

    fn shift_cells(&mut self, dx: i32, dy: i32) {
        // Matches `player_check_scroll` in `Astonia_3_Server/player.c`
        let shift = dx + dy * (MAPDX as i32);
        if shift == 0 {
            return;
        }
        self.last_static_key = None;
        self.last_populated_radius = (self.last_populated_radius + 1).min(DIST as i32);
        self.active_char_cells.clear();
        self.active_ef_cells.clear();
        let n = MAP_CELLS;
        if shift > 0 {
            let s = shift as usize;
            if s < n {
                self.cells.copy_within(s..n, 0);
            }
        } else {
            let s = (-shift) as usize;
            if s < n {
                self.cells.copy_within(0..(n - s), s);
            }
        }
    }

    pub fn sync_origin_and_scroll(&mut self, enc: &mut FrameEncoder, new_x: i32, new_y: i32) {
        if !self.initialized {
            self.origin_x = new_x;
            self.origin_y = new_y;
            self.initialized = true;
            enc.push_origin(new_x, new_y);
            return;
        }
        let dx = new_x - self.origin_x;
        let dy = new_y - self.origin_y;
        if dx == 0 && dy == 0 {
            return;
        }
        if dx.abs() <= 1 && dy.abs() <= 1 {
            enc.push_scroll(dx, dy);
            self.shift_cells(dx, dy);
        } else {
            self.clear_cells(enc);
            self.initialized = true;
        }
        self.origin_x = new_x;
        self.origin_y = new_y;
        enc.push_origin(new_x, new_y);
    }

    pub fn sync_viewport(
        &mut self,
        enc: &mut FrameEncoder,
        world: &World,
        view: ViewportParams<'_>,
    ) {
        let ViewportParams { ox, oy, radius, player_light, outdoor_dim, no_fog_of_war, chars } =
            view;
        let r = radius.min(DIST as i32);
        self.char_grid_scratch.clear();
        for (vc_idx, vc) in chars.iter().enumerate() {
            let dx = vc.x - ox;
            let dy = vc.y - oy;
            if dx.abs() <= r && dy.abs() <= r && dx.abs() + dy.abs() <= DIST as i32 {
                let cx = (DIST as i32 + dx) as usize;
                let cy = (DIST as i32 + dy) as usize;
                self.char_grid_scratch.insert(cx + cy * MAPDX, vc_idx);
            }
        }
        self.tile_ef_grid_scratch.clear();
        for ef in &world.effects {
            if let Some((ex, ey)) = ef.tile {
                let dx = ex - ox;
                let dy = ey - oy;
                if dx.abs() <= r && dy.abs() <= r && dx.abs() + dy.abs() <= DIST as i32 {
                    let cx = (DIST as i32 + dx) as usize;
                    let cy = (DIST as i32 + dy) as usize;
                    self.tile_ef_grid_scratch.entry(cx + cy * MAPDX).or_insert(ef.nr as u32);
                }
            }
        }

        let static_key = StaticViewportKey {
            ox,
            oy,
            radius: r,
            player_light,
            outdoor_dim,
            no_fog_of_war,
            items_gen: world.items_gen,
            items_len: world.items.len(),
        };

        // Fast path: when viewport origin, lighting, fog mode, and world items are unchanged,
        // skip scanning all ~6,297 static tiles and diff ONLY active character & tile-effect cells.
        if self.last_static_key == Some(static_key) {
            self.next_ef_cells_scratch.clear();
            for &cell_idx in &self.active_ef_cells {
                let ef0 = self.tile_ef_grid_scratch.get(&cell_idx).copied().unwrap_or(0);
                if ef0 != self.cells[cell_idx].ef0 {
                    enc.push_tile_ef0(cell_idx, ef0);
                    self.cells[cell_idx].ef0 = ef0;
                }
            }
            for (&cell_idx, &ef0) in &self.tile_ef_grid_scratch {
                if (self.cells[cell_idx].flags & CMF_VISIBLE) != 0 {
                    if ef0 != self.cells[cell_idx].ef0 {
                        enc.push_tile_ef0(cell_idx, ef0);
                        self.cells[cell_idx].ef0 = ef0;
                    }
                    self.next_ef_cells_scratch.push(cell_idx);
                }
            }
            std::mem::swap(&mut self.active_ef_cells, &mut self.next_ef_cells_scratch);

            self.next_char_cells_scratch.clear();
            for &cell_idx in &self.active_char_cells {
                if !self.char_grid_scratch.contains_key(&cell_idx) && self.cells[cell_idx].cn != 0 {
                    enc.push_tile_char_clear(cell_idx);
                    let c = &mut self.cells[cell_idx];
                    c.cn = 0;
                    c.csprite = 0;
                    c.action = 0;
                    c.duration = 0;
                    c.step = 0;
                    c.dir = 0;
                    c.health = 0;
                }
            }
            for (&cell_idx, &vc_idx) in &self.char_grid_scratch {
                let vc = &chars[vc_idx];
                if (self.cells[cell_idx].flags & CMF_VISIBLE) == 0 {
                    continue;
                }
                let prev = self.cells[cell_idx];
                let name_matches =
                    self.known_names.get(&vc.cn).is_some_and(|(lvl, nm, c1, c2, c3, clan, pk)| {
                        *lvl == vc.level
                            && nm == &vc.name
                            && *c1 == vc.c1
                            && *c2 == vc.c2
                            && *c3 == vc.c3
                            && *clan == vc.clan
                            && *pk == vc.pk_status
                    });
                if !name_matches {
                    enc.push_name(
                        vc.cn,
                        vc.level,
                        &vc.name,
                        vc.c1,
                        vc.c2,
                        vc.c3,
                        vc.clan,
                        vc.pk_status,
                    );
                    self.known_names.insert(
                        vc.cn,
                        (vc.level, vc.name.clone(), vc.c1, vc.c2, vc.c3, vc.clan, vc.pk_status),
                    );
                }
                let eq_key = (vc.rhand_equip, vc.lhand_equip);
                if self.known_equip.get(&vc.cn) != Some(&eq_key) {
                    if eq_key != (0, 0) || self.known_equip.contains_key(&vc.cn) {
                        enc.push_equip(vc.cn, eq_key.0, eq_key.1);
                    }
                    self.known_equip.insert(vc.cn, eq_key);
                }
                let c_changed = prev.cn != vc.cn
                    || prev.csprite != vc.sprite
                    || prev.action != vc.action
                    || prev.duration != vc.duration
                    || prev.dir != vc.dir
                    || prev.health != vc.hp_pct
                    || prev.mana != vc.mana_pct
                    || prev.shield != vc.shield_pct
                    || (vc.step == 0 && prev.step != 0);
                if c_changed {
                    enc.push_tile_char(
                        cell_idx,
                        vc.sprite,
                        vc.cn,
                        vc.action,
                        vc.duration,
                        vc.step,
                        vc.dir,
                        vc.hp_pct,
                        vc.mana_pct,
                        vc.shield_pct,
                    );
                    let c = &mut self.cells[cell_idx];
                    c.cn = vc.cn;
                    c.csprite = vc.sprite;
                    c.action = vc.action;
                    c.duration = vc.duration;
                    c.step = vc.step;
                    c.dir = vc.dir;
                    c.health = vc.hp_pct;
                    c.mana = vc.mana_pct;
                    c.shield = vc.shield_pct;
                } else if vc.duration > 1 {
                    self.cells[cell_idx].step = vc.step;
                }
                self.next_char_cells_scratch.push(cell_idx);
            }
            std::mem::swap(&mut self.active_char_cells, &mut self.next_char_cells_scratch);
            return;
        }

        // Stamp nearby light-emitting world items into a compact O(1) lookup grid (`light_boost_grid`)
        // instead of testing every light source against every viewport tile (`O(tiles * lights)` -> `O(lights)`).
        self.local_lights_scratch.clear();
        for &(ix, iy, power) in &world.light_sources {
            let lrad = (2 + power / 60).clamp(2, 5);
            if (ix - ox).abs() <= r + lrad && (iy - oy).abs() <= r + lrad {
                self.local_lights_scratch.push((ix, iy, lrad));
                let min_dx = (ix - ox - lrad).max(-r);
                let max_dx = (ix - ox + lrad).min(r);
                let min_dy = (iy - oy - lrad).max(-r);
                let max_dy = (iy - oy + lrad).min(r);
                for ldy in min_dy..=max_dy {
                    let cy = (DIST as i32 + ldy) as usize;
                    let row = cy * MAPDX;
                    let dy_abs = (oy + ldy - iy).abs();
                    for ldx in min_dx..=max_dx {
                        let ld = (ox + ldx - ix).abs().max(dy_abs);
                        let boost = (lrad - ld + 2).min(6) as i8;
                        let cell_idx = (DIST as i32 + ldx) as usize + row;
                        if boost > self.light_boost_grid[cell_idx] {
                            self.light_boost_grid[cell_idx] = boost;
                        }
                    }
                }
            }
        }
        self.active_ef_cells.clear();
        self.active_char_cells.clear();

        // Clear only the thin border band of cells that could have scrolled beyond `[-r, r]`
        // (up to `last_populated_radius`) rather than rescanning all 14,641 cells every step.
        let empty = ViewportCell::default();
        let clear_r = self.last_populated_radius.max(r).min(DIST as i32);
        if clear_r > r {
            for dy in -clear_r..=clear_r {
                let cy = (DIST as i32 + dy) as usize;
                for dx in -clear_r..=clear_r {
                    if dx.abs() <= r && dy.abs() <= r && dx.abs() + dy.abs() <= DIST as i32 {
                        continue;
                    }
                    let cx = (DIST as i32 + dx) as usize;
                    let cell_idx = cx + cy * MAPDX;
                    let prev = self.cells[cell_idx];
                    if prev == empty {
                        continue;
                    }
                    let dg = (prev.gsprite != 0 || prev.gsprite2 != 0).then_some((0, 0));
                    let df = (prev.fsprite != 0 || prev.fsprite2 != 0).then_some((0, 0));
                    let di = (prev.isprite != 0).then_some(0);
                    let dfl = (prev.flags != 0).then_some(0);
                    if dg.is_some() || df.is_some() || di.is_some() || dfl.is_some() {
                        enc.push_tile_diff(cell_idx, dg, df, di, dfl);
                    }
                    if prev.ef0 != 0 {
                        enc.push_tile_ef0(cell_idx, 0);
                    }
                    if prev.cn != 0 || prev.csprite != 0 {
                        enc.push_tile_char_clear(cell_idx);
                    }
                    self.cells[cell_idx] = empty;
                }
            }
        }
        self.last_populated_radius = r;

        let fov = if no_fog_of_war {
            None
        } else {
            Some(world.map.compute_fov(ox, oy, r, |tx, ty| world.tile_blocks_sight(tx, ty)))
        };

        for dy in -r..=r {
            for dx in -r..=r {
                if dx.abs() + dy.abs() > DIST as i32 {
                    continue;
                }
                let mx = ox + dx;
                let my = oy + dy;
                let cx = (DIST as i32 + dx) as usize;
                let cy = (DIST as i32 + dy) as usize;
                let cell_idx = cx + cy * MAPDX;
                let prev = self.cells[cell_idx];

                let t = world.map.get(mx, my);
                let visible = match &fov {
                    None => true,
                    Some(grid) => grid.is_visible(dx, dy),
                };

                let (isprite, flags, ef0) = if !visible {
                    (0u32, 0u32, 0u32)
                } else {
                    let item_opt = world.items.get(&(mx, my));
                    let ispr = item_opt.map(|wi| wi.item.sprite).unwrap_or(0);

                    // Client light scale: 1 = brightest .. 14 = darkest, 15 = black, 0 = unseen.
                    let dist = dx.abs().max(dy.abs());
                    let is_indoor = (t.flags & astonia_proto::MF_INDOORS) != 0;
                    // Indoors have subtle dungeon dimness (`dim = 3`) so lighting a torch visibly
                    // illuminates caves, cellars, and corridors even with `no_fog_of_war` enabled.
                    let dim = if is_indoor { 3 } else { outdoor_dim.clamp(0, 4) };
                    let light_radius = if no_fog_of_war {
                        36 + (player_light / 40).clamp(0, 8)
                    } else {
                        12 + (player_light / 35).clamp(0, 10)
                    };
                    let player_glow = if dim > 0 {
                        if player_light >= 40 {
                            let torch_r = (4 + player_light / 35).clamp(5, 11);
                            if dist <= torch_r {
                                let edge = (dist - (torch_r - 2)).max(0);
                                (dim - edge).max(0)
                            } else {
                                0
                            }
                        } else if dist <= 2 {
                            1
                        } else {
                            0
                        }
                    } else {
                        0
                    };
                    let mut light = if dist <= light_radius {
                        1 + (dim - player_glow).max(0)
                    } else {
                        1 + dim + (dist - light_radius) / 2
                    };
                    // Carve warm pools around nearby torches/lamps/glowing items in O(1).
                    if light > 1 {
                        light -= self.light_boost_grid[cell_idx] as i32;
                    }
                    let max_light = if no_fog_of_war { 6 + dim } else { 12 };
                    let mut fl = CMF_VISIBLE | (light.clamp(1, max_light) as u32);
                    if (t.flags & MF_UNDERWATER) != 0 {
                        fl |= CMF_UNDERWATER;
                    }
                    if let Some(wi) = item_opt {
                        if (wi.item.flags & IF_TAKE) != 0 {
                            fl |= CMF_TAKE;
                        }
                        if (wi.item.flags & IF_USE) != 0 {
                            fl |= CMF_USE;
                        }
                    }
                    if (t.flags & (MF_SIGHTBLOCK | MF_TSIGHTBLOCK)) != 0 {
                        fl |= CMF_LIGHT;
                    }
                    let ef = self.tile_ef_grid_scratch.get(&cell_idx).copied().unwrap_or(0);
                    (ispr, fl, ef)
                };

                let dg = (t.gsprite != prev.gsprite || t.gsprite2 != prev.gsprite2)
                    .then_some((t.gsprite, t.gsprite2));
                let df = (t.fsprite != prev.fsprite || t.fsprite2 != prev.fsprite2)
                    .then_some((t.fsprite, t.fsprite2));
                let di = (isprite != prev.isprite).then_some(isprite);
                let dfl = (flags != prev.flags).then_some(flags);

                if dg.is_some() || df.is_some() || di.is_some() || dfl.is_some() {
                    enc.push_tile_diff(cell_idx, dg, df, di, dfl);
                    self.cells[cell_idx].gsprite = t.gsprite;
                    self.cells[cell_idx].gsprite2 = t.gsprite2;
                    self.cells[cell_idx].fsprite = t.fsprite;
                    self.cells[cell_idx].fsprite2 = t.fsprite2;
                    self.cells[cell_idx].isprite = isprite;
                    self.cells[cell_idx].flags = flags;
                }

                if ef0 != prev.ef0 {
                    enc.push_tile_ef0(cell_idx, ef0);
                    self.cells[cell_idx].ef0 = ef0;
                }
                if ef0 != 0 {
                    self.active_ef_cells.push(cell_idx);
                }

                let vc_opt = if visible {
                    self.char_grid_scratch.get(&cell_idx).map(|&vc_idx| &chars[vc_idx])
                } else {
                    None
                };
                if let Some(vc) = vc_opt {
                    self.active_char_cells.push(cell_idx);
                    let name_matches = self.known_names.get(&vc.cn).is_some_and(
                        |(lvl, nm, c1, c2, c3, clan, pk)| {
                            *lvl == vc.level
                                && nm == &vc.name
                                && *c1 == vc.c1
                                && *c2 == vc.c2
                                && *c3 == vc.c3
                                && *clan == vc.clan
                                && *pk == vc.pk_status
                        },
                    );
                    if !name_matches {
                        enc.push_name(
                            vc.cn,
                            vc.level,
                            &vc.name,
                            vc.c1,
                            vc.c2,
                            vc.c3,
                            vc.clan,
                            vc.pk_status,
                        );
                        self.known_names.insert(
                            vc.cn,
                            (vc.level, vc.name.clone(), vc.c1, vc.c2, vc.c3, vc.clan, vc.pk_status),
                        );
                    }
                    let eq_key = (vc.rhand_equip, vc.lhand_equip);
                    if self.known_equip.get(&vc.cn) != Some(&eq_key) {
                        if eq_key != (0, 0) || self.known_equip.contains_key(&vc.cn) {
                            enc.push_equip(vc.cn, eq_key.0, eq_key.1);
                        }
                        self.known_equip.insert(vc.cn, eq_key);
                    }
                    let c_changed = prev.cn != vc.cn
                        || prev.csprite != vc.sprite
                        || prev.action != vc.action
                        || prev.duration != vc.duration
                        || prev.dir != vc.dir
                        || prev.health != vc.hp_pct
                        || prev.mana != vc.mana_pct
                        || prev.shield != vc.shield_pct
                        || (vc.step == 0 && prev.step != 0);
                    if c_changed {
                        enc.push_tile_char(
                            cell_idx,
                            vc.sprite,
                            vc.cn,
                            vc.action,
                            vc.duration,
                            vc.step,
                            vc.dir,
                            vc.hp_pct,
                            vc.mana_pct,
                            vc.shield_pct,
                        );
                        let c = &mut self.cells[cell_idx];
                        c.cn = vc.cn;
                        c.csprite = vc.sprite;
                        c.action = vc.action;
                        c.duration = vc.duration;
                        c.step = vc.step;
                        c.dir = vc.dir;
                        c.health = vc.hp_pct;
                        c.mana = vc.mana_pct;
                        c.shield = vc.shield_pct;
                    } else if vc.duration > 1 {
                        // Mirror client `auto_tick()` progression without redundant SV_MAP10 spam.
                        self.cells[cell_idx].step = vc.step;
                    }
                } else if prev.cn != 0 {
                    enc.push_tile_char_clear(cell_idx);
                    let c = &mut self.cells[cell_idx];
                    c.cn = 0;
                    c.csprite = 0;
                    c.action = 0;
                    c.duration = 0;
                    c.step = 0;
                    c.dir = 0;
                    c.health = 0;
                }
            }
        }
        // Sparsely clear only the stamped light-boost squares so next step starts clean in O(lights).
        for &(ix, iy, lrad) in &self.local_lights_scratch {
            let min_dx = (ix - ox - lrad).max(-r);
            let max_dx = (ix - ox + lrad).min(r);
            let min_dy = (iy - oy - lrad).max(-r);
            let max_dy = (iy - oy + lrad).min(r);
            for ldy in min_dy..=max_dy {
                let row = (DIST as i32 + ldy) as usize * MAPDX;
                let start = (DIST as i32 + min_dx) as usize + row;
                let end = (DIST as i32 + max_dx) as usize + row;
                self.light_boost_grid[start..=end].fill(0);
            }
        }
        self.last_static_key = Some(static_key);
    }

    pub fn sync_stats_and_items(&mut self, enc: &mut FrameEncoder, ch: &CharacterRecord) {
        for v in 0..V_MAX {
            let eff = ch.eff_values[v];
            if self.sent_val[0][v] != eff {
                enc.push_val(0, v as u8, eff);
                self.sent_val[0][v] = eff;
            }
            let base = ch.base_values[v];
            if self.sent_val[1][v] != base {
                enc.push_val(1, v as u8, base);
                self.sent_val[1][v] = base;
            }
        }

        if self.sent_hp != ch.hp {
            enc.push_hp(ch.hp);
            self.sent_hp = ch.hp;
        }
        if self.sent_mana != ch.mana {
            enc.push_mana(ch.mana);
            self.sent_mana = ch.mana;
        }
        if self.sent_end != ch.endurance {
            enc.push_endurance(ch.endurance);
            self.sent_end = ch.endurance;
        }
        if self.sent_ls != ch.lifeshield {
            enc.push_lifeshield(ch.lifeshield);
            self.sent_ls = ch.lifeshield;
        }
        if self.sent_exp != ch.exp {
            enc.push_exp(ch.exp);
            self.sent_exp = ch.exp;
        }
        if self.sent_exp_used != ch.exp_used {
            enc.push_exp_used(ch.exp_used);
            self.sent_exp_used = ch.exp_used;
        }
        if self.sent_mil_exp != ch.mil_exp {
            enc.push_mil_exp(ch.mil_exp);
            self.sent_mil_exp = ch.mil_exp;
        }
        if self.sent_gold != ch.gold {
            enc.push_gold(ch.gold);
            self.sent_gold = ch.gold;
        }

        for (slot, sent) in self.sent_items.iter_mut().enumerate().take(INVENTORYSIZE) {
            let (spr, fl) = match ch.inventory.get(slot).and_then(|o| o.as_ref()) {
                Some(it) => (it.sprite, (it.flags & ITEM_WIRE_FLAGS_MASK) as u32),
                None => (0, 0),
            };
            if *sent != (spr, fl) {
                enc.push_setitem(slot as u8, spr, fl);
                *sent = (spr, fl);
            }
        }

        let (cspr, cfl) = match ch.citem.as_ref() {
            Some(it) => (it.sprite, (it.flags & ITEM_WIRE_FLAGS_MASK) as u32),
            None => (0, 0),
        };
        if self.sent_citem != (cspr, cfl) {
            enc.push_setcitem(cspr, cfl);
            self.sent_citem = (cspr, cfl);
        }

        if self.sent_prof != Some(ch.prof) {
            enc.push_prof(&ch.prof);
            self.sent_prof = Some(ch.prof);
        }
    }

    pub fn get_light(ch: &CharacterRecord) -> i32 {
        ch.eff_values[V_LIGHT] as i32
    }
}
