//! Exact Astonia 3 wire-protocol frame encoder (short/long/zlib with Z_SYNC_FLUSH).

use std::io::{self, Write};
use std::net::TcpStream;

use astonia_proto::{
    DIST, MAPDX, SV_ENDURANCE, SV_EXIT, SV_EXP, SV_EXP_USED, SV_FIGHTMODE, SV_GOLD, SV_LIFESHIELD,
    SV_LOGINDONE, SV_MAP10, SV_MAP11, SV_MAPPOS, SV_MIL_EXP, SV_MIRROR, SV_NAME, SV_PING,
    SV_REALTIME, SV_SETHP, SV_SETMANA, SV_SETORIGIN, SV_SETTICK, SV_SETVAL0, SV_SETVAL1,
    SV_SPEEDMODE, SV_TEXT,
};
use flate2::{Compress, Compression, FlushCompress, Status};

use crate::map::WorldMap;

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
        if self.pending.len().saturating_sub(last) >= 8_000 {
            self.frame_splits.push(self.pending.len());
        }
    }

    pub fn push_realtime(&mut self, rt: u32) {
        self.pending.push(SV_REALTIME);
        self.pending.extend_from_slice(&rt.to_le_bytes());
    }

    pub fn push_origin(&mut self, x: i32, y: i32) {
        self.pending.push(SV_SETORIGIN);
        self.pending.extend_from_slice(&(x as u16).to_le_bytes());
        self.pending.extend_from_slice(&(y as u16).to_le_bytes());
    }

    pub fn push_tick(&mut self, tick: u32) {
        self.pending.push(SV_SETTICK);
        self.pending.extend_from_slice(&tick.to_le_bytes());
    }

    pub fn push_mirror(&mut self, mirror: u32) {
        self.pending.push(SV_MIRROR);
        self.pending.extend_from_slice(&mirror.to_le_bytes());
    }

    pub fn push_logindone(&mut self) {
        self.pending.push(SV_LOGINDONE);
    }

    pub fn push_exit(&mut self, msg: &str) {
        let bytes = msg.as_bytes();
        let len = bytes.len().min(200);
        self.pending.push(SV_EXIT);
        self.pending.push(len as u8);
        self.pending.extend_from_slice(&bytes[..len]);
    }

    pub fn push_ping(&mut self) {
        self.pending.push(SV_PING);
    }

    pub fn push_val(&mut self, which: u8, idx: u8, val: i16) {
        self.pending.push(if which == 0 { SV_SETVAL0 } else { SV_SETVAL1 });
        self.pending.push(idx);
        self.pending.extend_from_slice(&val.to_le_bytes());
    }

    pub fn push_hp(&mut self, hp: i32) {
        self.pending.push(SV_SETHP);
        self.pending.extend_from_slice(&(hp as i16).to_le_bytes());
    }

    pub fn push_mana(&mut self, mana: i32) {
        self.pending.push(SV_SETMANA);
        self.pending.extend_from_slice(&(mana as i16).to_le_bytes());
    }

    pub fn push_endurance(&mut self, end: i32) {
        self.pending.push(SV_ENDURANCE);
        self.pending.extend_from_slice(&(end as i16).to_le_bytes());
    }

    pub fn push_lifeshield(&mut self, ls: i32) {
        self.pending.push(SV_LIFESHIELD);
        self.pending.extend_from_slice(&(ls as i16).to_le_bytes());
    }

    pub fn push_gold(&mut self, gold: u32) {
        self.pending.push(SV_GOLD);
        self.pending.extend_from_slice(&gold.to_le_bytes());
    }

    pub fn push_exp(&mut self, exp: u32) {
        self.pending.push(SV_EXP);
        self.pending.extend_from_slice(&exp.to_le_bytes());
    }

    pub fn push_exp_used(&mut self, exp_used: u32) {
        self.pending.push(SV_EXP_USED);
        self.pending.extend_from_slice(&exp_used.to_le_bytes());
    }

    pub fn push_mil_exp(&mut self, mil_exp: u32) {
        self.pending.push(SV_MIL_EXP);
        self.pending.extend_from_slice(&mil_exp.to_le_bytes());
    }

    pub fn push_modes(&mut self, speed: u8, fight: u8) {
        self.pending.push(SV_SPEEDMODE);
        self.pending.push(speed);
        self.pending.push(SV_FIGHTMODE);
        self.pending.push(fight);
    }

    /// Latin-1 chat line (`SV_TEXT`). Supports Astonia's `\xB0cN` color prefixes.
    pub fn push_text(&mut self, line: &str) {
        let bytes: Vec<u8> = line.chars().map(|c| c as u8).take(900).collect();
        self.pending.push(SV_TEXT);
        self.pending.extend_from_slice(&(bytes.len() as u16).to_le_bytes());
        self.pending.extend_from_slice(&bytes);
    }

    pub fn push_name(&mut self, cn: u16, level: u8, name: &str, c1: u16, c2: u16, c3: u16) {
        let nb: Vec<u8> = name.bytes().take(40).collect();
        self.pending.push(SV_NAME);
        self.pending.extend_from_slice(&cn.to_le_bytes());
        self.pending.push(level);
        self.pending.extend_from_slice(&c1.to_le_bytes());
        self.pending.extend_from_slice(&c2.to_le_bytes());
        self.pending.extend_from_slice(&c3.to_le_bytes());
        self.pending.push(0); // clan
        self.pending.push(0); // pk_status
        self.pending.push(nb.len() as u8);
        self.pending.extend_from_slice(&nb);
    }

    /// Push a ground/wall/flags tile update (`SV_MAP11`).
    pub fn push_tile_static(&mut self, cell: usize, g: u16, g2: u16, f: u16, f2: u16, flags: u32) {
        self.mark_cmd_boundary();
        let hdr = SV_MAP11 | SV_MAPPOS | 1 | 2 | 8;
        self.pending.push(hdr);
        self.pending.extend_from_slice(&(cell as u16).to_le_bytes());
        self.pending.extend_from_slice(&((g as u32) | ((g2 as u32) << 16)).to_le_bytes());
        self.pending.extend_from_slice(&((f as u32) | ((f2 as u32) << 16)).to_le_bytes());
        let fl = (flags & 0xFFFF) as u16;
        if (fl & 0xFF) != 0 {
            self.pending.extend_from_slice(&fl.to_le_bytes());
        } else {
            self.pending.push(0);
        }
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

    /// Send a full radius snapshot of the loaded `.map` centered at `(ox, oy)`.
    pub fn push_viewport(&mut self, map: &WorldMap, ox: i32, oy: i32, radius: i32) {
        let r = radius.min(DIST as i32);
        for dy in -r..=r {
            for dx in -r..=r {
                if dx.abs() + dy.abs() > DIST as i32 {
                    continue;
                }
                let mx = ox + dx;
                let my = oy + dy;
                let t = map.get(mx, my);
                if t.gsprite == 0 && t.gsprite2 == 0 && t.fsprite == 0 && t.fsprite2 == 0 && t.flags == 0 {
                    continue;
                }
                let cx = (DIST as i32 + dx) as usize;
                let cy = (DIST as i32 + dy) as usize;
                let cell = cx + cy * MAPDX;
                // Client visibility & light flags: CMF_VISIBLE (16) | light (1=brightest .. 14=darkest, 15=black, 0=unseen).
                let dist = dx.abs().max(dy.abs());
                let light = if dist <= 16 { 1u32 } else { (1 + (dist - 16) / 3).clamp(1, 6) as u32 };
                let client_flags = 16u32 | light;
                self.push_tile_static(cell, t.gsprite, t.gsprite2, t.fsprite, t.fsprite2, client_flags);
            }
        }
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
                    .map_err(|e| io::Error::new(io::ErrorKind::Other, e))?;
                let produced = (self.zlib.total_out() - before_out) as usize;
                if matches!(status, Status::Ok | Status::BufError | Status::StreamEnd) && produced > 0 && produced <= 0x3FFF {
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
}
