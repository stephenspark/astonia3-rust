//! Exact Astonia 3 wire-protocol frame encoder (`FrameEncoder`) and per-session
//! delta viewport tracker (`ClientViewport`) with smooth `SV_SCROLL_*`, character
//! clearing (`SV_MAP10 | 8`), and selective `SV_SETITEM`/`SV_SETVAL*` diffing.

use std::collections::HashSet;
use std::io::{self, Write};
use std::net::TcpStream;

use astonia_proto::{
    CMF_LIGHT, CMF_TAKE, CMF_UNDERWATER, CMF_USE, CMF_VISIBLE, COMPANION_PKT_LEN, DIST, IF_TAKE,
    IF_USE, INVENTORYSIZE, ITEM_WIRE_FLAGS_MASK, MAPDX, MAP_CELLS, MAXEF, MAXQUEST, MF_SIGHTBLOCK,
    MF_TSIGHTBLOCK, MF_UNDERWATER, P_MAX, SV_ACT, SV_CEFFECT, SV_CONCNT, SV_CONNAME, SV_CONTAINER,
    SV_CONTYPE, SV_CPRICE, SV_ENDURANCE, SV_EXIT, SV_EXP, SV_EXP_USED, SV_FIGHTMODE, SV_GOLD,
    SV_ITEMPRICE, SV_LIFESHIELD, SV_LOGINDONE, SV_LOOKINV, SV_MAP01, SV_MAP10, SV_MAP11, SV_MAPPOS,
    SV_MIL_EXP, SV_MIRROR, SV_NAME, SV_PING, SV_PRICE, SV_PROF, SV_QUESTLOG, SV_REALTIME,
    SV_SCROLL_DOWN, SV_SCROLL_LEFT, SV_SCROLL_LEFTDOWN, SV_SCROLL_LEFTUP, SV_SCROLL_RIGHT,
    SV_SCROLL_RIGHTDOWN, SV_SCROLL_RIGHTUP, SV_SCROLL_UP, SV_SETCITEM, SV_SETHP, SV_SETITEM,
    SV_SETMANA, SV_SETORIGIN, SV_SETRAGE, SV_SETTICK, SV_SETVAL0, SV_SETVAL1, SV_SPEEDMODE,
    SV_TELEPORT, SV_TEXT, SV_TICKRATE, SV_UEFFECT, V_LIGHT, V_MAX,
};
use flate2::{Compress, Compression, FlushCompress, Status};

use crate::db::CharacterRecord;
use crate::world::{ActiveEffect, World};

pub struct FrameEncoder {
    zlib: Compress,
    pending: Vec<u8>,
    frame_splits: Vec<usize>,
}

impl FrameEncoder {
    pub fn new() -> Self {
        Self {
            zlib: Compress::new(Compression::fast(), true),
            pending: Vec::with_capacity(16_384),
            frame_splits: Vec::new(),
        }
    }

    fn mark_cmd_boundary(&mut self) {
        let last = self.frame_splits.last().copied().unwrap_or(0);
        // Keep every uncompressed chunk well under the 14-bit frame header max (0x3FFF = 16,383)
        // so high VIEW_RADIUS login bursts never overflow uncompressed or compressed frame headers.
        if self.pending.len().saturating_sub(last) >= 12_000 {
            self.frame_splits.push(self.pending.len());
        }
    }

    pub fn push_realtime(&mut self, rt: u32) {
        self.mark_cmd_boundary();
        self.pending.push(SV_REALTIME);
        self.pending.extend_from_slice(&rt.to_le_bytes());
    }

    pub fn push_origin(&mut self, x: i32, y: i32) {
        self.mark_cmd_boundary();
        self.pending.push(SV_SETORIGIN);
        self.pending.extend_from_slice(&(x as u16).to_le_bytes());
        self.pending.extend_from_slice(&(y as u16).to_le_bytes());
    }

    pub fn push_scroll(&mut self, dx: i32, dy: i32) {
        let op = match (dx, dy) {
            (1, 0) => SV_SCROLL_RIGHT,
            (-1, 0) => SV_SCROLL_LEFT,
            (0, 1) => SV_SCROLL_DOWN,
            (0, -1) => SV_SCROLL_UP,
            (-1, -1) => SV_SCROLL_LEFTUP,
            (-1, 1) => SV_SCROLL_LEFTDOWN,
            (1, -1) => SV_SCROLL_RIGHTUP,
            (1, 1) => SV_SCROLL_RIGHTDOWN,
            _ => return,
        };
        self.mark_cmd_boundary();
        self.pending.push(op);
    }

    pub fn push_tick(&mut self, tick: u32) {
        self.mark_cmd_boundary();
        self.pending.push(SV_SETTICK);
        self.pending.extend_from_slice(&tick.to_le_bytes());
    }

    /// Advertise the server's simulation tick rate (`[SV_TICKRATE, hz]`, 2 bytes).
    pub fn push_tickrate(&mut self, hz: u8) {
        self.mark_cmd_boundary();
        self.pending.push(SV_TICKRATE);
        self.pending.push(hz);
    }

    pub fn push_mirror(&mut self, mirror: u32) {
        self.mark_cmd_boundary();
        self.pending.push(SV_MIRROR);
        self.pending.extend_from_slice(&mirror.to_le_bytes());
    }

    pub fn push_logindone(&mut self) {
        self.mark_cmd_boundary();
        self.pending.push(SV_LOGINDONE);
    }

    pub fn push_exit(&mut self, msg: &str) {
        self.mark_cmd_boundary();
        let bytes = msg.as_bytes();
        let len = bytes.len().min(200);
        self.pending.push(SV_EXIT);
        self.pending.push(len as u8);
        self.pending.extend_from_slice(&bytes[..len]);
    }

    /// Client expects 5 bytes: `[SV_PING, timestamp_u32_le]`.
    pub fn push_ping(&mut self, ts: u32) {
        self.mark_cmd_boundary();
        self.pending.push(SV_PING);
        self.pending.extend_from_slice(&ts.to_le_bytes());
    }

    pub fn push_val(&mut self, which: u8, idx: u8, val: i16) {
        self.mark_cmd_boundary();
        self.pending.push(if which == 0 { SV_SETVAL0 } else { SV_SETVAL1 });
        self.pending.push(idx);
        self.pending.extend_from_slice(&val.to_le_bytes());
    }

    pub fn push_hp(&mut self, hp: i32) {
        self.mark_cmd_boundary();
        self.pending.push(SV_SETHP);
        self.pending.extend_from_slice(&(hp as i16).to_le_bytes());
    }

    pub fn push_mana(&mut self, mana: i32) {
        self.mark_cmd_boundary();
        self.pending.push(SV_SETMANA);
        self.pending.extend_from_slice(&(mana as i16).to_le_bytes());
    }

    pub fn push_endurance(&mut self, end: i32) {
        self.mark_cmd_boundary();
        self.pending.push(SV_ENDURANCE);
        self.pending.extend_from_slice(&(end as i16).to_le_bytes());
    }

    pub fn push_lifeshield(&mut self, ls: i32) {
        self.mark_cmd_boundary();
        self.pending.push(SV_LIFESHIELD);
        self.pending.extend_from_slice(&(ls as i16).to_le_bytes());
    }

    pub fn push_rage(&mut self, rage: i32) {
        self.mark_cmd_boundary();
        self.pending.push(SV_SETRAGE);
        self.pending.extend_from_slice(&(rage.clamp(0, 30_000) as i16).to_le_bytes());
    }

    pub fn push_gold(&mut self, gold: u32) {
        self.mark_cmd_boundary();
        self.pending.push(SV_GOLD);
        self.pending.extend_from_slice(&gold.to_le_bytes());
    }

    pub fn push_exp(&mut self, exp: u32) {
        self.mark_cmd_boundary();
        self.pending.push(SV_EXP);
        self.pending.extend_from_slice(&exp.to_le_bytes());
    }

    pub fn push_exp_used(&mut self, exp_used: u32) {
        self.mark_cmd_boundary();
        self.pending.push(SV_EXP_USED);
        self.pending.extend_from_slice(&exp_used.to_le_bytes());
    }

    pub fn push_mil_exp(&mut self, mil_exp: u32) {
        self.mark_cmd_boundary();
        self.pending.push(SV_MIL_EXP);
        self.pending.extend_from_slice(&mil_exp.to_le_bytes());
    }

    pub fn push_modes(&mut self, speed: u8, fight: u8) {
        self.mark_cmd_boundary();
        self.pending.push(SV_SPEEDMODE);
        self.pending.push(speed);
        self.pending.push(SV_FIGHTMODE);
        self.pending.push(fight);
    }

    pub fn push_act(&mut self, act: u16, x: u16, y: u16) {
        self.mark_cmd_boundary();
        self.pending.push(SV_ACT);
        self.pending.extend_from_slice(&act.to_le_bytes());
        self.pending.extend_from_slice(&x.to_le_bytes());
        self.pending.extend_from_slice(&y.to_le_bytes());
    }

    pub fn push_setitem(&mut self, slot: u8, sprite: u32, wire_flags: u32) {
        self.mark_cmd_boundary();
        self.pending.push(SV_SETITEM);
        self.pending.push(slot);
        self.pending.extend_from_slice(&sprite.to_le_bytes());
        self.pending.extend_from_slice(&wire_flags.to_le_bytes());
    }

    pub fn push_setcitem(&mut self, sprite: u32, wire_flags: u32) {
        self.mark_cmd_boundary();
        self.pending.push(SV_SETCITEM);
        self.pending.extend_from_slice(&sprite.to_le_bytes());
        self.pending.extend_from_slice(&wire_flags.to_le_bytes());
    }

    #[allow(dead_code)]
    pub fn push_cprice(&mut self, price: u32) {
        self.mark_cmd_boundary();
        self.pending.push(SV_CPRICE);
        self.pending.extend_from_slice(&price.to_le_bytes());
    }

    pub fn push_contype(&mut self, kind: u8) {
        self.mark_cmd_boundary();
        self.pending.push(SV_CONTYPE);
        self.pending.push(kind);
    }

    pub fn push_conname(&mut self, name: &str) {
        self.mark_cmd_boundary();
        let b = name.as_bytes();
        let len = b.len().min(79);
        self.pending.push(SV_CONNAME);
        self.pending.push(len as u8);
        self.pending.extend_from_slice(&b[..len]);
    }

    pub fn push_concnt(&mut self, cnt: u8) {
        self.mark_cmd_boundary();
        self.pending.push(SV_CONCNT);
        self.pending.push(cnt);
    }

    pub fn push_container(&mut self, slot: u8, sprite: u32) {
        self.mark_cmd_boundary();
        self.pending.push(SV_CONTAINER);
        self.pending.push(slot);
        self.pending.extend_from_slice(&sprite.to_le_bytes());
    }

    pub fn push_price(&mut self, slot: u8, price: u32) {
        self.mark_cmd_boundary();
        self.pending.push(SV_PRICE);
        self.pending.push(slot);
        self.pending.extend_from_slice(&price.to_le_bytes());
    }

    pub fn push_itemprice(&mut self, slot: u8, price: u32) {
        self.mark_cmd_boundary();
        self.pending.push(SV_ITEMPRICE);
        self.pending.push(slot);
        self.pending.extend_from_slice(&price.to_le_bytes());
    }

    /// Push a client visual effect slot (`SV_CEFFECT`).
    pub fn push_ceffect(&mut self, slot: u8, words: &[i32]) {
        self.mark_cmd_boundary();
        self.pending.push(SV_CEFFECT);
        self.pending.push(slot);
        for w in words {
            self.pending.extend_from_slice(&w.to_le_bytes());
        }
    }

    /// Push active effect slot bitmask (`SV_UEFFECT`, 9 bytes).
    pub fn push_ueffect(&mut self, mask: u64) {
        self.mark_cmd_boundary();
        self.pending.push(SV_UEFFECT);
        self.pending.extend_from_slice(&mask.to_le_bytes());
    }

    /// Push tile effect slot 0 (`SV_MAP01 | SV_MAPPOS | 1`, 7 bytes).
    pub fn push_tile_ef0(&mut self, cell: usize, ef0: u32) {
        self.mark_cmd_boundary();
        self.pending.push(SV_MAP01 | SV_MAPPOS | 1);
        self.pending.extend_from_slice(&(cell as u16).to_le_bytes());
        self.pending.extend_from_slice(&ef0.to_le_bytes());
    }

    /// Push Teleport Network unlock mask (`SV_TELEPORT`, 13 bytes).
    pub fn push_teleport(&mut self, mask: &[u8; 12]) {
        self.mark_cmd_boundary();
        self.pending.push(SV_TELEPORT);
        self.pending.extend_from_slice(mask);
    }

    /// Push Quest Log state (`SV_QUESTLOG`, strictly 137 bytes: 1 + 100 + 36).
    pub fn push_questlog(
        &mut self,
        quests: &[u8; MAXQUEST],
        shrine_used: &[u32; 8],
        continuity: u8,
    ) {
        self.mark_cmd_boundary();
        self.pending.push(SV_QUESTLOG);
        self.pending.extend_from_slice(quests);
        for u in shrine_used {
            self.pending.extend_from_slice(&u.to_le_bytes());
        }
        self.pending.push(continuity);
        // 3 bytes C struct tail alignment padding for `CShrinePpd`.
        self.pending.extend_from_slice(&[0, 0, 0]);
    }

    /// Push 20-byte `SV_COMPANION` party frame snapshot.
    pub fn push_companion(&mut self, pkt: &[u8; COMPANION_PKT_LEN]) {
        self.mark_cmd_boundary();
        self.pending.extend_from_slice(pkt);
    }

    /// Push 21-byte `SV_PROF` profession array.
    pub fn push_prof(&mut self, prof: &[u8; P_MAX]) {
        self.mark_cmd_boundary();
        self.pending.push(SV_PROF);
        self.pending.extend_from_slice(prof);
    }

    /// Push 65-byte `SV_LOOKINV` player inspect packet (`1 + 16 + 12*4`).
    pub fn push_lookinv(&mut self, sprite: u32, worn: &[u32; 12]) {
        self.mark_cmd_boundary();
        self.pending.push(SV_LOOKINV);
        self.pending.extend_from_slice(&sprite.to_le_bytes());
        self.pending.extend_from_slice(&0u32.to_le_bytes()); // c1
        self.pending.extend_from_slice(&0u32.to_le_bytes()); // c2
        self.pending.extend_from_slice(&0u32.to_le_bytes()); // c3
        for spr in worn {
            self.pending.extend_from_slice(&spr.to_le_bytes());
        }
    }

    /// Latin-1 chat line (`SV_TEXT`). Supports Astonia's `\xB0cN` color prefixes.
    pub fn push_text(&mut self, line: &str) {
        self.mark_cmd_boundary();
        let bytes: Vec<u8> = line.chars().map(|c| c as u8).take(900).collect();
        self.pending.push(SV_TEXT);
        self.pending.extend_from_slice(&(bytes.len() as u16).to_le_bytes());
        self.pending.extend_from_slice(&bytes);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn push_name(
        &mut self,
        cn: u16,
        level: u8,
        name: &str,
        c1: u16,
        c2: u16,
        c3: u16,
        clan: u8,
        pk_status: u8,
    ) {
        self.mark_cmd_boundary();
        let nb: Vec<u8> = name.bytes().take(40).collect();
        self.pending.push(SV_NAME);
        self.pending.extend_from_slice(&cn.to_le_bytes());
        self.pending.push(level);
        self.pending.extend_from_slice(&c1.to_le_bytes());
        self.pending.extend_from_slice(&c2.to_le_bytes());
        self.pending.extend_from_slice(&c3.to_le_bytes());
        self.pending.push(clan);
        self.pending.push(pk_status);
        self.pending.push(nb.len() as u8);
        self.pending.extend_from_slice(&nb);
    }

    /// Selective `SV_MAP11` update (ground, foreground, item, flags).
    #[allow(clippy::too_many_arguments)]
    pub fn push_tile_diff(
        &mut self,
        cell: usize,
        g: Option<(u16, u16)>,
        f: Option<(u16, u16)>,
        i: Option<u32>,
        flags: Option<u32>,
    ) {
        let mut hdr = SV_MAP11 | SV_MAPPOS;
        if g.is_some() {
            hdr |= 1;
        }
        if f.is_some() {
            hdr |= 2;
        }
        if i.is_some() {
            hdr |= 4;
        }
        if flags.is_some() {
            hdr |= 8;
        }
        if (hdr & 0x0F) == 0 {
            return;
        }
        self.mark_cmd_boundary();
        self.pending.push(hdr);
        self.pending.extend_from_slice(&(cell as u16).to_le_bytes());
        if let Some((g1, g2)) = g {
            self.pending.extend_from_slice(&((g1 as u32) | ((g2 as u32) << 16)).to_le_bytes());
        }
        if let Some((f1, f2)) = f {
            self.pending.extend_from_slice(&((f1 as u32) | ((f2 as u32) << 16)).to_le_bytes());
        }
        if let Some(ispr) = i {
            self.pending.extend_from_slice(&ispr.to_le_bytes());
        }
        if let Some(fl_full) = flags {
            let fl = (fl_full & 0xFFFF) as u16;
            if (fl & 0xFF) != 0 {
                self.pending.extend_from_slice(&fl.to_le_bytes());
            } else {
                self.pending.push(0);
            }
        }
    }

    /// Clear character on a map cell (`SV_MAP10 | 8`).
    pub fn push_tile_char_clear(&mut self, cell: usize) {
        self.mark_cmd_boundary();
        self.pending.push(SV_MAP10 | SV_MAPPOS | 8);
        self.pending.extend_from_slice(&(cell as u16).to_le_bytes());
    }

    /// Push a character on a map cell (`SV_MAP10`).
    #[allow(clippy::too_many_arguments)]
    pub fn push_tile_char(
        &mut self,
        cell: usize,
        csprite: u32,
        cn: u16,
        action: u8,
        duration: u8,
        step: u8,
        dir: u8,
        health: u8,
        mana: u8,
        shield: u8,
    ) {
        self.mark_cmd_boundary();
        let hdr = SV_MAP10 | SV_MAPPOS | 1 | 2 | 4;
        self.pending.push(hdr);
        self.pending.extend_from_slice(&(cell as u16).to_le_bytes());
        self.pending.extend_from_slice(&csprite.to_le_bytes());
        self.pending.extend_from_slice(&cn.to_le_bytes());
        self.pending.push(action);
        self.pending.push(duration);
        self.pending.push(step);
        self.pending.push(dir);
        self.pending.push(health);
        self.pending.push(mana);
        self.pending.push(shield);
    }

    /// Flush one exact server tick frame. When quiet, emits the 1-byte empty-tick
    /// heartbeat `[0x40]` matching `Astonia_3_Server/io.c:417` so the client's 24 Hz
    /// `SYNC.queue` never starves.
    pub fn flush_tick(&mut self, stream: &mut TcpStream) -> io::Result<()> {
        if self.pending.is_empty() {
            stream.write_all(&[0x40])?;
            return Ok(());
        }
        self.flush(stream)
    }

    /// Flush buffered commands strictly on command boundaries so client `prefetch` never splits a packet.
    pub fn flush(&mut self, stream: &mut TcpStream) -> io::Result<()> {
        if self.pending.is_empty() {
            return Ok(());
        }
        let data = std::mem::take(&mut self.pending);
        let mut splits = std::mem::take(&mut self.frame_splits);
        splits.push(data.len());
        let mut start = 0usize;
        for end in splits {
            if end <= start {
                continue;
            }
            let chunk = &data[start..end];
            start = end;
            if chunk.len() <= 63 {
                let mut frame = Vec::with_capacity(1 + chunk.len());
                frame.push(0x40 | (chunk.len() as u8));
                frame.extend_from_slice(chunk);
                stream.write_all(&frame)?;
            } else {
                let mut out = vec![0u8; chunk.len() + 256];
                let before_out = self.zlib.total_out();
                let status = self
                    .zlib
                    .compress(chunk, &mut out, FlushCompress::Sync)
                    .map_err(io::Error::other)?;
                let produced = (self.zlib.total_out() - before_out) as usize;
                if matches!(status, Status::Ok | Status::BufError | Status::StreamEnd)
                    && produced > 0
                    && produced <= 0x3FFF
                {
                    let hdr = (0x8000u16 | produced as u16).to_be_bytes();
                    stream.write_all(&hdr)?;
                    stream.write_all(&out[..produced])?;
                } else {
                    let hdr = (chunk.len() as u16 & 0x3FFF).to_be_bytes();
                    stream.write_all(&hdr)?;
                    stream.write_all(chunk)?;
                }
            }
        }
        Ok(())
    }

    #[cfg(test)]
    pub fn pending_bytes(&self) -> &[u8] {
        &self.pending
    }
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
struct ViewportCell {
    gsprite: u16,
    gsprite2: u16,
    fsprite: u16,
    fsprite2: u16,
    isprite: u32,
    flags: u32,
    cn: u16,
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
    pub clan: u8,
    pub pk_status: u8,
}

/// Tracks what each connected client currently sees so we only send deltas.
pub struct ClientViewport {
    pub origin_x: i32,
    pub origin_y: i32,
    pub initialized: bool,
    cells: Vec<ViewportCell>,
    known_names: HashSet<u16>,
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
            known_names: HashSet::new(),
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
        self.cells.fill(ViewportCell::default());
        self.initialized = false;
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
            self.cells.fill(ViewportCell::default());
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
        let ViewportParams { ox, oy, radius, player_light, no_fog_of_war, chars } = view;
        let r = radius.min(DIST as i32);
        let mut char_grid: std::collections::HashMap<usize, &VisibleChar> =
            std::collections::HashMap::with_capacity(chars.len());
        for vc in chars {
            let dx = vc.x - ox;
            let dy = vc.y - oy;
            if dx.abs() <= r && dy.abs() <= r && dx.abs() + dy.abs() <= DIST as i32 {
                let cx = (DIST as i32 + dx) as usize;
                let cy = (DIST as i32 + dy) as usize;
                char_grid.insert(cx + cy * MAPDX, vc);
            }
        }
        let mut tile_ef_grid: std::collections::HashMap<(i32, i32), u32> =
            std::collections::HashMap::new();
        for ef in &world.effects {
            if let Some(pos) = ef.tile {
                tile_ef_grid.entry(pos).or_insert(ef.nr as u32);
            }
        }
        // Gather nearby light-emitting world items (torches, lamps, arcane pads) for O(1)-ish dynamic glow.
        let mut local_lights: Vec<(i32, i32, i32)> = Vec::new();
        for (&(ix, iy), wi) in &world.items {
            if (ix - ox).abs() <= r + 4 && (iy - oy).abs() <= r + 4 {
                let power: i32 = wi
                    .item
                    .mods
                    .iter()
                    .filter(|(idx, val)| *idx as usize == V_LIGHT && *val > 0)
                    .map(|(_, val)| *val as i32)
                    .sum();
                if power > 0 {
                    local_lights.push((ix, iy, power));
                }
            }
        }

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
                let visible = no_fog_of_war
                    || (dx.abs() <= 1 && dy.abs() <= 1)
                    || world.map.has_los(ox, oy, mx, my, |tx, ty| world.tile_blocks_sight(tx, ty));

                let (isprite, flags, ef0) = if !visible {
                    (0u32, 0u32, 0u32)
                } else {
                    let item_opt = world.items.get(&(mx, my));
                    let ispr = item_opt.map(|wi| wi.item.sprite).unwrap_or(0);

                    // Client light scale: 1 = brightest .. 14 = darkest, 15 = black, 0 = unseen.
                    let dist = dx.abs().max(dy.abs());
                    let light_radius = if no_fog_of_war {
                        36 + (player_light / 40).clamp(0, 8)
                    } else {
                        12 + (player_light / 35).clamp(0, 10)
                    };
                    let mut light =
                        if dist <= light_radius { 1i32 } else { 1 + (dist - light_radius) / 2 };
                    // Carve warm pools around nearby torches/lamps/glowing items.
                    if light > 1 && !local_lights.is_empty() {
                        let mut best_boost = 0i32;
                        for &(lx, ly, power) in &local_lights {
                            let ld = (mx - lx).abs().max((my - ly).abs());
                            let lrad = (2 + power / 60).clamp(2, 5);
                            if ld <= lrad {
                                let boost = (lrad - ld + 2).min(6);
                                if boost > best_boost {
                                    best_boost = boost;
                                }
                            }
                        }
                        light -= best_boost;
                    }
                    let max_light = if no_fog_of_war { 6 } else { 12 };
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
                    let ef = tile_ef_grid.get(&(mx, my)).copied().unwrap_or(0);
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

                let vc_opt = if visible { char_grid.get(&cell_idx) } else { None };
                if let Some(vc) = vc_opt {
                    if !self.known_names.contains(&vc.cn) {
                        enc.push_name(vc.cn, vc.level, &vc.name, 0, 0, 0, vc.clan, vc.pk_status);
                        self.known_names.insert(vc.cn);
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

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::{Decompress, FlushDecompress};

    #[test]
    fn zlib_roundtrip_matches_client_window_bits() {
        let mut enc = FrameEncoder::new();
        let mut dec = Decompress::new(true);
        let payload = vec![SV_LOGINDONE; 200];
        let mut out = vec![0u8; 512];
        let before = enc.zlib.total_out();
        enc.zlib.compress(&payload, &mut out, FlushCompress::Sync).unwrap();
        let comp_len = (enc.zlib.total_out() - before) as usize;

        let mut decoded = vec![0u8; 512];
        let db = dec.total_out();
        dec.decompress(&out[..comp_len], &mut decoded, FlushDecompress::Sync).unwrap();
        let dlen = (dec.total_out() - db) as usize;
        assert_eq!(&decoded[..dlen], payload.as_slice());
    }

    #[test]
    fn sv_ping_is_5_bytes() {
        let mut enc = FrameEncoder::new();
        enc.push_ping(0x1234_5678);
        assert_eq!(enc.pending_bytes(), &[SV_PING, 0x78, 0x56, 0x34, 0x12]);
    }

    #[test]
    fn viewport_scroll_shifts_cells_and_emits_clear() {
        let mut vp = ClientViewport::new();
        let mut enc = FrameEncoder::new();
        vp.sync_origin_and_scroll(&mut enc, 100, 100);
        let center = DIST + DIST * MAPDX;
        vp.cells[center].cn = 42;
        vp.sync_origin_and_scroll(&mut enc, 101, 100);
        assert_eq!(vp.cells[center - 1].cn, 42);
        assert_eq!(enc.pending_bytes()[0], SV_SETORIGIN);
        assert!(enc.pending_bytes().contains(&SV_SCROLL_RIGHT));

        let mut enc2 = FrameEncoder::new();
        enc2.push_tile_char_clear(center - 1);
        assert_eq!(enc2.pending_bytes()[0], SV_MAP10 | SV_MAPPOS | 8);
        assert_eq!(enc2.pending_bytes().len(), 3);
    }

    #[test]
    fn phase3_packet_lengths_match_client() {
        let mut enc = FrameEncoder::new();
        enc.push_teleport(&[0x05; 12]);
        assert_eq!(enc.pending_bytes().len(), 13);

        let mut enc = FrameEncoder::new();
        enc.push_questlog(&[0u8; MAXQUEST], &[0u32; 8], 0);
        assert_eq!(enc.pending_bytes().len(), 137);

        let mut enc = FrameEncoder::new();
        enc.push_companion(&[0u8; COMPANION_PKT_LEN]);
        assert_eq!(enc.pending_bytes().len(), 20);

        let mut enc = FrameEncoder::new();
        enc.push_ueffect(0b101);
        assert_eq!(enc.pending_bytes().len(), 9);

        let mut enc = FrameEncoder::new();
        enc.push_ceffect(0, &[1, 10, 100, 50]);
        assert_eq!(enc.pending_bytes().len(), 2 + 16);

        let mut enc = FrameEncoder::new();
        enc.push_tile_ef0(1234, 7);
        assert_eq!(enc.pending_bytes().len(), 7);

        let mut enc = FrameEncoder::new();
        enc.push_prof(&[0u8; P_MAX]);
        assert_eq!(enc.pending_bytes().len(), 21);

        let mut enc = FrameEncoder::new();
        enc.push_lookinv(76, &[0u32; 12]);
        assert_eq!(enc.pending_bytes().len(), 65);

        let mut enc = FrameEncoder::new();
        enc.push_tickrate(astonia_proto::TICKS as u8);
        assert_eq!(enc.pending_bytes(), &[SV_TICKRATE, 60]);
    }

    #[test]
    fn flush_tick_emits_empty_heartbeat_and_single_frame() {
        use std::io::Read;
        use std::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let mut client = TcpStream::connect(addr).unwrap();
        client.set_read_timeout(Some(std::time::Duration::from_secs(2))).unwrap();
        let (mut server, _) = listener.accept().unwrap();

        let mut enc = FrameEncoder::new();
        enc.flush_tick(&mut server).unwrap();
        let mut b = [0u8; 1];
        client.read_exact(&mut b).unwrap();
        assert_eq!(b[0], 0x40);

        enc.push_origin(10, 20);
        enc.flush_tick(&mut server).unwrap();
        let mut hdr = [0u8; 1];
        client.read_exact(&mut hdr).unwrap();
        assert_eq!(hdr[0] & 0xC0, 0x40);
        let len = (hdr[0] & 0x3F) as usize;
        let mut body = vec![0u8; len];
        client.read_exact(&mut body).unwrap();
        assert_eq!(body[0], SV_SETORIGIN);
    }
}
