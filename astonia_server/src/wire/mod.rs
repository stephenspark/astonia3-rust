//! Exact Astonia 3 wire-protocol frame encoder (`FrameEncoder`) and per-session
//! delta viewport tracker (`ClientViewport`) with smooth `SV_SCROLL_*`, character
//! clearing (`SV_MAP10 | 8`), and selective `SV_SETITEM`/`SV_SETVAL*` diffing.

mod viewport;
pub use viewport::*;

use std::collections::HashMap;
use std::io::{self, Write};
use std::net::TcpStream;

use astonia_proto::{
    CMF_LIGHT, CMF_TAKE, CMF_UNDERWATER, CMF_USE, CMF_VISIBLE, COMPANION_PKT_LEN, DIST, IF_TAKE,
    IF_USE, INVENTORYSIZE, ITEM_WIRE_FLAGS_MASK, MAP_CELLS, MAPDX, MAXEF, MAXQUEST, MF_SIGHTBLOCK,
    MF_TSIGHTBLOCK, MF_UNDERWATER, P_MAX, SV_ACT, SV_CEFFECT, SV_CONCNT, SV_CONNAME, SV_CONTAINER,
    SV_CONTYPE, SV_CPRICE, SV_ENDURANCE, SV_EQUIP, SV_EXIT, SV_EXP, SV_EXP_USED, SV_FIGHTMODE,
    SV_GOLD, SV_ITEMPRICE, SV_LIFESHIELD, SV_LOGINDONE, SV_LOOKINV, SV_MAP01, SV_MAP10, SV_MAP11,
    SV_MAPPOS, SV_MIL_EXP, SV_MIRROR, SV_NAME, SV_PING, SV_PRICE, SV_PROF, SV_QUESTLOG,
    SV_REALTIME, SV_SCROLL_DOWN, SV_SCROLL_LEFT, SV_SCROLL_LEFTDOWN, SV_SCROLL_LEFTUP,
    SV_SCROLL_RIGHT, SV_SCROLL_RIGHTDOWN, SV_SCROLL_RIGHTUP, SV_SCROLL_UP, SV_SETCITEM, SV_SETHP,
    SV_SETITEM, SV_SETMANA, SV_SETORIGIN, SV_SETRAGE, SV_SETTICK, SV_SETVAL0, SV_SETVAL1,
    SV_SPECIAL, SV_SPEEDMODE, SV_TELEPORT, SV_TEXT, SV_TICKRATE, SV_UEFFECT, V_LIGHT, V_MAX,
};
use flate2::{Compress, Compression, FlushCompress, Status};

use crate::db::CharacterRecord;
use crate::world::{ActiveEffect, World};

// Verified `assets/sound.pak` clip IDs (inspected directly from the original archive).
pub const SFX_DOOR_CLOSE: u32 = 2;
pub const SFX_DOOR_OPEN: u32 = 3;
pub const SFX_DEATH_MALE: u32 = 4;
pub const SFX_FIREBALL: u32 = 5;
pub const SFX_EXPLODE: u32 = 6;
pub const SFX_HIT: u32 = 7;
pub const SFX_PARRY: u32 = 8;
pub const SFX_HURT_MALE: u32 = 9;
pub const SFX_TELEPORT: u32 = 10;
pub const SFX_PICKUP1: u32 = 14;
pub const SFX_BUFF: u32 = 29;
pub const SFX_LIGHTNING: u32 = 30;
pub const SFX_FREEZE: u32 = 31;
pub const SFX_HURT_FEMALE: u32 = 32;
pub const SFX_DEATH_FEMALE: u32 = 33;
pub const SFX_CLASH1: u32 = 34;
pub const SFX_CLASH2: u32 = 35;
pub const SFX_WARCRY: u32 = 39;
pub const SFX_AGGRO: u32 = 40;
pub const SFX_CHIME: u32 = 41;
pub const SFX_SWITCH: u32 = 42;
pub const SFX_POTION1: u32 = 44;

/// Compute DirectSound `(vol, pan)` from listener `(lx, ly)` to source `(sx, sy)`.
/// Returns `None` if the sound is beyond earshot (22 tiles).
pub fn sound_vol_pan(lx: i32, ly: i32, sx: i32, sy: i32) -> Option<(i32, i32)> {
    let dx = sx - lx;
    let dy = sy - ly;
    let dist = ((dx * dx + dy * dy) as f32).sqrt();
    if dist > 22.0 {
        return None;
    }
    let vol = (-(dist * 130.0) as i32).clamp(-3200, 0);
    // Isometric screen +X maps to (+1, -1) in tile space.
    let pan = ((dx - dy) * 190).clamp(-3000, 3000);
    Some((vol, pan))
}

pub struct FrameEncoder {
    zlib: Compress,
    pending: Vec<u8>,
    frame_splits: Vec<usize>,
    zlib_scratch: Vec<u8>,
}

impl FrameEncoder {
    pub fn new() -> Self {
        Self {
            zlib: Compress::new(Compression::fast(), true),
            pending: Vec::with_capacity(16_384),
            frame_splits: Vec::with_capacity(8),
            zlib_scratch: Vec::with_capacity(16_384),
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

    /// Advertise a visible character's equipped right/left hand 3D visual kinds
    /// (`[SV_EQUIP, cn_lo, cn_hi, rhand, lhand]`, 5 bytes).
    pub fn push_equip(&mut self, cn: u16, rhand: u8, lhand: u8) {
        self.mark_cmd_boundary();
        self.pending.push(SV_EQUIP);
        self.pending.extend_from_slice(&cn.to_le_bytes());
        self.pending.push(rhand);
        self.pending.push(lhand);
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

    /// Trigger a `sound.pak` SFX via `[SV_SPECIAL, id, vol, pan]` (13 bytes).
    pub fn push_sound(&mut self, sound_id: u32, vol: i32, pan: i32) {
        self.mark_cmd_boundary();
        self.pending.push(SV_SPECIAL);
        self.pending.extend_from_slice(&sound_id.to_le_bytes());
        self.pending.extend_from_slice(&vol.clamp(-9999, 0).to_le_bytes());
        self.pending.extend_from_slice(&pan.clamp(-9999, 9999).to_le_bytes());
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

    pub fn push_cprice(&mut self, price: u32) {
        self.mark_cmd_boundary();
        self.pending.push(SV_CPRICE);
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
    pub fn push_lookinv(&mut self, sprite: u32, c1: u16, c2: u16, c3: u16, worn: &[u32; 12]) {
        self.mark_cmd_boundary();
        self.pending.push(SV_LOOKINV);
        self.pending.extend_from_slice(&sprite.to_le_bytes());
        self.pending.extend_from_slice(&(c1 as u32).to_le_bytes());
        self.pending.extend_from_slice(&(c2 as u32).to_le_bytes());
        self.pending.extend_from_slice(&(c3 as u32).to_le_bytes());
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

    /// Encode one exact server tick frame into `wire_out`, reusing all internal scratch buffers.
    /// When quiet, emits the 1-byte empty-tick heartbeat `[0x40]` matching `Astonia_3_Server/io.c:417`
    /// so the client's `SYNC.queue` never starves.
    pub fn encode_tick_into(&mut self, wire_out: &mut Vec<u8>) -> io::Result<()> {
        wire_out.clear();
        if self.pending.is_empty() {
            wire_out.push(0x40);
            return Ok(());
        }
        self.encode_pending_into(wire_out)
    }

    /// Encode buffered commands into `wire_out` strictly on command boundaries so client `prefetch`
    /// never splits a packet, preserving buffer capacity across ticks.
    pub fn encode_pending_into(&mut self, wire_out: &mut Vec<u8>) -> io::Result<()> {
        wire_out.clear();
        if self.pending.is_empty() {
            return Ok(());
        }
        let total_len = self.pending.len();
        self.frame_splits.push(total_len);
        wire_out.reserve(total_len + 32);
        let mut start = 0usize;
        for i in 0..self.frame_splits.len() {
            let end = self.frame_splits[i];
            if end <= start {
                continue;
            }
            let chunk = &self.pending[start..end];
            start = end;
            if chunk.len() <= 63 {
                wire_out.push(0x40 | (chunk.len() as u8));
                wire_out.extend_from_slice(chunk);
            } else {
                let needed = chunk.len() + 256;
                if self.zlib_scratch.len() < needed {
                    self.zlib_scratch.resize(needed, 0);
                }
                let before_out = self.zlib.total_out();
                let status = self
                    .zlib
                    .compress(chunk, &mut self.zlib_scratch[..needed], FlushCompress::Sync)
                    .map_err(io::Error::other)?;
                let produced = (self.zlib.total_out() - before_out) as usize;
                if matches!(status, Status::Ok | Status::BufError | Status::StreamEnd)
                    && produced > 0
                    && produced <= 0x3FFF
                {
                    let hdr = (0x8000u16 | produced as u16).to_be_bytes();
                    wire_out.extend_from_slice(&hdr);
                    wire_out.extend_from_slice(&self.zlib_scratch[..produced]);
                } else {
                    let hdr = (chunk.len() as u16 & 0x3FFF).to_be_bytes();
                    wire_out.extend_from_slice(&hdr);
                    wire_out.extend_from_slice(chunk);
                }
            }
        }
        self.pending.clear();
        self.frame_splits.clear();
        Ok(())
    }

    /// Encode one exact server tick frame (allocating helper kept for tests).
    #[allow(dead_code)]
    pub fn encode_tick_bytes(&mut self) -> io::Result<Vec<u8>> {
        let mut wire_out = Vec::new();
        self.encode_tick_into(&mut wire_out)?;
        Ok(wire_out)
    }

    /// Encode buffered commands (allocating helper kept for tests).
    #[allow(dead_code)]
    pub fn encode_pending_bytes(&mut self) -> io::Result<Vec<u8>> {
        let mut wire_out = Vec::new();
        self.encode_pending_into(&mut wire_out)?;
        Ok(wire_out)
    }

    #[cfg(test)]
    pub fn flush_tick(&mut self, stream: &mut TcpStream) -> io::Result<()> {
        let bytes = self.encode_tick_bytes()?;
        stream.write_all(&bytes)
    }

    #[allow(dead_code)]
    pub fn flush(&mut self, stream: &mut TcpStream) -> io::Result<()> {
        let bytes = self.encode_pending_bytes()?;
        if !bytes.is_empty() {
            stream.write_all(&bytes)?;
        }
        Ok(())
    }

    #[cfg(test)]
    pub fn pending_bytes(&self) -> &[u8] {
        &self.pending
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
