//! Astonia 3 zone map loader (`zone.toml` + zlib-compressed `tiles.bin.z`) and bounded 8-directional A* pathfinding.

use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap, VecDeque};
use std::fs;
use std::io::Read;
use std::path::Path;

use astonia_proto::{MF_MOVEBLOCK, MF_SIGHTBLOCK, MF_TSIGHTBLOCK};
use flate2::read::ZlibDecoder;
use serde::Deserialize;

const MAP_MAGIC: &[u8; 4] = b"A3MP";
const MAP_VERSION: u8 = 1;

#[derive(Copy, Clone, Debug, Default)]
pub struct MapTile {
    pub gsprite: u16,
    pub gsprite2: u16,
    pub fsprite: u16,
    pub fsprite2: u16,
    pub flags: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct MapCharSpawn {
    pub x: i32,
    pub y: i32,
    pub template: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct MapItemSpawn {
    pub x: i32,
    pub y: i32,
    pub template: String,
}

#[derive(Deserialize)]
struct ZoneFile {
    #[allow(dead_code)]
    name: String,
    width: usize,
    height: usize,
    #[serde(default)]
    char_spawns: Vec<MapCharSpawn>,
    #[serde(default)]
    item_spawns: Vec<MapItemSpawn>,
}

pub struct WorldMap {
    pub width: usize,
    pub height: usize,
    pub tiles: Vec<MapTile>,
    pub char_spawns: Vec<MapCharSpawn>,
    pub item_spawns: Vec<MapItemSpawn>,
}

#[derive(Copy, Clone, Eq, PartialEq)]
struct AStarNode {
    f: i32,
    g: i32,
    x: i32,
    y: i32,
}

impl Ord for AStarNode {
    fn cmp(&self, other: &Self) -> Ordering {
        other.f.cmp(&self.f).then_with(|| other.g.cmp(&self.g))
    }
}

impl PartialOrd for AStarNode {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[inline]
fn heuristic(x1: i32, y1: i32, x2: i32, y2: i32) -> i32 {
    let dx = (x2 - x1).abs();
    let dy = (y2 - y1).abs();
    let (mn, mx) = if dx < dy { (dx, dy) } else { (dy, dx) };
    mn * 14 + (mx - mn) * 10
}

impl WorldMap {
    pub fn empty(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            tiles: vec![MapTile::default(); width * height],
            char_spawns: Vec::new(),
            item_spawns: Vec::new(),
        }
    }

    /// Load a zone from its `zone.toml` manifest and sibling `tiles.bin.z` tile grid.
    pub fn load_zone_file<P: AsRef<Path>>(zone_toml_path: P) -> Result<Self, String> {
        let toml_path = zone_toml_path.as_ref();
        let text = fs::read_to_string(toml_path)
            .map_err(|e| format!("failed to read zone {}: {e}", toml_path.display()))?;
        let zone: ZoneFile = toml::from_str(&text)
            .map_err(|e| format!("failed to parse zone {}: {e}", toml_path.display()))?;
        let tiles_path = toml_path
            .parent()
            .ok_or_else(|| format!("zone path has no parent: {}", toml_path.display()))?
            .join("tiles.bin.z");
        let data = fs::read(&tiles_path)
            .map_err(|e| format!("failed to read tiles {}: {e}", tiles_path.display()))?;
        if data.len() < 10 || &data[0..4] != MAP_MAGIC || data[4] != MAP_VERSION {
            return Err(format!("invalid tiles header in {}", tiles_path.display()));
        }
        let w = u16::from_le_bytes([data[6], data[7]]) as usize;
        let h = u16::from_le_bytes([data[8], data[9]]) as usize;
        if w != zone.width || h != zone.height {
            return Err(format!(
                "tiles dimensions ({w}x{h}) do not match zone.toml ({}x{}) in {}",
                zone.width,
                zone.height,
                tiles_path.display()
            ));
        }
        let expected = w * h * 12;
        let mut raw = Vec::with_capacity(expected);
        ZlibDecoder::new(&data[10..])
            .read_to_end(&mut raw)
            .map_err(|e| format!("failed to decompress {}: {e}", tiles_path.display()))?;
        if raw.len() != expected {
            return Err(format!(
                "tile payload length {} != expected {} in {}",
                raw.len(),
                expected,
                tiles_path.display()
            ));
        }
        let mut tiles = Vec::with_capacity(w * h);
        for c in raw.as_chunks::<12>().0 {
            tiles.push(MapTile {
                gsprite: u16::from_le_bytes([c[0], c[1]]),
                gsprite2: u16::from_le_bytes([c[2], c[3]]),
                fsprite: u16::from_le_bytes([c[4], c[5]]),
                fsprite2: u16::from_le_bytes([c[6], c[7]]),
                flags: u32::from_le_bytes([c[8], c[9], c[10], c[11]]),
            });
        }
        Ok(Self {
            width: w,
            height: h,
            tiles,
            char_spawns: zone.char_spawns,
            item_spawns: zone.item_spawns,
        })
    }

    #[inline]
    pub fn get(&self, x: i32, y: i32) -> MapTile {
        if x < 0 || y < 0 || x as usize >= self.width || y as usize >= self.height {
            return MapTile { flags: MF_MOVEBLOCK | MF_SIGHTBLOCK, ..MapTile::default() };
        }
        self.tiles[x as usize + y as usize * self.width]
    }

    #[inline]
    pub fn is_blocked(&self, x: i32, y: i32) -> bool {
        (self.get(x, y).flags & MF_MOVEBLOCK) != 0
    }

    /// Exact integer grid-DDA line-of-sight check between `(x0, y0)` and `(x1, y1)`.
    /// Endpoint tiles are excluded from blocking so walls/doors remain visible, and every
    /// intermediate tile crossed by the center-to-center ray (plus sealed diagonal wall seams)
    /// is checked so rays cannot leak around wall corners or through diagonal walls.
    pub fn has_los<F>(&self, x0: i32, y0: i32, x1: i32, y1: i32, mut extra_blocker: F) -> bool
    where
        F: FnMut(i32, i32) -> bool,
    {
        let mut blocks = |bx: i32, by: i32| -> bool {
            let flags = self.get(bx, by).flags;
            (flags & (MF_SIGHTBLOCK | MF_TSIGHTBLOCK)) != 0 || extra_blocker(bx, by)
        };

        let dx = (x1 - x0).abs() as i64;
        let dy = (y1 - y0).abs() as i64;
        if dx == 0 && dy == 0 {
            return true;
        }
        let sx = (x1 - x0).signum();
        let sy = (y1 - y0).signum();

        if dx == 0 {
            let mut y = y0 + sy;
            while y != y1 {
                if blocks(x0, y) {
                    return false;
                }
                y += sy;
            }
            return true;
        }
        if dy == 0 {
            let mut x = x0 + sx;
            while x != x1 {
                if blocks(x, y0) {
                    return false;
                }
                x += sx;
            }
            return true;
        }

        let mut x = x0;
        let mut y = y0;
        let mut t_max_x = dy;
        let mut t_max_y = dx;
        let t_delta_x = 2 * dy;
        let t_delta_y = 2 * dx;

        while (x, y) != (x1, y1) {
            if t_max_x < t_max_y {
                x += sx;
                t_max_x += t_delta_x;
            } else if t_max_y < t_max_x {
                y += sy;
                t_max_y += t_delta_y;
            } else {
                // Exact grid-corner traversal: block if both bordering orthogonal tiles are walls.
                if blocks(x + sx, y) && blocks(x, y + sy) {
                    return false;
                }
                x += sx;
                y += sy;
                t_max_x += t_delta_x;
                t_max_y += t_delta_y;
            }
            if (x, y) == (x1, y1) {
                return true;
            }
            if blocks(x, y) {
                return false;
            }
        }
        true
    }

    /// Walk a Bresenham ray from `(x0, y0)` toward `(x1, y1)`, returning the last open tile
    /// `(ix, iy)` before hitting a wall/sightblocker and whether the ray was blocked.
    pub fn trace_ray_until_blocked<F>(
        &self,
        x0: i32,
        y0: i32,
        x1: i32,
        y1: i32,
        mut extra_blocker: F,
    ) -> (i32, i32, bool)
    where
        F: FnMut(i32, i32) -> bool,
    {
        let mut x = x0;
        let mut y = y0;
        let mut last_open = (x0, y0);
        let dx = (x1 - x0).abs();
        let dy = -(y1 - y0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut err = dx + dy;

        loop {
            if (x, y) != (x0, y0) {
                let flags = self.get(x, y).flags;
                if (flags & (MF_SIGHTBLOCK | MF_TSIGHTBLOCK | MF_MOVEBLOCK)) != 0
                    || extra_blocker(x, y)
                {
                    return (last_open.0, last_open.1, true);
                }
                last_open = (x, y);
            }
            if (x, y) == (x1, y1) {
                return (x1, y1, false);
            }
            let e2 = err * 2;
            if e2 >= dy {
                if x == x1 {
                    return (last_open.0, last_open.1, false);
                }
                err += dy;
                x += sx;
            }
            if e2 <= dx {
                if y == y1 {
                    return (last_open.0, last_open.1, false);
                }
                err += dx;
                y += sy;
            }
        }
    }

    /// Bounded 8-directional A* returning the full step sequence `(nx, ny)` from `start` toward `goal`.
    /// Stops once Chebyshev distance to `goal` is `<= stop_dist` (use `0` to reach the tile
    /// itself, `1` to walk adjacent to an NPC, chest, or door).
    pub fn find_path(
        &self,
        start: (i32, i32),
        goal: (i32, i32),
        stop_dist: i32,
        max_expansions: usize,
        extra_blocked: impl Fn(i32, i32) -> bool,
    ) -> Option<VecDeque<(i32, i32)>> {
        let (sx, sy) = start;
        let (gx, gy) = goal;
        let dist0 = (gx - sx).abs().max((gy - sy).abs());
        if dist0 <= stop_dist {
            return None;
        }
        if stop_dist == 0 && (self.is_blocked(gx, gy) || extra_blocked(gx, gy)) {
            return None;
        }

        const DIRS: [(i32, i32, i32); 8] = [
            (1, 0, 10),
            (-1, 0, 10),
            (0, 1, 10),
            (0, -1, 10),
            (1, 1, 14),
            (1, -1, 14),
            (-1, 1, 14),
            (-1, -1, 14),
        ];

        let mut open = BinaryHeap::new();
        let mut g_score: HashMap<(i32, i32), i32> = HashMap::new();
        let mut came_from: HashMap<(i32, i32), (i32, i32)> = HashMap::new();

        g_score.insert(start, 0);
        open.push(AStarNode { f: heuristic(sx, sy, gx, gy), g: 0, x: sx, y: sy });

        let mut expansions = 0usize;
        let mut found: Option<(i32, i32)> = None;

        while let Some(cur) = open.pop() {
            let pos = (cur.x, cur.y);
            if cur.g > *g_score.get(&pos).unwrap_or(&i32::MAX) {
                continue;
            }
            if (gx - cur.x).abs().max((gy - cur.y).abs()) <= stop_dist {
                found = Some(pos);
                break;
            }
            expansions += 1;
            if expansions >= max_expansions {
                break;
            }

            for (dx, dy, cost) in DIRS {
                let nx = cur.x + dx;
                let ny = cur.y + dy;
                if nx < 0 || ny < 0 || nx as usize >= self.width || ny as usize >= self.height {
                    continue;
                }
                if self.is_blocked(nx, ny) || extra_blocked(nx, ny) {
                    continue;
                }
                // Prevent diagonal corner-cutting across blocked cardinals.
                if dx != 0 && dy != 0 {
                    let b1 = self.is_blocked(cur.x + dx, cur.y) || extra_blocked(cur.x + dx, cur.y);
                    let b2 = self.is_blocked(cur.x, cur.y + dy) || extra_blocked(cur.x, cur.y + dy);
                    if b1 || b2 {
                        continue;
                    }
                }
                let ng = cur.g + cost;
                if ng < *g_score.get(&(nx, ny)).unwrap_or(&i32::MAX) {
                    g_score.insert((nx, ny), ng);
                    came_from.insert((nx, ny), pos);
                    open.push(AStarNode { f: ng + heuristic(nx, ny, gx, gy), g: ng, x: nx, y: ny });
                }
            }
        }

        let mut step = found?;
        let mut path = VecDeque::new();
        while let Some(&prev) = came_from.get(&step) {
            path.push_front(step);
            if prev == start {
                return Some(path);
            }
            step = prev;
        }
        None
    }

    /// Bounded 8-directional A* returning the immediate next tile `(nx, ny)` toward `goal`.
    #[cfg(test)]
    pub fn find_next_step(
        &self,
        start: (i32, i32),
        goal: (i32, i32),
        stop_dist: i32,
        max_expansions: usize,
        extra_blocked: impl Fn(i32, i32) -> bool,
    ) -> Option<(i32, i32)> {
        self.find_path(start, goal, stop_dist, max_expansions, extra_blocked)
            .and_then(|mut p| p.pop_front())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn negative_packed_gsprite_decodes_low_and_high_words() {
        let bits = (-420560021i32) as u32;
        assert_eq!((bits & 0xFFFF) as u16, 50027);
        assert_ne!((bits >> 16) as u16, 0);
    }

    #[test]
    fn astar_routes_around_u_wall() {
        let mut m = WorldMap::empty(16, 16);
        // U-shaped wall opening to the west around (5,5) -> (8,5)
        for y in 3..=7 {
            m.tiles[6 + y * 16].flags |= MF_MOVEBLOCK;
        }
        m.tiles[5 + 3 * 16].flags |= MF_MOVEBLOCK;
        m.tiles[5 + 7 * 16].flags |= MF_MOVEBLOCK;
        m.tiles[4 + 3 * 16].flags |= MF_MOVEBLOCK;
        m.tiles[4 + 7 * 16].flags |= MF_MOVEBLOCK;

        let path = m.find_path((5, 5), (8, 5), 0, 500, |_, _| false).unwrap();
        assert_eq!(path.back(), Some(&(8, 5)));
        assert!(path.len() >= 7);
        for &(x, y) in &path {
            assert!(!m.is_blocked(x, y));
        }

        let mut cur = (5, 5);
        let goal = (8, 5);
        let mut steps = 0;
        while cur != goal && steps < 40 {
            let next = m.find_next_step(cur, goal, 0, 500, |_, _| false).unwrap();
            assert!(!m.is_blocked(next.0, next.1));
            cur = next;
            steps += 1;
        }
        assert_eq!(cur, goal);
    }

    #[test]
    fn astar_stop_dist_reaches_adjacent_blocked_goal() {
        let mut m = WorldMap::empty(16, 16);
        m.tiles[6 + 5 * 16].flags |= MF_MOVEBLOCK; // chest or closed door
        let next = m.find_next_step((4, 5), (6, 5), 1, 100, |_, _| false);
        assert_eq!(next, Some((5, 5)));
    }

    #[test]
    fn los_checks_walls_endpoints_and_extra_blockers() {
        let mut m = WorldMap::empty(16, 16);
        assert!(m.has_los(2, 2, 10, 2, |_, _| false));
        m.tiles[6 + 2 * 16].flags |= MF_SIGHTBLOCK;
        // Intervening wall blocks sight past it, but wall tile itself remains visible.
        assert!(!m.has_los(2, 2, 10, 2, |_, _| false));
        assert!(m.has_los(2, 2, 6, 2, |_, _| false));
        // Dynamic closed-door blocker blocks LOS too.
        assert!(!m.has_los(2, 5, 10, 5, |x, y| x == 5 && y == 5));
        assert!(m.has_los(2, 5, 5, 5, |x, y| x == 5 && y == 5));
    }

    #[test]
    fn los_blocks_wall_corners_and_diagonal_seams() {
        let mut m = WorldMap::empty(16, 16);
        // 1. Sealed diagonal wall seam: (5,4) and (4,5) are walls -> (4,4) cannot see (5,5).
        m.tiles[5 + 4 * 16].flags |= MF_SIGHTBLOCK;
        m.tiles[4 + 5 * 16].flags |= MF_SIGHTBLOCK;
        assert!(!m.has_los(4, 4, 5, 5, |_, _| false));
        assert!(!m.has_los(5, 5, 4, 4, |_, _| false));

        // 2. Open corner peek: only (5,4) is wall -> (4,4) can see (5,5).
        m.tiles[4 + 5 * 16].flags &= !MF_SIGHTBLOCK;
        assert!(m.has_los(4, 4, 5, 5, |_, _| false));
        assert!(m.has_los(5, 5, 4, 4, |_, _| false));

        // 3. Shallow ray across a doorway wall: wall at (10,10), open doorway at (10,11).
        // Center-to-center ray from (9,10) to (11,11) enters (10,10) and must be blocked!
        m.tiles[10 + 10 * 16].flags |= MF_SIGHTBLOCK;
        assert!(!m.has_los(9, 10, 11, 11, |_, _| false));
        assert!(!m.has_los(11, 11, 9, 10, |_, _| false));
        // Straight through the open doorway (9,11) -> (11,11) remains clear.
        assert!(m.has_los(9, 11, 11, 11, |_, _| false));
    }

    #[test]
    fn trace_ray_stops_before_wall() {
        let mut m = WorldMap::empty(16, 16);
        assert_eq!(m.trace_ray_until_blocked(2, 2, 10, 2, |_, _| false), (10, 2, false));
        m.tiles[6 + 2 * 16].flags |= MF_SIGHTBLOCK | MF_MOVEBLOCK;
        assert_eq!(m.trace_ray_until_blocked(2, 2, 10, 2, |_, _| false), (5, 2, true));
        assert_eq!(m.trace_ray_until_blocked(2, 5, 10, 5, |x, y| x == 4 && y == 5), (3, 5, true));
    }
}
