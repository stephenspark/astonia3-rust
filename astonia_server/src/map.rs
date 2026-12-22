//! Astonia 3 `.map` zone loader.

use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::Path;

use astonia_proto::{MF_INDOORS, MF_MOVEBLOCK, MF_NEUTRAL, MF_PEACE, MF_RESTAREA, MF_SHOUTBLOCK, MF_SIGHTBLOCK, MF_SOUNDBLOCK};

#[derive(Copy, Clone, Debug, Default)]
pub struct MapTile {
    pub gsprite: u16,
    pub gsprite2: u16,
    pub fsprite: u16,
    pub fsprite2: u16,
    pub flags: u32,
}

pub struct WorldMap {
    pub width: usize,
    pub height: usize,
    pub tiles: Vec<MapTile>,
}

impl WorldMap {
    pub fn empty(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            tiles: vec![MapTile::default(); width * height],
        }
    }

    pub fn load_astonia_map<P: AsRef<Path>>(path: P, width: usize, height: usize) -> Result<Self, String> {
        let file = File::open(path.as_ref())
            .map_err(|e| format!("failed to open map {}: {e}", path.as_ref().display()))?;
        let reader = BufReader::new(file);
        let mut map = Self::empty(width, height);
        let mut cur_idx: Option<usize> = None;

        for line in reader.lines() {
            let line = line.map_err(|e| format!("map read error: {e}"))?;
            let t = line.trim();
            if let Some(rest) = t.strip_prefix("field=\"") {
                let coords = rest.trim_end_matches('"');
                if let Some((xs, ys)) = coords.split_once(',') {
                    if let (Ok(x), Ok(y)) = (xs.parse::<usize>(), ys.parse::<usize>()) {
                        cur_idx = if x < width && y < height {
                            Some(x + y * width)
                        } else {
                            None
                        };
                    }
                }
                continue;
            }
            let Some(idx) = cur_idx else { continue };
            if let Some(v) = t.strip_prefix("gsprite=") {
                if let Ok(raw) = v.parse::<i32>() {
                    let bits = raw as u32;
                    map.tiles[idx].gsprite = (bits & 0xFFFF) as u16;
                    map.tiles[idx].gsprite2 = (bits >> 16) as u16;
                }
            } else if let Some(v) = t.strip_prefix("fsprite=") {
                if let Ok(raw) = v.parse::<i32>() {
                    let bits = raw as u32;
                    map.tiles[idx].fsprite = (bits & 0xFFFF) as u16;
                    map.tiles[idx].fsprite2 = (bits >> 16) as u16;
                }
            } else if let Some(flag) = t.strip_prefix("flag=") {
                let bit = match flag {
                    "MF_MOVEBLOCK" => MF_MOVEBLOCK,
                    "MF_SIGHTBLOCK" => MF_SIGHTBLOCK,
                    "MF_INDOORS" => MF_INDOORS,
                    "MF_RESTAREA" => MF_RESTAREA,
                    "MF_SOUNDBLOCK" => MF_SOUNDBLOCK,
                    "MF_SHOUTBLOCK" => MF_SHOUTBLOCK,
                    "MF_PEACE" => MF_PEACE,
                    "MF_NEUTRAL" => MF_NEUTRAL,
                    _ => 0,
                };
                map.tiles[idx].flags |= bit;
            }
        }
        Ok(map)
    }

    #[inline]
    pub fn get(&self, x: i32, y: i32) -> MapTile {
        if x < 0 || y < 0 || x as usize >= self.width || y as usize >= self.height {
            return MapTile {
                flags: MF_MOVEBLOCK | MF_SIGHTBLOCK,
                ..MapTile::default()
            };
        }
        self.tiles[x as usize + y as usize * self.width]
    }

    #[inline]
    pub fn is_blocked(&self, x: i32, y: i32) -> bool {
        (self.get(x, y).flags & MF_MOVEBLOCK) != 0
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn negative_packed_gsprite_decodes_low_and_high_words() {
        let bits = (-420560021i32) as u32;
        assert_eq!((bits & 0xFFFF) as u16, 50027);
        assert_ne!((bits >> 16) as u16, 0);
    }
}
