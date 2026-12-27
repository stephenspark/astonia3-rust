//! Client network session, framing, zlib decompression, cross-platform unique-id persistence,
//! and shared client globals.
//! Replaces the remaining OS/Winsock/zlib code in `Astonia_3_Client/moac/client.c`.

pub mod protocol;
pub mod server_dispatch;
pub mod server_effects;
pub mod server_map;
pub mod server_state;

use crate::app::APP;
use crate::gui::state::with_gui_panel;
use std::cell::RefCell;
use std::io::{self, ErrorKind, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, TcpStream};
use std::sync::Mutex;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use astonia_proto::crypto::EncryptedChannel;
use flate2::{Decompress, FlushDecompress, Status};

use crate::net::server_dispatch::{CQueueSlot, prefetch};
use crate::net::server_effects::{CCeffectSlot, CPlayer};
use crate::net::server_map::{CMap, auto_tick};
use crate::questlog::{CQuest, CShrinePpd};
use crate::skill::V_MAX;

const DIST: usize = crate::net::server_map::DIST;
const MAPDX: usize = DIST * 2 + 1;
const MAPDY: usize = DIST * 2 + 1;
const MAP_CELLS: usize = MAPDX * MAPDY;
const MAXCHARS: usize = 2048;
const MAXEF: usize = 64;
const INVENTORYSIZE: usize = 110;
const CONTAINERSIZE: usize = 110;
const MAXQUEST: usize = 100;
const MAXSHRINE: usize = 256;
const Q_SIZE: usize = 16;
const MAX_INBUF: usize = 0xFFFFF;
const MAX_OUTBUF: usize = 0xFFFFF;

const LOCALHOST_U32: i32 = ((127u32 << 24) | 1u32) as i32;

const ZERO_COMPLEX: crate::net::server_map::CComplexSprite =
    crate::net::server_map::CComplexSprite {
        sprite: 0,
        c1: 0,
        c2: 0,
        c3: 0,
        shine: 0,
        cr: 0,
        cg: 0,
        cb: 0,
        light: 0,
        sat: 0,
        scale: 0,
    };

const ZERO_MAP: CMap = CMap {
    gsprite: 0,
    gsprite2: 0,
    fsprite: 0,
    fsprite2: 0,
    isprite: 0,
    ic1: 0,
    ic2: 0,
    ic3: 0,
    flags: 0,
    csprite: 0,
    cn: 0,
    cflags: 0,
    action: 0,
    duration: 0,
    step: 0,
    dir: 0,
    health: 0,
    mana: 0,
    shield: 0,
    ef: [0; 4],
    sink: 0,
    value: 0,
    mmf: 0,
    rlight: 0,
    rc: ZERO_COMPLEX,
    ri: ZERO_COMPLEX,
    rf: ZERO_COMPLEX,
    rf2: ZERO_COMPLEX,
    rg: ZERO_COMPLEX,
    rg2: ZERO_COMPLEX,
    xadd: 0,
    yadd: 0,
    ex_flags: 0,
    ex_map_flags: 0,
    ex_chrname: std::ptr::null_mut(),
    ex_itmname: std::ptr::null_mut(),
    sec_nr: 0,
    sec_line: 0,
};

const ZERO_PLAYER: CPlayer = CPlayer {
    name: [0; 80],
    csprite: 0,
    level: 0,
    c1: 0,
    c2: 0,
    c3: 0,
    clan: 0,
    pk_status: 0,
    rhand_equip: 0,
    lhand_equip: 0,
};

// -------------------------------------------------------------------------
// Exported client globals (ABI-identical to original `client.c`)
// -------------------------------------------------------------------------

/// Local player identity, action state, camera origin, and display flags.
#[derive(Copy, Clone)]
pub struct PlayerState {
    pub display_gfx: i32,
    pub display_time: i32,
    pub username: [u8; 40],
    pub password: [u8; 16],
    pub act: i32,
    pub actx: i32,
    pub acty: i32,
    pub cflags: u32,
    pub csprite: u32,
    pub originx: i32,
    pub originy: i32,
    pub pspeed: i32,
    pub pcombat: i32,
}

impl PlayerState {
    pub const fn new() -> Self {
        Self {
            display_gfx: 0,
            display_time: 0,
            username: [0; 40],
            password: [0; 16],
            act: 0,
            actx: 0,
            acty: 0,
            cflags: 0,
            csprite: 0,
            originx: 0,
            originy: 0,
            pspeed: 0,
            pcombat: 0,
        }
    }
}

thread_local! {
    static PLAYER_STATE: RefCell<PlayerState> = const { RefCell::new(PlayerState::new()) };
}

#[inline]
pub fn player_state() -> PlayerState {
    PLAYER_STATE.with_borrow(|p| *p)
}

#[inline]
pub fn with_player_state<R>(f: impl FnOnce(&mut PlayerState) -> R) -> R {
    PLAYER_STATE.with_borrow_mut(f)
}
/// Network connection, socket state, and I/O buffers.
pub struct NetConn {
    pub rec_bytes: i32,
    pub sent_bytes: i32,
    pub sock: i32,
    pub sockstate: i32,
    pub socktime: u32,
    pub socktimeout: i32,
    pub change_area: i32,
    pub kicked_out: i32,
    pub disconnect_reason: [u8; 200],
    pub target_port: i32,
    pub backup_server: i32,
    pub developer_server: i32,
    pub unique: u32,
    pub usum: u32,
    pub sock_server: u32,
    pub sock_port: u16,
    pub sock_user: [u8; 80],
    pub sock_done: i32,
    pub target_server: i32,
    pub base_server: i32,
    pub zsinit: i32,
    pub inused: i32,
    pub indone: i32,
    pub login_done: i32,
    pub inbuf: Box<[u8]>,
    pub outused: i32,
    pub outbuf: Box<[u8]>,
}

impl NetConn {
    pub fn new() -> Self {
        let mut sock_user = [0u8; 80];
        sock_user[0] = b'a';
        sock_user[1] = b's';
        sock_user[2] = b't';
        sock_user[3] = b'o';
        sock_user[4] = b'n';
        sock_user[5] = b'i';
        sock_user[6] = b'a';
        Self {
            rec_bytes: 0,
            sent_bytes: 0,
            sock: -1,
            sockstate: 0,
            socktime: 0,
            socktimeout: 0,
            change_area: 0,
            kicked_out: 0,
            disconnect_reason: [0; 200],
            target_port: 5556,
            backup_server: 0,
            developer_server: 0,
            unique: 0,
            usum: 0,
            sock_server: 0,
            sock_port: 1080,
            sock_user,
            sock_done: 0,
            // `DEVELOPER` + `DB` mode defaults to 127.0.0.1
            target_server: LOCALHOST_U32,
            base_server: LOCALHOST_U32,
            zsinit: 0,
            inused: 0,
            indone: 0,
            login_done: 0,
            inbuf: vec![0u8; MAX_INBUF].into_boxed_slice(),
            outused: 0,
            outbuf: vec![0u8; MAX_OUTBUF].into_boxed_slice(),
        }
    }
}

/// Client-server tick synchronization and packet queue.
pub struct TickSync {
    pub tick: i32,
    pub mirror: i32,
    pub newmirror: i32,
    pub lasttick: i32,
    pub lastticksize: i32,
    pub realtime: i32,
    pub queue: Box<[CQueueSlot]>,
    pub q_in: i32,
    pub q_out: i32,
    pub q_size: i32,
    pub server_cycles: i32,
    pub ticksize: i32,
    /// Server simulation rate in Hz (defaults to 24 for legacy C servers;
    /// updated dynamically via `SV_TICKRATE`).
    pub tickrate: i32,
}

impl TickSync {
    pub fn new() -> Self {
        Self {
            tick: 0,
            mirror: 0,
            newmirror: 0,
            lasttick: 0,
            lastticksize: 0,
            realtime: 0,
            queue: (0..Q_SIZE).map(|_| CQueueSlot::new()).collect(),
            q_in: 0,
            q_out: 0,
            q_size: 0,
            server_cycles: 0,
            ticksize: 0,
            tickrate: 24,
        }
    }
}

#[inline]
pub fn current_tickrate() -> i32 {
    SYNC.with_borrow(|s| s.tickrate.clamp(12, 120))
}

thread_local! {
    pub static NET: RefCell<NetConn> = RefCell::new(NetConn::new());
    pub static SYNC: RefCell<TickSync> = RefCell::new(TickSync::new());
    pub static WORLD: RefCell<WorldState> = RefCell::new(WorldState::new());
}

/// World tile grids, character/effect tables, inventory, skills, and quests.
pub struct WorldState {
    pub map: Box<[CMap]>,
    pub map2: Box<[CMap]>,
    pub value: [[i32; V_MAX]; 2],
    pub item: [i32; INVENTORYSIZE],
    pub item_flags: [i32; INVENTORYSIZE],
    pub player: Box<[CPlayer]>,
    pub ceffect: [CCeffectSlot; MAXEF],
    pub ueffect: [u8; MAXEF],
    pub pent_str: [[u8; 80]; 7],
    pub may_teleport: [i32; 64 + 32],
    pub quest: [CQuest; MAXQUEST],
    pub shrine: CShrinePpd,
}

impl WorldState {
    pub fn new() -> Self {
        Self {
            map: vec![ZERO_MAP; MAP_CELLS].into_boxed_slice(),
            map2: vec![ZERO_MAP; MAP_CELLS].into_boxed_slice(),
            value: [[0; V_MAX]; 2],
            item: [0; INVENTORYSIZE],
            item_flags: [0; INVENTORYSIZE],
            player: vec![ZERO_PLAYER; MAXCHARS].into_boxed_slice(),
            ceffect: [CCeffectSlot { words: [0; 8] }; MAXEF],
            ueffect: [0; MAXEF],
            pent_str: [[0; 80]; 7],
            may_teleport: [0; 64 + 32],
            quest: [CQuest { bits: 0 }; MAXQUEST],
            shrine: CShrinePpd { used: [0; MAXSHRINE / 32], continuity: 0 },
        }
    }
}

// World state is declared alongside NET and SYNC in thread_local! above.

/// Local player vitals, experience, and gold.
#[derive(Copy, Clone)]
pub struct PlayerVitals {
    pub hp: i32,
    pub mana: i32,
    pub rage: i32,
    pub endurance: i32,
    pub lifeshield: i32,
    pub experience: i32,
    pub experience_used: i32,
    pub mil_exp: i32,
    pub gold: i32,
}

impl PlayerVitals {
    pub const fn new() -> Self {
        Self {
            hp: 0,
            mana: 0,
            rage: 0,
            endurance: 0,
            lifeshield: 0,
            experience: 0,
            experience_used: 0,
            mil_exp: 0,
            gold: 0,
        }
    }
}

/// Active container / shop inventory state.
#[derive(Copy, Clone)]
pub struct ContainerState {
    pub kind: i32,
    pub name: [u8; 80],
    pub cnt: i32,
    pub items: [i32; CONTAINERSIZE],
    pub price: [i32; CONTAINERSIZE],
    pub itemprice: [i32; CONTAINERSIZE],
    pub cprice: i32,
}

impl ContainerState {
    pub const fn new() -> Self {
        Self {
            kind: 0,
            name: [0; 80],
            cnt: 0,
            items: [0; CONTAINERSIZE],
            price: [0; CONTAINERSIZE],
            itemprice: [0; CONTAINERSIZE],
            cprice: 0,
        }
    }
}

/// Currently inspected character/item state (`show_look` panel).
#[derive(Copy, Clone)]
pub struct LookState {
    pub inv: [i32; 12],
    pub sprite: i32,
    pub c1: i32,
    pub c2: i32,
    pub c3: i32,
    pub name: [u8; 80],
    pub desc: [u8; 1024],
}

impl LookState {
    pub const fn new() -> Self {
        Self { inv: [0; 12], sprite: 0, c1: 0, c2: 0, c3: 0, name: [0; 80], desc: [0; 1024] }
    }
}

thread_local! {
    static VITALS: RefCell<PlayerVitals> = const { RefCell::new(PlayerVitals::new()) };
    pub static CON: RefCell<ContainerState> = const { RefCell::new(ContainerState::new()) };
    pub static LOOK: RefCell<LookState> = const { RefCell::new(LookState::new()) };
}

#[inline]
pub fn vitals() -> PlayerVitals {
    VITALS.with_borrow(|v| *v)
}

#[inline]
pub fn with_vitals<R>(f: impl FnOnce(&mut PlayerVitals) -> R) -> R {
    VITALS.with_borrow_mut(f)
}

// -------------------------------------------------------------------------
// Internal Rust TCP & zlib state
// -------------------------------------------------------------------------

struct NetState {
    stream: Option<TcpStream>,
    connect_rx: Option<Receiver<io::Result<TcpStream>>>,
    channel: Option<EncryptedChannel>,
    enc_outbuf: Vec<u8>,
    decompress: Option<Decompress>,
    sock_msg: [u8; 8],
}

static NET_LOCK: Mutex<NetState> = Mutex::new(NetState {
    stream: None,
    connect_rx: None,
    channel: None,
    enc_outbuf: Vec::new(),
    decompress: None,
    sock_msg: [0; 8],
});

#[inline]
fn unix_now() -> i32 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i32).unwrap_or(0)
}

#[inline]
fn u32_to_ipv4(ip: u32) -> Ipv4Addr {
    Ipv4Addr::new(
        ((ip >> 24) & 0xFF) as u8,
        ((ip >> 16) & 0xFF) as u8,
        ((ip >> 8) & 0xFF) as u8,
        (ip & 0xFF) as u8,
    )
}

#[inline]
fn ipv4_to_nbo_u32(addr: SocketAddr) -> u32 {
    match addr {
        SocketAddr::V4(v4) => u32::from_ne_bytes(v4.ip().octets()),
        _ => 0,
    }
}

#[inline]
fn cstr_slice_len(buf: &[u8]) -> usize {
    buf.iter().position(|&b| b == 0).unwrap_or(buf.len())
}

// -------------------------------------------------------------------------
// Cross-platform client unique-id persistence (`unique.dat`)
// -------------------------------------------------------------------------

const UNIQUE_FILE: &str = "unique.dat";
const UNIQUE_XOR: u32 = 0xFE2A_BC82;
const UNIQUE_SUM_XOR: u32 = 0x3E5F_BA04;

pub(crate) fn encode_unique(unique: u32) -> [u8; 8] {
    let obf = unique ^ UNIQUE_XOR;
    let sum = obf ^ UNIQUE_SUM_XOR;
    let mut buf = [0u8; 8];
    buf[..4].copy_from_slice(&obf.to_le_bytes());
    buf[4..].copy_from_slice(&sum.to_le_bytes());
    buf
}

pub(crate) fn decode_unique(buf: &[u8]) -> Option<u32> {
    if buf.len() != 8 {
        return None;
    }
    let obf = u32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]);
    let sum = u32::from_le_bytes([buf[4], buf[5], buf[6], buf[7]]);
    if (obf ^ UNIQUE_SUM_XOR) != sum {
        return None;
    }
    Some(obf ^ UNIQUE_XOR)
}

pub(crate) fn save_unique_to(path: &std::path::Path, unique: u32) -> std::io::Result<()> {
    std::fs::write(path, encode_unique(unique))
}

pub(crate) fn load_unique_from(path: &std::path::Path) -> u32 {
    std::fs::read(path).ok().and_then(|buf| decode_unique(&buf)).unwrap_or(0)
}

fn save_unique() {
    let unique = NET.with_borrow(|n| n.unique);
    let _ = save_unique_to(std::path::Path::new(UNIQUE_FILE), unique);
    NET.with_borrow_mut(|n| n.usum = (unique ^ UNIQUE_XOR) ^ UNIQUE_SUM_XOR);
}

fn load_unique() {
    let val = load_unique_from(std::path::Path::new(UNIQUE_FILE));
    NET.with_borrow_mut(|n| {
        if val == 0 {
            n.unique = 0;
            n.usum = 0;
        } else {
            n.unique = val;
            n.usum = (val ^ UNIQUE_XOR) ^ UNIQUE_SUM_XOR;
        }
    });
}

pub fn sv_unique(buf: &[u8]) -> Option<usize> {
    let b = buf.get(1..5)?;
    let val = u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
    let changed = NET.with_borrow_mut(|n| {
        if n.unique != val {
            n.unique = val;
            true
        } else {
            false
        }
    });
    if changed {
        save_unique();
    }
    Some(5)
}

// -------------------------------------------------------------------------
// State reset (`bzero_client`) and session close (`close_client`)
// -------------------------------------------------------------------------

pub fn bzero_client(part: i32) {
    if part == 0 {
        SYNC.with_borrow_mut(|s| {
            s.lasttick = 0;
            s.lastticksize = 0;
            for q in &mut s.queue {
                q.buf.fill(0);
                q.size = 0;
            }
            s.q_in = 0;
            s.q_out = 0;
            s.q_size = 0;
            s.server_cycles = 0;
            s.ticksize = 0;
            s.tickrate = 24;
        });
        if let Ok(mut st) = NET_LOCK.lock() {
            st.decompress = None;
            st.enc_outbuf.clear();
        }
        NET.with_borrow_mut(|n| {
            n.zsinit = 0;
            n.inused = 0;
            n.indone = 0;
            n.login_done = 0;
            n.sock_done = 0;
            n.inbuf.fill(0);
            n.outused = 0;
            n.outbuf.fill(0);
        });
    }

    if part == 1 {
        with_player_state(|p| {
            p.act = 0;
            p.actx = 0;
            p.acty = 0;
            p.cflags = 0;
            p.csprite = 0;
            p.originx = 0;
            p.originy = 0;
            p.pspeed = 0;
            p.pcombat = 0;
            p.display_gfx = 0;
            p.display_time = 0;
        });
        WORLD.with_borrow_mut(|w| {
            w.map.fill(ZERO_MAP);
            w.map2.fill(ZERO_MAP);
            w.value = [[0; V_MAX]; 2];
            w.item.fill(0);
            w.item_flags.fill(0);
            w.player.fill(ZERO_PLAYER);
            w.ceffect.fill(CCeffectSlot { words: [0; 8] });
            w.ueffect.fill(0);
            w.quest.fill(CQuest { bits: 0 });
            w.shrine = CShrinePpd { used: [0; MAXSHRINE / 32], continuity: 0 };
            for row in &mut w.pent_str {
                row[0] = 0;
            }
            w.may_teleport.fill(0);
        });
        crate::questlog::reset();
        with_vitals(|v| {
            v.hp = 0;
            v.mana = 0;
            v.endurance = 0;
            v.lifeshield = 0;
            v.experience = 0;
            v.experience_used = 0;
            v.mil_exp = 0;
            v.gold = 0;
            v.rage = 0;
        });
        CON.with_borrow_mut(|c| {
            c.cnt = 0;
            c.kind = 0;
            c.name.fill(0);
            c.items.fill(0);
            c.price.fill(0);
            c.itemprice.fill(0);
            c.cprice = 0;
        });
        LOOK.with_borrow_mut(|l| {
            l.inv.fill(0);
            l.sprite = 0;
            l.c1 = 0;
            l.c2 = 0;
            l.c3 = 0;
            l.name.fill(0);
            l.desc.fill(0);
        });
        crate::gui::popups::POPUP_STATE.with_borrow_mut(|pop| {
            pop.teleporter = 0;
            pop.clan_offset = 0;
            pop.show_tutor = 0;
            pop.tutor_text.fill(0);
            pop.show_color = 0;
        });
        crate::game::display_list::TARGET_LOCK.set(crate::game::display_list::TargetLock::new());
        crate::gui::state::with_sel(|s| {
            s.capbut = -1;
            s.takegold = 0;
        });
        with_gui_panel(|p| {
            p.show_look = 0;
            p.display_help = 0;
            p.display_quest = 0;
            p.invoff = 0;
            p.conoff = 0;
            p.skloff = 0;
            p.update_skltab = 1;
        });
        crate::gui::cmd::CMD_STATE.with_borrow_mut(|c| {
            c.cmdline.fill(0);
            for row in &mut c.rem_buf {
                row.fill(0);
            }
            c.rem_in = 0;
            c.rem_out = 0;
        });
        crate::display::text::dd_clear_text();
        crate::hd_reset_session();
    }
}

pub fn close_client() -> i32 {
    if let Ok(mut st) = NET_LOCK.lock() {
        st.stream = None;
        st.connect_rx = None;
        st.channel = None;
        st.enc_outbuf.clear();
        st.decompress = None;
    }
    NET.with_borrow_mut(|n| {
        n.sock = -1;
        n.zsinit = 0;
        n.sockstate = 0;
        n.socktime = 0;
    });
    bzero_client(0);
    bzero_client(1);
    0
}

fn build_login_info(stream: &TcpStream) -> [u8; 12] {
    let mut buf = [0u8; 12];
    let local_ip = stream.local_addr().map(ipv4_to_nbo_u32).unwrap_or(0);
    let peer_ip = stream.peer_addr().map(ipv4_to_nbo_u32).unwrap_or(0);
    load_unique();
    let u = NET.with_borrow(|n| n.unique);

    buf[0..4].copy_from_slice(&local_ip.to_ne_bytes());
    buf[4..8].copy_from_slice(&peer_ip.to_ne_bytes());
    buf[8..12].copy_from_slice(&u.to_le_bytes());
    buf
}

// -------------------------------------------------------------------------
// Non-blocking polling state machine (`poll_network`)
// -------------------------------------------------------------------------

pub fn poll_network() -> i32 {
    let (sockstate, kicked_out, socktime) =
        NET.with_borrow(|n| (n.sockstate, n.kicked_out, n.socktime));
    if sockstate < 0 {
        return -1;
    }

    // State 0: create socket and connect
    if sockstate == 0 && kicked_out == 0 {
        if crate::util::ticks_ms() < socktime {
            return 0;
        }

        if let Ok(mut st) = NET_LOCK.lock() {
            st.stream = None;
            st.connect_rx = None;
            st.channel = None;
            st.enc_outbuf.clear();
            st.decompress = None;
            st.sock_msg = [0; 8];
        }
        NET.with_borrow_mut(|n| {
            n.sock = -1;
            n.zsinit = 0;
            n.change_area = 0;
            n.kicked_out = 0;
        });

        bzero_client(0);

        let (target_ip, port, sock_server, sock_port, sock_user) = NET.with_borrow_mut(|n| {
            if n.socktimeout == 0 {
                n.socktimeout = unix_now();
            }
            (n.target_server as u32, n.target_port as u16, n.sock_server, n.sock_port, n.sock_user)
        });

        let connect_addr = if sock_server != 0 {
            let ip = u32_to_ipv4(sock_server);
            let user_len = cstr_slice_len(&sock_user);
            let user_str = std::str::from_utf8(&sock_user[..user_len]).unwrap_or("astonia");
            let msg = format!(
                "trying sock server at {}:{} as {}. will connect to {}:{}\0",
                ip,
                sock_port,
                user_str,
                u32_to_ipv4(target_ip),
                port
            );
            crate::log::note_str(&msg);
            SocketAddr::V4(SocketAddrV4::new(ip, sock_port))
        } else {
            let ip = u32_to_ipv4(target_ip);
            let msg = format!("trying {ip}\0");
            crate::log::note_str(&msg);
            SocketAddr::V4(SocketAddrV4::new(ip, port))
        };

        // Spawn background TCP connect so the winit UI/render thread never blocks on network I/O.
        let (tx, rx) = mpsc::channel();
        if thread::Builder::new()
            .name("tcp-connect".into())
            .spawn(move || {
                let res = TcpStream::connect_timeout(&connect_addr, Duration::from_millis(750));
                let _ = tx.send(res);
            })
            .is_ok()
        {
            if let Ok(mut st) = NET_LOCK.lock() {
                st.connect_rx = Some(rx);
            }
            NET.with_borrow_mut(|n| n.sockstate = 1);
            return 0;
        }
        NET.with_borrow_mut(|n| {
            n.sockstate = 0;
            n.socktime = crate::util::ticks_ms().wrapping_add(5000);
        });
        return -1;
    }

    // State 1: poll non-blocking background TCP connect completion
    if NET.with_borrow(|n| n.sockstate) == 1 {
        let poll = {
            let mut st = NET_LOCK.lock().unwrap();
            match st.connect_rx.as_ref().map(|rx| rx.try_recv()) {
                Some(Ok(res)) => {
                    st.connect_rx = None;
                    Some(res)
                }
                Some(Err(TryRecvError::Empty)) => return 0,
                Some(Err(TryRecvError::Disconnected)) | None => {
                    st.connect_rx = None;
                    Some(Err(io::Error::new(
                        ErrorKind::BrokenPipe,
                        "connect worker exited unexpectedly",
                    )))
                }
            }
        };
        match poll {
            Some(Ok(stream)) => {
                let _ = stream.set_nodelay(true);
                let _ = stream.set_nonblocking(true);
                if let Ok(mut st) = NET_LOCK.lock() {
                    st.stream = Some(stream);
                }
                NET.with_borrow_mut(|n| {
                    n.sock = 1;
                    n.sockstate = 2;
                });
            }
            Some(Err(e)) => {
                let msg = format!("connect failed ({e})\0");
                crate::log::note_str(&msg);
                NET.with_borrow_mut(|n| {
                    n.sockstate = 0;
                    n.socktime = crate::util::ticks_ms().wrapping_add(5000);
                });
                return -1;
            }
            None => return 0,
        }
    }

    // State 2: initialize zlib decompressor, run X25519+ChaCha20-Poly1305 handshake, and send encrypted login
    if NET.with_borrow(|n| n.sockstate) == 2 {
        let mut st = NET_LOCK.lock().unwrap();
        st.decompress = Some(Decompress::new(true));
        st.enc_outbuf.clear();
        NET.with_borrow_mut(|n| n.zsinit = 1);

        if let Some(stream) = st.stream.as_mut() {
            let (sock_server, target_port, target_server, sock_user) =
                NET.with_borrow(|n| (n.sock_server, n.target_port, n.target_server, n.sock_user));
            let _ = stream.set_nonblocking(false);
            let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
            let _ = stream.set_write_timeout(Some(Duration::from_secs(3)));

            if sock_server != 0 {
                let mut pkt = [0u8; 96];
                pkt[0] = 4;
                pkt[1] = 1;
                pkt[2..4].copy_from_slice(&(target_port as u16).to_be_bytes());
                pkt[4..8].copy_from_slice(&(target_server as u32).to_be_bytes());
                let ulen = cstr_slice_len(&sock_user).min(79);
                pkt[8..8 + ulen].copy_from_slice(&sock_user[..ulen]);
                pkt[8 + ulen] = 0;
                if stream.write_all(&pkt[..8 + ulen + 1]).is_err() {
                    NET.with_borrow_mut(|n| {
                        n.sockstate = 0;
                        n.socktime = crate::util::ticks_ms().wrapping_add(5000);
                    });
                    return -1;
                }
                let mut reply = [0u8; 8];
                if stream.read_exact(&mut reply).is_err() {
                    NET.with_borrow_mut(|n| {
                        n.sockstate = 0;
                        n.socktime = crate::util::ticks_ms().wrapping_add(5000);
                    });
                    return -1;
                }
                NET.with_borrow_mut(|n| n.sock_done = 8);
            }

            let mut chan = match EncryptedChannel::client_handshake_blocking(stream) {
                Ok(c) => c,
                Err(e) => {
                    let msg = format!("encrypted handshake failed ({e})\0");
                    crate::log::note_str(&msg);
                    NET.with_borrow_mut(|n| {
                        n.sockstate = 0;
                        n.socktime = crate::util::ticks_ms().wrapping_add(5000);
                    });
                    return -1;
                }
            };

            let (uname, pw) = {
                let ps = player_state();
                (ps.username, ps.password)
            };
            let vendor = APP.with_borrow(|app| app.vendor);
            let info = build_login_info(stream);
            let mut login_pkt = [0u8; 72];
            login_pkt[0..40].copy_from_slice(&uname);
            login_pkt[40..56].copy_from_slice(&pw);
            login_pkt[56..60].copy_from_slice(&(vendor as u32).to_le_bytes());
            login_pkt[60..72].copy_from_slice(&info);

            if let Err(e) = chan.write_frame_blocking(stream, &login_pkt) {
                let msg = format!("failed sending encrypted login ({e})\0");
                crate::log::note_str(&msg);
                NET.with_borrow_mut(|n| {
                    n.sockstate = 0;
                    n.socktime = crate::util::ticks_ms().wrapping_add(5000);
                });
                return -1;
            }
            let _ = stream.set_read_timeout(None);
            let _ = stream.set_write_timeout(None);
            let _ = stream.set_nonblocking(true);
            st.channel = Some(chan);
            NET.with_borrow_mut(|n| n.sockstate = 3);
        } else {
            let _ = crate::log_fail!("stream missing in sockstate 2");
            NET.with_borrow_mut(|n| n.sockstate = -5);
            return -1;
        }
    }

    // Wait for SOCKS4 reply if configured
    let (sock_server, sock_done) = NET.with_borrow(|n| (n.sock_server, n.sock_done));
    if sock_server != 0 && sock_done < 8 {
        let mut st = NET_LOCK.lock().unwrap();
        let NetState { stream, sock_msg, .. } = &mut *st;
        if let Some(stream) = stream.as_mut() {
            let done = sock_done.max(0) as usize;
            match stream.read(&mut sock_msg[done..8]) {
                Ok(0) => {
                    crate::log_addline!("connection lost during read (EOF)\n");
                    NET.with_borrow_mut(|n| {
                        n.sockstate = 0;
                        n.socktimeout = unix_now();
                    });
                    return -1;
                }
                Ok(nbytes) => {
                    NET.with_borrow_mut(|n| n.sock_done += nbytes as i32);
                    return 0;
                }
                Err(e) if e.kind() == ErrorKind::WouldBlock => return 0,
                Err(e) => {
                    let msg = format!("connection lost during read ({e})\n\0");
                    crate::log::addline_str(&msg);
                    NET.with_borrow_mut(|n| {
                        n.sockstate = 0;
                        n.socktimeout = unix_now();
                    });
                    return -1;
                }
            }
        }
        return 0;
    }

    let (change_area, kicked_out, sockstate, login_done) =
        NET.with_borrow(|n| (n.change_area, n.kicked_out, n.sockstate, n.login_done));
    if change_area != 0 {
        NET.with_borrow_mut(|n| {
            n.sockstate = 0;
            n.socktimeout = unix_now();
        });
        return 0;
    }

    if kicked_out != 0 {
        NET.with_borrow_mut(|n| n.sockstate = -6);
        close_client();
        return -1;
    }

    if sockstate == 3 && login_done != 0 {
        NET.with_borrow_mut(|n| n.sockstate = 4);
    }

    let mut st = NET_LOCK.lock().unwrap();
    let NetState { stream, channel, enc_outbuf, .. } = &mut *st;
    let (Some(stream), Some(chan)) = (stream.as_mut(), channel.as_mut()) else {
        return 0;
    };

    // Encrypt and flush outgoing buffer when fully logged in
    let (outused, sockstate) = NET.with_borrow(|n| (n.outused, n.sockstate));
    if outused > 0 && sockstate == 4 {
        let used = outused as usize;
        let enc_res = NET.with_borrow(|n| chan.encrypt_frame(&n.outbuf[..used]));
        match enc_res {
            Ok(frame) => {
                enc_outbuf.extend_from_slice(&frame);
                NET.with_borrow_mut(|n| n.outused = 0);
            }
            Err(e) => {
                let msg = format!("encryption error ({e})\n\0");
                crate::log::addline_str(&msg);
                NET.with_borrow_mut(|n| {
                    n.sockstate = 0;
                    n.socktimeout = unix_now();
                });
                return -1;
            }
        }
    }
    if !enc_outbuf.is_empty() {
        match stream.write(enc_outbuf) {
            Ok(0) => {
                crate::log_addline!("connection lost during write (EOF)\n");
                NET.with_borrow_mut(|n| {
                    n.sockstate = 0;
                    n.socktimeout = unix_now();
                });
                return -1;
            }
            Ok(written) => {
                enc_outbuf.drain(..written);
                NET.with_borrow_mut(|n| n.sent_bytes += written as i32);
            }
            Err(e) if e.kind() == ErrorKind::WouldBlock => {}
            Err(e) => {
                let msg = format!("connection lost during write ({e})\n\0");
                crate::log::addline_str(&msg);
                NET.with_borrow_mut(|n| {
                    n.sockstate = 0;
                    n.socktimeout = unix_now();
                });
                return -1;
            }
        }
    }

    // Receive encrypted incoming bytes and decrypt frames into `inbuf`
    let mut raw_tmp = [0u8; 8192];
    let mut got_bytes = false;
    let mut read_closed: Option<String> = None;
    loop {
        match stream.read(&mut raw_tmp) {
            Ok(0) => {
                read_closed = Some("connection lost during read (EOF)".into());
                break;
            }
            Ok(nread) => {
                got_bytes = true;
                NET.with_borrow_mut(|n| n.rec_bytes += nread as i32);
                if chan.push_ciphertext(&raw_tmp[..nread]).is_err() {
                    crate::log_addline!("encrypted receive buffer overflow\n");
                    NET.with_borrow_mut(|n| n.kicked_out = 1);
                    return -1;
                }
            }
            Err(e) if e.kind() == ErrorKind::WouldBlock => break,
            Err(e) => {
                read_closed = Some(format!("connection lost during read ({e})"));
                break;
            }
        }
    }
    loop {
        match chan.next_plaintext() {
            Ok(Some(pt)) => {
                let overflow = NET.with_borrow_mut(|n| {
                    let used = n.inused.max(0) as usize;
                    if used + pt.len() > MAX_INBUF {
                        return true;
                    }
                    n.inbuf[used..used + pt.len()].copy_from_slice(&pt);
                    n.inused = (used + pt.len()) as i32;
                    false
                });
                if overflow {
                    crate::log_addline!("incoming packet buffer overflow\n");
                    NET.with_borrow_mut(|n| n.kicked_out = 1);
                    return -1;
                }
            }
            Ok(None) => break,
            Err(e) => {
                let msg = format!("encrypted frame authentication failed ({e})\n\0");
                crate::log::addline_str(&msg);
                NET.with_borrow_mut(|n| n.kicked_out = 1);
                return -1;
            }
        }
    }
    if !got_bytes {
        if let Some(reason) = read_closed {
            let msg = format!("{reason}\n\0");
            crate::log::addline_str(&msg);
            NET.with_borrow_mut(|n| {
                n.sockstate = 0;
                n.socktime = crate::util::ticks_ms().wrapping_add(3000);
                n.socktimeout = unix_now();
            });
            return -1;
        }
        return 0;
    }

    // Count complete ticks currently buffered in `inbuf` (even if the server closed right after
    // sending `SV_EXIT`, so `do_tick()` processes the exit reason before closing).
    NET.with_borrow(|n| {
        let total = n.inused as usize;
        SYNC.with_borrow_mut(|s| {
            loop {
                let cur = s.lastticksize as usize;
                if total > cur && (n.inbuf[cur] & 0x40) != 0 {
                    s.lastticksize += 1 + (n.inbuf[cur] & 0x3F) as i32;
                } else if total >= cur + 2 {
                    let hdr = u16::from_be_bytes([n.inbuf[cur], n.inbuf[cur + 1]]);
                    s.lastticksize += 2 + (hdr & 0x3FFF) as i32;
                } else {
                    break;
                }
                s.lasttick += 1;
            }
        });
    });

    0
}

// -------------------------------------------------------------------------
// Tick framing & zlib decompression (`next_tick`)
// -------------------------------------------------------------------------

pub fn next_tick() -> i32 {
    if SYNC.with_borrow(|s| s.q_size == Q_SIZE as i32) {
        return 0;
    }

    let (total, hdr_len, pkt_len, compressed) = NET.with_borrow(|n| {
        let total = n.inused.max(0) as usize;
        let (hdr_len, pkt_len) = if total >= 1 && (n.inbuf[0] & 0x40) != 0 {
            (1usize, 1usize + (n.inbuf[0] & 0x3F) as usize)
        } else if total >= 2 && (n.inbuf[0] & 0x40) == 0 {
            let hdr = u16::from_be_bytes([n.inbuf[0], n.inbuf[1]]);
            (2usize, 2usize + (hdr & 0x3FFF) as usize)
        } else {
            return (total, 0, 0, false);
        };
        (total, hdr_len, pkt_len, (n.inbuf[0] & 0x80) != 0)
    });

    if hdr_len == 0 || total < pkt_len {
        return 0;
    }
    NET.with_borrow_mut(|n| n.indone = hdr_len as i32);

    let qidx = SYNC.with_borrow(|s| (s.q_in.max(0) as usize) % Q_SIZE);
    let decoded_size = NET.with_borrow(|n| {
        let payload = &n.inbuf[hdr_len..pkt_len];
        SYNC.with_borrow_mut(|s| {
            let out_buf = &mut s.queue[qidx].buf;
            if compressed {
                let mut st = NET_LOCK.lock().unwrap();
                let Some(dec) = st.decompress.as_mut() else {
                    eprintln!("Compression error: decompressor not initialized");
                    APP.with_borrow_mut(|app| app.quit = 1);
                    return None;
                };
                let before_in = dec.total_in();
                let before_out = dec.total_out();
                match dec.decompress(payload, out_buf, FlushDecompress::Sync) {
                    Ok(Status::Ok) | Ok(Status::BufError) | Ok(Status::StreamEnd) => {
                        let consumed = (dec.total_in() - before_in) as usize;
                        let produced = (dec.total_out() - before_out) as usize;
                        if consumed != payload.len() {
                            eprintln!("HELP ({})", payload.len() - consumed);
                            return None;
                        }
                        Some(produced)
                    }
                    Err(e) => {
                        eprintln!("Compression error: {e}");
                        APP.with_borrow_mut(|app| app.quit = 1);
                        None
                    }
                }
            } else {
                out_buf[..payload.len()].copy_from_slice(payload);
                Some(payload.len())
            }
        })
    });

    let Some(decoded_size) = decoded_size else {
        return 0;
    };
    SYNC.with_borrow_mut(|s| s.queue[qidx].size = decoded_size as i32);

    WORLD.with_borrow_mut(|w| auto_tick(&mut w.map2));
    SYNC.with_borrow(|s| {
        let slot = &s.queue[qidx];
        let n = (slot.size.max(0) as usize).min(slot.buf.len());
        prefetch(&slot.buf[..n]);
    });

    SYNC.with_borrow_mut(|s| {
        s.q_in = ((qidx + 1) % Q_SIZE) as i32;
        s.q_size += 1;
        s.lasttick -= 1;
        s.lastticksize -= pkt_len as i32;
    });

    let rem = total.saturating_sub(pkt_len);
    NET.with_borrow_mut(|n| {
        if rem > 0 {
            n.inbuf.copy_within(pkt_len..total, 0);
        }
        n.inused = rem as i32;
    });

    1
}

#[cfg(test)]
#[path = "unique_tests.rs"]
mod tests;
