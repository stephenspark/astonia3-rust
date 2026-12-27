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

/// Compact boolean field-of-view grid centered at `(0, 0)` spanning `[-radius, +radius]`.
#[derive(Clone, Debug)]
pub struct FovGrid {
    radius: i32,
    side: usize,
    bits: Vec<bool>,
}

impl FovGrid {
    fn new(radius: i32) -> Self {
        let r = radius.max(0);
        let side = (r as usize) * 2 + 1;
        Self { radius: r, side, bits: vec![false; side * side] }
    }

    #[inline]
    fn set(&mut self, dx: i32, dy: i32) {
        if dx.abs() <= self.radius && dy.abs() <= self.radius {
            let x = (dx + self.radius) as usize;
            let y = (dy + self.radius) as usize;
            self.bits[x + y * self.side] = true;
        }
    }

    #[inline]
    pub fn is_visible(&self, dx: i32, dy: i32) -> bool {
        if dx.abs() <= self.radius && dy.abs() <= self.radius {
            let x = (dx + self.radius) as usize;
            let y = (dy + self.radius) as usize;
            self.bits[x + y * self.side]
        } else {
            false
        }
    }
}

#[derive(Clone, Copy)]
struct FovSlope {
    num: i64,
    den: i64, // always > 0
}

impl FovSlope {
    #[inline]
    fn tile_left(depth: i32, col: i32) -> Self {
        Self { num: 2 * col as i64 - 1, den: 2 * depth as i64 }
    }

    #[inline]
    fn round_ties_up(self, depth: i32) -> i32 {
        let d = depth as i64;
        (2 * d * self.num + self.den).div_euclid(2 * self.den) as i32
    }

    #[inline]
    fn round_ties_down(self, depth: i32) -> i32 {
        let d = depth as i64;
        -(-(2 * d * self.num - self.den)).div_euclid(2 * self.den) as i32
    }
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

    /// Computes a symmetric 4-quadrant shadowcasting field-of-view grid centered at `(ox, oy)`
    /// out to Chebyshev `radius`.
    ///
    /// Unlike single-ray center-to-center DDA (which clips grazing wall faces along corridors
    /// and causes walls right beside the player to flicker or vanish at oblique angles),
    /// symmetric shadowcasting guarantees:
    /// - Continuous, gap-free visibility of every wall face bordering visible open tiles
    /// - Symmetry between open floor tiles (`A sees B <=> B sees A`)
    /// - Sealed diagonal wall seams never leak vision into rooms behind them
    /// - `O(visible_tiles)` work per step instead of `O(r^3)` per-tile raycasting
    pub fn compute_fov<F>(&self, ox: i32, oy: i32, radius: i32, mut extra_blocker: F) -> FovGrid
    where
        F: FnMut(i32, i32) -> bool,
    {
        let r = radius.max(0);
        let mut grid = FovGrid::new(r);
        grid.set(0, 0);
        if r == 0 {
            return grid;
        }

        let mut is_opaque = |bx: i32, by: i32| -> bool {
            let flags = self.get(bx, by).flags;
            (flags & (MF_SIGHTBLOCK | MF_TSIGHTBLOCK)) != 0 || extra_blocker(bx, by)
        };

        // Pre-check cardinal neighbors once so depth=1 diagonal seam checks are O(1).
        let n_wall = is_opaque(ox, oy - 1);
        let s_wall = is_opaque(ox, oy + 1);
        let e_wall = is_opaque(ox + 1, oy);
        let w_wall = is_opaque(ox - 1, oy);

        let mut stack: Vec<(i32, FovSlope, FovSlope)> = Vec::with_capacity(32);
        for quad in 0u8..4 {
            stack.clear();
            stack.push((1, FovSlope { num: -1, den: 1 }, FovSlope { num: 1, den: 1 }));

            while let Some((depth, mut start_slope, end_slope)) = stack.pop() {
                if depth > r {
                    continue;
                }
                let min_col = start_slope.round_ties_up(depth);
                let max_col = end_slope.round_ties_down(depth);
                if min_col > max_col {
                    continue;
                }

                let mut prev_was_wall: Option<bool> = None;
                for col in min_col..=max_col {
                    let (dx, dy) = match quad {
                        0 => (col, -depth), // North
                        1 => (col, depth),  // South
                        2 => (depth, col),  // East
                        _ => (-depth, col), // West
                    };
                    if dx.abs() > r || dy.abs() > r {
                        continue;
                    }
                    let wx = ox + dx;
                    let wy = oy + dy;
                    let mut is_wall = is_opaque(wx, wy);

                    // Prevent open tiles from leaking across a sealed depth=1 diagonal corner seam
                    // (e.g. north wall + east wall sealing off NE floor), while keeping corner wall
                    // pillars themselves visible.
                    let sealed_diag = depth == 1
                        && col.abs() == 1
                        && !is_wall
                        && match (dx, dy) {
                            (1, -1) => n_wall && e_wall,
                            (-1, -1) => n_wall && w_wall,
                            (1, 1) => s_wall && e_wall,
                            (-1, 1) => s_wall && w_wall,
                            _ => false,
                        };
                    if sealed_diag {
                        is_wall = true;
                    } else {
                        let symmetric = (col as i64) * start_slope.den
                            >= (depth as i64) * start_slope.num
                            && (col as i64) * end_slope.den <= (depth as i64) * end_slope.num;
                        if is_wall || symmetric {
                            grid.set(dx, dy);
                        }
                    }

                    if let Some(prev_wall) = prev_was_wall {
                        if prev_wall && !is_wall {
                            start_slope = FovSlope::tile_left(depth, col);
                        } else if !prev_wall && is_wall {
                            let next_end = FovSlope::tile_left(depth, col);
                            stack.push((depth + 1, start_slope, next_end));
                        }
                    }
                    prev_was_wall = Some(is_wall);
                }

                if prev_was_wall == Some(false) {
                    stack.push((depth + 1, start_slope, end_slope));
                }
            }
        }

        grid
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

    #[test]
    fn fov_keeps_corridor_walls_continuously_visible_at_distance_1_and_2() {
        let mut m = WorldMap::empty(32, 32);
        // Horizontal wall along y = 10 from x = 4..=26
        for x in 4..=26 {
            m.tiles[x + 10 * 32].flags |= MF_SIGHTBLOCK;
        }

        // Standing right next to the wall (y = 11) and 2 tiles away (y = 12):
        // every wall tile in range must be visible (no grazing/checkerboard dropouts),
        // and no tile behind the wall (y = 9) may leak through.
        for &py in &[11i32, 12i32] {
            let fov = m.compute_fov(15, py, 10, |_, _| false);
            for x in 6..=24 {
                assert!(
                    fov.is_visible(x - 15, 10 - py),
                    "wall ({x}, 10) must be visible from (15, {py})"
                );
                assert!(
                    !fov.is_visible(x - 15, 9 - py),
                    "tile ({x}, 9) behind wall must stay hidden from (15, {py})"
                );
            }
        }
    }

    #[test]
    fn fov_handles_room_corners_closed_doors_and_sealed_diagonals() {
        let mut m = WorldMap::empty(24, 24);
        // Enclosed room x in 8..=16, y in 8..=16 with corner pillars and a closed door at (12, 8).
        for i in 8..=16 {
            m.tiles[i + 8 * 24].flags |= MF_SIGHTBLOCK;
            m.tiles[i + 16 * 24].flags |= MF_SIGHTBLOCK;
            m.tiles[8 + i * 24].flags |= MF_SIGHTBLOCK;
            m.tiles[16 + i * 24].flags |= MF_SIGHTBLOCK;
        }
        // Clear tile flag at doorway (12, 8) and simulate closed door via extra_blocker.
        m.tiles[12 + 8 * 24].flags &= !MF_SIGHTBLOCK;

        // Player outside the room right in front of the closed door at (12, 7):
        let fov_closed = m.compute_fov(12, 7, 10, |x, y| x == 12 && y == 8);
        assert!(fov_closed.is_visible(0, 1), "closed door itself must be visible");
        for x in 8..=16 {
            assert!(
                fov_closed.is_visible(x - 12, 8 - 7),
                "front wall ({x}, 8) must stay continuously visible when standing beside door"
            );
        }
        // Interior behind closed door must stay hidden.
        assert!(!fov_closed.is_visible(0, 2));
        assert!(!fov_closed.is_visible(1, 2));
        assert!(!fov_closed.is_visible(-1, 2));

        // Opening the door reveals the room interior straight through the doorway.
        let fov_open = m.compute_fov(12, 7, 10, |_, _| false);
        assert!(fov_open.is_visible(0, 2));
        assert!(fov_open.is_visible(0, 4));

        // Standing in the inner corner (9, 9): corner pillar (8, 8) is visible,
        // while outside floor (7, 7) behind the sealed diagonal seam is hidden.
        let fov_in = m.compute_fov(9, 9, 8, |x, y| x == 12 && y == 8);
        assert!(fov_in.is_visible(-1, -1), "inner corner wall (8, 8) must be visible");
        assert!(!fov_in.is_visible(-2, -2), "outside tile (7, 7) must not leak through corner");

        // Explicit sealed diagonal floor test: walls at (5, 4) and (4, 5), open floor at (5, 5).
        let mut diag = WorldMap::empty(12, 12);
        diag.tiles[5 + 4 * 12].flags |= MF_SIGHTBLOCK;
        diag.tiles[4 + 5 * 12].flags |= MF_SIGHTBLOCK;
        let fov_diag = diag.compute_fov(4, 4, 4, |_, _| false);
        assert!(fov_diag.is_visible(1, 0));
        assert!(fov_diag.is_visible(0, 1));
        assert!(!fov_diag.is_visible(1, 1), "sealed diagonal seam must block floor (5, 5)");
    }

    #[test]
    fn fov_is_symmetric_for_open_floor_tiles() {
        let mut m = WorldMap::empty(16, 16);
        for &(wx, wy) in &[(6, 5), (6, 6), (6, 7), (9, 8), (10, 8)] {
            m.tiles[wx + wy * 16].flags |= MF_SIGHTBLOCK;
        }
        let mut grids = Vec::with_capacity(16 * 16);
        for y in 0..16 {
            for x in 0..16 {
                grids.push(m.compute_fov(x, y, 12, |_, _| false));
            }
        }
        for y0 in 2..14 {
            for x0 in 2..14 {
                if (m.get(x0, y0).flags & MF_SIGHTBLOCK) != 0 {
                    continue;
                }
                for y1 in 2..14 {
                    for x1 in 2..14 {
                        if (m.get(x1, y1).flags & MF_SIGHTBLOCK) != 0 {
                            continue;
                        }
                        let a_sees_b = grids[(x0 + y0 * 16) as usize].is_visible(x1 - x0, y1 - y0);
                        let b_sees_a = grids[(x1 + y1 * 16) as usize].is_visible(x0 - x1, y0 - y1);
                        assert_eq!(
                            a_sees_b, b_sees_a,
                            "asymmetric FOV between ({x0},{y0}) and ({x1},{y1})"
                        );
                    }
                }
            }
        }
    }
}
