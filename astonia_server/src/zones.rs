//! Multi-zone world manager and Astonia 3 Teleport Network registry.
//! Lazily loads any zone under `data/zones/<area_id>/` in-process.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use crate::map::WorldMap;
use crate::templates::TemplateCatalog;
use crate::world::World;

#[derive(Clone, Copy, Debug)]
pub struct TeleportNode {
    pub name: &'static str,
    pub x: i32,
    pub y: i32,
    pub area: u16,
}

/// Teleport Network destinations matching `Astonia_3_Server/transport.c` verbatim.
pub const TELEPORT_NODES: [TeleportNode; 26] = [
    TeleportNode { name: "Cameron", x: 139, y: 75, area: 1 }, // 00
    TeleportNode { name: "Cameron", x: 139, y: 75, area: 1 }, // 01
    TeleportNode { name: "Aston", x: 129, y: 201, area: 3 },  // 02
    TeleportNode { name: "Tribe of the Isara", x: 239, y: 249, area: 6 }, // 03
    TeleportNode { name: "Tribe of the Cerasa", x: 92, y: 164, area: 6 }, // 04
    TeleportNode { name: "Maze of the Cerasa", x: 49, y: 135, area: 6 }, // 05
    TeleportNode { name: "Defense Tunnels of the Cerasa", x: 14, y: 114, area: 6 }, // 06
    TeleportNode { name: "Zalina Entrance", x: 5, y: 4, area: 6 }, // 07
    TeleportNode { name: "Tribe of the Zalina", x: 172, y: 36, area: 6 }, // 08
    TeleportNode { name: "Teufelheim", x: 225, y: 249, area: 34 }, // 09
    TeleportNode { name: "*empty*", x: 0, y: 0, area: 0 },    // 10
    TeleportNode { name: "*empty*", x: 0, y: 0, area: 0 },    // 11
    TeleportNode { name: "Ice 1", x: 93, y: 102, area: 10 },  // 12
    TeleportNode { name: "Ice 2", x: 11, y: 113, area: 10 },  // 13
    TeleportNode { name: "Ice 3", x: 241, y: 87, area: 10 },  // 14
    TeleportNode { name: "Ice 4", x: 213, y: 156, area: 11 }, // 15
    TeleportNode { name: "Ice 5", x: 189, y: 80, area: 11 },  // 16
    TeleportNode { name: "Nomad Plains", x: 16, y: 124, area: 19 }, // 17
    TeleportNode { name: "*empty*", x: 0, y: 0, area: 0 },    // 18
    TeleportNode { name: "*empty*", x: 0, y: 0, area: 0 },    // 19
    TeleportNode { name: "Forest", x: 181, y: 117, area: 16 }, // 20
    TeleportNode { name: "Exkordon", x: 65, y: 106, area: 17 }, // 21
    TeleportNode { name: "Brannington", x: 202, y: 226, area: 29 }, // 22
    TeleportNode { name: "Grimroot", x: 210, y: 246, area: 31 }, // 23
    TeleportNode { name: "Caligar", x: 230, y: 62, area: 36 }, // 24
    TeleportNode { name: "Arkhata", x: 28, y: 20, area: 37 }, // 25
];

/// Return a 12-byte (96-bit) unlock mask with every real Teleport Network node enabled.
pub fn teleport_unlock_mask() -> [u8; 12] {
    let mut mask = [0u8; 12];
    for (idx, node) in TELEPORT_NODES.iter().enumerate() {
        if node.area > 0 {
            mask[idx / 8] |= 1u8 << (idx & 7);
        }
    }
    mask
}

/// Return `<zones_root>/<area_id>/zone.toml` if the zone manifest and tile grid exist.
pub fn find_zone_map(zones_root: &Path, area_id: u16) -> Option<PathBuf> {
    let dir = zones_root.join(area_id.to_string());
    let manifest = dir.join("zone.toml");
    if manifest.is_file() && dir.join("tiles.bin.z").is_file() { Some(manifest) } else { None }
}

pub struct ZoneManager {
    pub zones_root: PathBuf,
    primary_map: PathBuf,
    generic_templates: TemplateCatalog,
    zones: HashMap<u16, World>,
    loading: HashSet<u16>,
    preload_tx: Sender<(u16, World)>,
    preload_rx: Receiver<(u16, World)>,
}

impl ZoneManager {
    pub fn new(zones_root: PathBuf, primary_map: PathBuf) -> Self {
        let generic_dir = zones_root.join("generic");
        let mut generic_templates = TemplateCatalog::default();
        if generic_dir.is_dir()
            && let Err(e) = generic_templates.load_dir(&generic_dir)
        {
            eprintln!("warning: generic template load error: {e}");
        }
        let (preload_tx, preload_rx) = mpsc::channel();
        let mut mgr = Self {
            zones_root,
            primary_map,
            generic_templates,
            zones: HashMap::new(),
            loading: HashSet::new(),
            preload_tx,
            preload_rx,
        };
        let _ = mgr.ensure_zone(1);
        mgr
    }

    fn load_world_from_disk(
        zones_root: &Path,
        primary_map: &Path,
        generic_templates: &TemplateCatalog,
        area_id: u16,
    ) -> Result<World, String> {
        let map_path = if area_id == 1 && primary_map.is_file() {
            primary_map.to_path_buf()
        } else {
            find_zone_map(zones_root, area_id).ok_or_else(|| {
                format!("Zone {area_id} map not found under {}", zones_root.display())
            })?
        };
        let zone_dir = map_path
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| zones_root.join(area_id.to_string()));
        let mut templates = generic_templates.clone();
        if zone_dir.is_dir()
            && let Err(e) = templates.load_dir(&zone_dir)
        {
            eprintln!("warning: zone {area_id} template load error: {e}");
        }
        let map = WorldMap::load_zone_file(&map_path).unwrap_or_else(|e| {
            eprintln!("warning: {e} (falling back to empty map)");
            WorldMap::empty(256, 256)
        });
        Ok(World::from_map_and_templates(map, templates))
    }

    /// Spawn a single sequential background worker that preloads Zone 3 (Aston) first and then
    /// every other available zone on disk so players almost never block the 60 Hz tick thread
    /// when transitioning into a new zone.
    pub fn preload_all_remaining_async(&mut self) {
        let mut to_load = Vec::new();
        if !self.zones.contains_key(&3) && self.loading.insert(3) {
            to_load.push(3u16);
        }
        if let Ok(entries) = std::fs::read_dir(&self.zones_root) {
            let mut ids: Vec<u16> = entries
                .flatten()
                .filter_map(|e| e.file_name().to_str()?.parse::<u16>().ok())
                .filter(|&id| id != 1 && id != 3 && find_zone_map(&self.zones_root, id).is_some())
                .collect();
            ids.sort_unstable();
            for id in ids {
                if !self.zones.contains_key(&id) && self.loading.insert(id) {
                    to_load.push(id);
                }
            }
        }
        if to_load.is_empty() {
            return;
        }
        let zones_root = self.zones_root.clone();
        let primary_map = self.primary_map.clone();
        let generic = self.generic_templates.clone();
        let tx = self.preload_tx.clone();
        let _ = thread::Builder::new().name("zone-preloader".into()).spawn(move || {
            for area_id in to_load {
                if let Ok(world) =
                    Self::load_world_from_disk(&zones_root, &primary_map, &generic, area_id)
                    && tx.send((area_id, world)).is_err()
                {
                    break;
                }
            }
        });
    }

    /// Spawn a background worker thread to load and parse a single zone off the 60 Hz main tick loop.
    #[allow(dead_code)]
    pub fn preload_zone_async(&mut self, area_id: u16) {
        if self.zones.contains_key(&area_id) || !self.loading.insert(area_id) {
            return;
        }
        let zones_root = self.zones_root.clone();
        let primary_map = self.primary_map.clone();
        let generic = self.generic_templates.clone();
        let tx = self.preload_tx.clone();
        let _ = thread::Builder::new().name(format!("zone-load-{area_id}")).spawn(move || {
            if let Ok(world) =
                Self::load_world_from_disk(&zones_root, &primary_map, &generic, area_id)
            {
                let _ = tx.send((area_id, world));
            }
        });
    }

    /// Non-blockingly integrate any zones finished by background loader threads.
    pub fn poll_preloaded(&mut self) {
        while let Ok((area_id, world)) = self.preload_rx.try_recv() {
            self.loading.remove(&area_id);
            if let std::collections::hash_map::Entry::Vacant(e) = self.zones.entry(area_id) {
                println!(
                    "Preloaded zone {area_id}: {} NPCs, {} items",
                    world.npcs.len(),
                    world.items.len()
                );
                e.insert(world);
            }
        }
    }

    pub fn ensure_zone(&mut self, area_id: u16) -> Result<&mut World, String> {
        self.poll_preloaded();
        if !self.zones.contains_key(&area_id) {
            let world = Self::load_world_from_disk(
                &self.zones_root,
                &self.primary_map,
                &self.generic_templates,
                area_id,
            )?;
            println!(
                "Loaded zone {area_id}: {} NPCs, {} items",
                world.npcs.len(),
                world.items.len()
            );
            self.loading.remove(&area_id);
            self.zones.insert(area_id, world);
        }
        Ok(self.zones.get_mut(&area_id).unwrap())
    }

    pub fn zone(&self, area_id: u16) -> Option<&World> {
        self.zones.get(&area_id)
    }

    pub fn zone_mut(&mut self, area_id: u16) -> Option<&mut World> {
        self.zones.get_mut(&area_id)
    }

    pub fn loaded_zone_ids(&self) -> Vec<u16> {
        let mut ids: Vec<u16> = self.zones.keys().copied().collect();
        ids.sort_unstable();
        ids
    }

    #[cfg(test)]
    pub fn empty_for_test() -> Self {
        let (preload_tx, preload_rx) = mpsc::channel();
        Self {
            zones_root: PathBuf::new(),
            primary_map: PathBuf::new(),
            generic_templates: TemplateCatalog::default(),
            zones: HashMap::new(),
            loading: HashSet::new(),
            preload_tx,
            preload_rx,
        }
    }

    #[cfg(test)]
    pub fn insert_test_zone(&mut self, area_id: u16, world: World) {
        self.zones.insert(area_id, world);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo_zones() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).parent().unwrap().join("data").join("zones")
    }

    #[test]
    fn zone_manager_loads_zone1_and_lazy_loads_aston() {
        let zones_root = repo_zones();
        let primary = zones_root.join("1").join("zone.toml");
        let mut mgr = ZoneManager::new(zones_root, primary);

        assert!(mgr.zone(1).is_some());
        assert!(mgr.zone(3).is_none());

        let aston_node = TELEPORT_NODES[2];
        assert_eq!(aston_node.name, "Aston");
        assert_eq!(aston_node.area, 3);

        let aston = mgr.ensure_zone(aston_node.area).unwrap();
        assert!(!aston.npcs.is_empty());
        assert_eq!(mgr.loaded_zone_ids(), vec![1, 3]);

        let mask = teleport_unlock_mask();
        assert_ne!(mask[0] & (1 << 2), 0); // Aston unlocked
        assert_eq!(mask[1] & (1 << 2), 0); // Slot 10 (*empty*) locked
    }

    #[test]
    fn all_36_zones_load_cleanly() {
        let zones_root = repo_zones();
        let mut count = 0usize;
        for entry in std::fs::read_dir(&zones_root).unwrap().filter_map(|e| e.ok()) {
            let name = entry.file_name();
            let Some(area_id) = name.to_str().and_then(|s| s.parse::<u16>().ok()) else {
                continue;
            };
            let manifest = find_zone_map(&zones_root, area_id)
                .unwrap_or_else(|| panic!("missing zone.toml/tiles.bin.z for zone {area_id}"));
            let map = WorldMap::load_zone_file(&manifest)
                .unwrap_or_else(|e| panic!("zone {area_id} failed: {e}"));
            assert_eq!((map.width, map.height), (256, 256));
            assert_eq!(map.tiles.len(), 256 * 256);
            count += 1;
        }
        assert_eq!(count, 36);
    }
}
