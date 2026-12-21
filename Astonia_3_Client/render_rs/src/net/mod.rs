//! Client network session, framing, zlib decompression, registry unique-id persistence,
//! and shared client globals.
//! Replaces the remaining OS/Winsock/zlib code in `Astonia_3_Client/moac/client.c`.

pub mod protocol;
pub mod server_dispatch;
pub mod server_effects;
pub mod server_map;
pub mod server_state;


use crate::gui::state::{GUI_PANEL};
use crate::app::{APP};
use std::ffi::c_char;
use std::io::{ErrorKind, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, TcpStream};
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use flate2::{Decompress, FlushDecompress, Status};
#[cfg(windows)]
use windows_sys::Win32::Foundation::ERROR_SUCCESS;
#[cfg(windows)]
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyA, RegQueryValueExA, RegSetValueExA, HKEY, HKEY_CURRENT_USER,
    REG_DWORD,
};

use crate::net::protocol::decrypt;
use crate::questlog::{CQuest, CShrinePpd};
use crate::skill::V_MAX;
use crate::net::server_dispatch::{prefetch, CQueueSlot};
use crate::net::server_effects::{CCeffectSlot, CPlayer};
use crate::net::server_map::{auto_tick, CMap};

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

const ZERO_COMPLEX: crate::net::server_map::CComplexSprite = crate::net::server_map::CComplexSprite {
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
};

// -------------------------------------------------------------------------
// Exported client globals (ABI-identical to original `client.c`)
// -------------------------------------------------------------------------

/// Local player identity, action state, camera origin, and display flags.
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

pub static mut PLAYER_STATE: PlayerState = PlayerState::new();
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
    pub inbuf: [u8; MAX_INBUF],
    pub outused: i32,
    pub outbuf: [u8; MAX_OUTBUF],
}

impl NetConn {
    pub const fn new() -> Self {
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
            inbuf: [0; MAX_INBUF],
            outused: 0,
            outbuf: [0; MAX_OUTBUF],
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
    pub queue: [CQueueSlot; Q_SIZE],
    pub q_in: i32,
    pub q_out: i32,
    pub q_size: i32,
    pub server_cycles: i32,
    pub ticksize: i32,
}

impl TickSync {
    pub const fn new() -> Self {
        Self {
            tick: 0,
            mirror: 0,
            newmirror: 0,
            lasttick: 0,
            lastticksize: 0,
            realtime: 0,
            queue: [const {
                CQueueSlot {
                    buf: [0; 131_072],
                    size: 0,
                }
            }; Q_SIZE],
            q_in: 0,
            q_out: 0,
            q_size: 0,
            server_cycles: 0,
            ticksize: 0,
        }
    }
}

pub static mut NET: NetConn = NetConn::new();
pub static mut SYNC: TickSync = TickSync::new();



/// World tile grids, character/effect tables, inventory, skills, and quests.
pub struct WorldState {
    pub map: [CMap; MAP_CELLS],
    pub map2: [CMap; MAP_CELLS],
    pub value: [[i32; V_MAX]; 2],
    pub item: [i32; INVENTORYSIZE],
    pub item_flags: [i32; INVENTORYSIZE],
    pub player: [CPlayer; MAXCHARS],
    pub ceffect: [CCeffectSlot; MAXEF],
    pub ueffect: [u8; MAXEF],
    pub pent_str: [[u8; 80]; 7],
    pub may_teleport: [i32; 64 + 32],
    pub quest: [CQuest; MAXQUEST],
    pub shrine: CShrinePpd,
}

impl WorldState {
    pub const fn new() -> Self {
        Self {
            map: [ZERO_MAP; MAP_CELLS],
            map2: [ZERO_MAP; MAP_CELLS],
            value: [[0; V_MAX]; 2],
            item: [0; INVENTORYSIZE],
            item_flags: [0; INVENTORYSIZE],
            player: [ZERO_PLAYER; MAXCHARS],
            ceffect: [CCeffectSlot { words: [0; 8] }; MAXEF],
            ueffect: [0; MAXEF],
            pent_str: [[0; 80]; 7],
            may_teleport: [0; 64 + 32],
            quest: [CQuest { bits: 0 }; MAXQUEST],
            shrine: CShrinePpd {
                used: [0; MAXSHRINE / 32],
                continuity: 0,
            },
        }
    }
}

pub static mut WORLD: WorldState = WorldState::new();

/// Local player vitals, experience, and gold.
#[derive(Copy, Clone)]
pub struct PlayerVitals {
    pub hp: i32, pub mana: i32, pub rage: i32, pub endurance: i32, pub lifeshield: i32,
    pub experience: i32, pub experience_used: i32, pub mil_exp: i32, pub gold: i32,
}

impl PlayerVitals {
    pub const fn new() -> Self {
        Self {
            hp: 0, mana: 0, rage: 0, endurance: 0, lifeshield: 0,
            experience: 0, experience_used: 0, mil_exp: 0, gold: 0,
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
            kind: 0, name: [0; 80], cnt: 0,
            items: [0; CONTAINERSIZE], price: [0; CONTAINERSIZE], itemprice: [0; CONTAINERSIZE],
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
        Self {
            inv: [0; 12], sprite: 0, c1: 0, c2: 0, c3: 0,
            name: [0; 80], desc: [0; 1024],
        }
    }
}

pub static mut VITALS: PlayerVitals = PlayerVitals::new();
pub static mut CON: ContainerState = ContainerState::new();
pub static mut LOOK: LookState = LookState::new();








// -------------------------------------------------------------------------
// Internal Rust TCP & zlib state
// -------------------------------------------------------------------------

struct NetState {
    stream: Option<TcpStream>,
    decompress: Option<Decompress>,
    sock_msg: [u8; 8],
}

static NET_LOCK: Mutex<NetState> = Mutex::new(NetState {
    stream: None,
    decompress: None,
    sock_msg: [0; 8],
});

#[inline]
fn unix_now() -> i32 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i32)
        .unwrap_or(0)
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
// Registry persistence (`save_unique`, `load_unique`, `sv_unique`)
// -------------------------------------------------------------------------

#[cfg(not(windows))]
fn save_unique() {
    unsafe {
        NET.unique ^= 0xFE2A_BC82;
        NET.usum = NET.unique ^ 0x3E5F_BA04;
        let mut buf = [0u8; 8];
        buf[..4].copy_from_slice(&NET.unique.to_le_bytes());
        buf[4..].copy_from_slice(&NET.usum.to_le_bytes());
        let _ = std::fs::write("unique.dat", buf);
    }
}

#[cfg(not(windows))]
fn load_unique() {
    unsafe {
        if let Ok(buf) = std::fs::read("unique.dat") {
            if buf.len() == 8 {
                NET.unique = u32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]);
                NET.usum = u32::from_le_bytes([buf[4], buf[5], buf[6], buf[7]]);
            }
        }
        if (NET.unique ^ 0x3E5F_BA04) != NET.usum {
            NET.unique = 0;
            NET.usum = 0;
        } else {
            NET.unique ^= 0xFE2A_BC82;
        }
    }
}

#[cfg(windows)]
fn save_unique() {
    unsafe {
        let mut hk: HKEY = std::ptr::null_mut();
        if RegCreateKeyA(
            HKEY_CURRENT_USER,
            b"Software\\Microsoft\\Notepad\0".as_ptr(),
            &mut hk,
        ) != ERROR_SUCCESS
        {
            return;
        }
        NET.unique ^= 0xFE2A_BC82;
        NET.usum = NET.unique ^ 0x3E5F_BA04;
        RegSetValueExA(
            hk,
            b"fInput1\0".as_ptr(),
            0,
            REG_DWORD,
            &raw const NET.unique as *const u8,
            4,
        );
        RegSetValueExA(
            hk,
            b"fInput2\0".as_ptr(),
            0,
            REG_DWORD,
            &raw const NET.usum as *const u8,
            4,
        );
        RegCloseKey(hk);
    }
}

#[cfg(windows)]
fn load_unique() {
    unsafe {
        let mut hk: HKEY = std::ptr::null_mut();
        if RegCreateKeyA(
            HKEY_CURRENT_USER,
            b"Software\\Microsoft\\Notepad\0".as_ptr(),
            &mut hk,
        ) != ERROR_SUCCESS
        {
            return;
        }
        let mut size: u32 = 4;
        let mut ty: u32 = 0;
        RegQueryValueExA(
            hk,
            b"fInput1\0".as_ptr(),
            std::ptr::null(),
            &mut ty,
            &raw mut NET.unique as *mut u8,
            &mut size,
        );
        size = 4;
        RegQueryValueExA(
            hk,
            b"fInput2\0".as_ptr(),
            std::ptr::null(),
            &mut ty,
            &raw mut NET.usum as *mut u8,
            &mut size,
        );
        RegCloseKey(hk);

        if (NET.unique ^ 0x3E5F_BA04) != NET.usum {
            NET.unique = 0;
            NET.usum = 0;
        } else {
            NET.unique ^= 0xFE2A_BC82;
        }
    }
}

pub fn sv_unique(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe {
        let val = u32::from_le_bytes([*buf.add(1), *buf.add(2), *buf.add(3), *buf.add(4)]);
        if NET.unique != val {
            NET.unique = val;
            save_unique();
        }
    }
}

// -------------------------------------------------------------------------
// State reset (`bzero_client`) and session close (`close_client`)
// -------------------------------------------------------------------------

pub fn bzero_client(part: i32) {
    unsafe {
        if part == 0 {
            SYNC.lasttick = 0;
            SYNC.lastticksize = 0;

            for s in (&mut (*(&raw mut SYNC.queue))).iter_mut() { s.buf.fill(0); s.size = 0; }
            SYNC.q_in = 0;
            SYNC.q_out = 0;
            SYNC.q_size = 0;

            SYNC.server_cycles = 0;
            NET.zsinit = 0;
            if let Ok(mut st) = NET_LOCK.lock() {
                st.decompress = None;
            }

            SYNC.ticksize = 0;
            NET.inused = 0;
            NET.indone = 0;
            NET.login_done = 0;
            NET.sock_done = 0;
            (&mut (*(&raw mut NET.inbuf))).fill(0);

            NET.outused = 0;
            (&mut (*(&raw mut NET.outbuf))).fill(0);
        }

        if part == 1 {
            PLAYER_STATE.act = 0;
            PLAYER_STATE.actx = 0;
            PLAYER_STATE.acty = 0;

            PLAYER_STATE.cflags = 0;
            PLAYER_STATE.csprite = 0;

            PLAYER_STATE.originx = 0;
            PLAYER_STATE.originy = 0;
            (&mut (*(&raw mut WORLD.map))).fill(ZERO_MAP);
            (&mut (*(&raw mut WORLD.map2))).fill(ZERO_MAP);

            WORLD.value = [[0; V_MAX]; 2];
            (&mut (*(&raw mut WORLD.item))).fill(0);
            (&mut (*(&raw mut WORLD.item_flags))).fill(0);
            VITALS.hp = 0;
            VITALS.mana = 0;
            VITALS.endurance = 0;
            VITALS.lifeshield = 0;
            VITALS.experience = 0;
            VITALS.experience_used = 0;
            VITALS.mil_exp = 0;
            VITALS.gold = 0;

            (&mut (*(&raw mut WORLD.player))).fill(ZERO_PLAYER);
            (&mut (*(&raw mut WORLD.ceffect))).fill(CCeffectSlot { words: [0; 8] });
            (&mut (*(&raw mut WORLD.ueffect))).fill(0);

            CON.cnt = 0;
            (&mut (*(&raw mut CON.items))).fill(0);
            (&mut (*(&raw mut CON.price))).fill(0);
            (&mut (*(&raw mut CON.itemprice))).fill(0);
            CON.cprice = 0;

            (&mut (*(&raw mut LOOK.inv))).fill(0);
            GUI_PANEL.show_look = 0;

            PLAYER_STATE.pspeed = 0;
            PLAYER_STATE.pcombat = 0;
            for i in 0..7 {
                WORLD.pent_str[i][0] = 0;
            }
            (&mut (*(&raw mut WORLD.may_teleport))).fill(0);
        }
    }
}

pub fn close_client() -> i32 {
    if let Ok(mut st) = NET_LOCK.lock() {
        st.stream = None;
        st.decompress = None;
    }
    unsafe {
        NET.sock = -1;
        NET.zsinit = 0;
        NET.sockstate = 0;
        NET.socktime = 0;
    }
    bzero_client(0);
    bzero_client(1);
    0
}

fn send_login_info(stream: &mut TcpStream) {
    let mut buf = [0u8; 12];
    let local_ip = stream.local_addr().map(ipv4_to_nbo_u32).unwrap_or(0);
    let peer_ip = stream.peer_addr().map(ipv4_to_nbo_u32).unwrap_or(0);
    load_unique();
    let u = unsafe { NET.unique };

    buf[0..4].copy_from_slice(&local_ip.to_ne_bytes());
    buf[4..8].copy_from_slice(&peer_ip.to_ne_bytes());
    buf[8..12].copy_from_slice(&u.to_le_bytes());
    let _ = stream.write_all(&buf);
}

// -------------------------------------------------------------------------
// Non-blocking polling state machine (`poll_network`)
// -------------------------------------------------------------------------

pub fn poll_network() -> i32 {
    unsafe {
        if NET.sockstate < 0 {
            return -1;
        }

        // State 0: create socket and connect
        if NET.sockstate == 0 && NET.kicked_out == 0 {
            if crate::util::ticks_ms() < NET.socktime {
                return 0;
            }

            if let Ok(mut st) = NET_LOCK.lock() {
                st.stream = None;
                st.decompress = None;
                st.sock_msg = [0; 8];
            }
            NET.sock = -1;
            NET.zsinit = 0;
            NET.change_area = 0;
            NET.kicked_out = 0;

            bzero_client(0);

            if NET.socktimeout == 0 {
                NET.socktimeout = unix_now();
            }

            let target_ip = NET.target_server as u32;
            let port = NET.target_port as u16;
            let connect_addr = if NET.sock_server != 0 {
                let ip = u32_to_ipv4(NET.sock_server);
                let sp = NET.sock_port;
                let user_slice = &*(&raw const NET.sock_user);
                let user_len = cstr_slice_len(user_slice);
                let user_str = std::str::from_utf8(&user_slice[..user_len]).unwrap_or("astonia");
                let msg = format!(
                    "trying NET.sock server at {}:{} as {}. will connect to {}:{}\0",
                    ip,
                    sp,
                    user_str,
                    u32_to_ipv4(target_ip),
                    port
                );
                crate::log::note_str(&msg);
                SocketAddr::V4(SocketAddrV4::new(ip, sp))
            } else {
                let ip = u32_to_ipv4(target_ip);
                let msg = format!("trying {}\0", ip);
                crate::log::note_str(&msg);
                SocketAddr::V4(SocketAddrV4::new(ip, port))
            };

            match TcpStream::connect_timeout(&connect_addr, Duration::from_millis(750)) {
                Ok(stream) => {
                    let _ = stream.set_nodelay(true);
                    let _ = stream.set_nonblocking(true);
                    if let Ok(mut st) = NET_LOCK.lock() {
                        st.stream = Some(stream);
                    }
                    NET.sock = 1;
                    NET.sockstate = 2;
                }
                Err(e) => {
                    let msg = format!("connect failed ({})\0", e);
                    crate::log::note_str(&msg);
                    NET.sockstate = 0;
                    NET.socktime = crate::util::ticks_ms().wrapping_add(5000);
                    return -1;
                }
            }
        }

        // State 2: initialize zlib decompressor and send login handshake
        if NET.sockstate == 2 {
            let mut st = NET_LOCK.lock().unwrap();
            st.decompress = Some(Decompress::new(true));
            NET.zsinit = 1;

            if let Some(stream) = st.stream.as_mut() {
                if NET.sock_server != 0 {
                    let mut pkt = [0u8; 96];
                    pkt[0] = 4;
                    pkt[1] = 1;
                    pkt[2..4].copy_from_slice(&(NET.target_port as u16).to_be_bytes());
                    pkt[4..8].copy_from_slice(&(NET.target_server as u32).to_be_bytes());
                    let u = &*(&raw const NET.sock_user);
                    let ulen = cstr_slice_len(u).min(79);
                    pkt[8..8 + ulen].copy_from_slice(&u[..ulen]);
                    pkt[8 + ulen] = 0;
                    let _ = stream.write_all(&pkt[..8 + ulen + 1]);
                }

                // Send username (40 bytes)
                let uname = *(&raw const PLAYER_STATE.username);
                let _ = stream.write_all(&uname);

                // Send obfuscated password (16 bytes)
                let mut pw = *(&raw const PLAYER_STATE.password);
                decrypt(uname.as_ptr() as *const c_char, pw.as_mut_ptr() as *mut c_char);
                let _ = stream.write_all(&pw);

                // Send vendor (4 bytes)
                let _ = stream.write_all(&(APP.vendor as u32).to_le_bytes());

                // Send client local/peer IP + unique ID (12 bytes)
                send_login_info(stream);
                NET.sockstate = 3;
            } else {
                let _ = crate::log_fail!("stream missing in NET.sockstate 2");
                NET.sockstate = -5;
                return -1;
            }
        }

        // Wait for SOCKS4 reply if configured
        if NET.sock_server != 0 && NET.sock_done < 8 {
            let mut st = NET_LOCK.lock().unwrap();
            let NetState { stream, sock_msg, .. } = &mut *st;
            if let Some(stream) = stream.as_mut() {
                let done = NET.sock_done.max(0) as usize;
                match stream.read(&mut sock_msg[done..8]) {
                    Ok(0) => {
                        crate::log_addline!("connection lost during read (EOF)\n");
                        NET.sockstate = 0;
                        NET.socktimeout = unix_now();
                        return -1;
                    }
                    Ok(n) => {
                        NET.sock_done += n as i32;
                        return 0;
                    }
                    Err(e) if e.kind() == ErrorKind::WouldBlock => return 0,
                    Err(e) => {
                        let msg = format!("connection lost during read ({})\n\0", e);
                        crate::log::addline_str(&msg);
                        NET.sockstate = 0;
                        NET.socktimeout = unix_now();
                        return -1;
                    }
                }
            }
            return 0;
        }

        if NET.change_area != 0 {
            NET.sockstate = 0;
            NET.socktimeout = unix_now();
            return 0;
        }

        if NET.kicked_out != 0 {
            NET.sockstate = -6;
            close_client();
            return -1;
        }

        if NET.sockstate == 3 && NET.login_done != 0 {
            NET.sockstate = 4;
        }

        let mut st = NET_LOCK.lock().unwrap();
        let Some(stream) = st.stream.as_mut() else {
            return 0;
        };

        // Send outgoing buffer when fully logged in
        if NET.outused > 0 && NET.sockstate == 4 {
            let used = NET.outused as usize;
            let out_slice = std::slice::from_raw_parts(&raw const NET.outbuf as *const u8, used);
            match stream.write(out_slice) {
                Ok(0) => {
                    crate::log_addline!("connection lost during write (EOF)\n");
                    NET.sockstate = 0;
                    NET.socktimeout = unix_now();
                    return -1;
                }
                Ok(n) => {
                    if n < used {
                        let dst = &raw mut NET.outbuf as *mut u8;
                        std::ptr::copy(dst.add(n), dst, used - n);
                    }
                    NET.outused = (used - n) as i32;
                    NET.sent_bytes += n as i32;
                }
                Err(e) if e.kind() == ErrorKind::WouldBlock => {}
                Err(e) => {
                    let msg = format!("connection lost during write ({})\n\0", e);
                    crate::log::addline_str(&msg);
                    NET.sockstate = 0;
                    NET.socktimeout = unix_now();
                    return -1;
                }
            }
        }

        // Receive incoming bytes into `inbuf`
        let used = NET.inused.max(0) as usize;
        let avail = MAX_INBUF.saturating_sub(used);
        if avail > 0 {
            let dst = std::slice::from_raw_parts_mut((&raw mut NET.inbuf as *mut u8).add(used), avail);
            match stream.read(dst) {
                Ok(0) => {
                    crate::log_addline!("connection lost during read (EOF)\n");
                    NET.sockstate = 0;
                    NET.socktimeout = unix_now();
                    return -1;
                }
                Ok(n) => {
                    NET.inused += n as i32;
                    NET.rec_bytes += n as i32;
                }
                Err(e) if e.kind() == ErrorKind::WouldBlock => return 0,
                Err(e) => {
                    let msg = format!("connection lost during read ({})\n\0", e);
                    crate::log::addline_str(&msg);
                    NET.sockstate = 0;
                    NET.socktimeout = unix_now();
                    return -1;
                }
            }
        } else {
            return 0;
        }

        // Count complete ticks currently buffered in `inbuf`
        let total = NET.inused as usize;
        let in_ptr = &raw const NET.inbuf as *const u8;
        loop {
            let cur = SYNC.lastticksize as usize;
            if total >= cur + 1 && (*in_ptr.add(cur) & 0x40) != 0 {
                SYNC.lastticksize += 1 + (*in_ptr.add(cur) & 0x3F) as i32;
            } else if total >= cur + 2 {
                let hdr = u16::from_be_bytes([*in_ptr.add(cur), *in_ptr.add(cur + 1)]);
                SYNC.lastticksize += 2 + (hdr & 0x3FFF) as i32;
            } else {
                break;
            }
            SYNC.lasttick += 1;
        }

        0
    }
}

// -------------------------------------------------------------------------
// Tick framing & zlib decompression (`next_tick`)
// -------------------------------------------------------------------------

pub fn next_tick() -> i32 {
    unsafe {
        if SYNC.q_size == Q_SIZE as i32 {
            return 0;
        }

        let total = NET.inused.max(0) as usize;
        let in_ptr = &raw const NET.inbuf as *const u8;

        let (hdr_len, pkt_len) = if total >= 1 && (*in_ptr & 0x40) != 0 {
            (1usize, 1usize + (*in_ptr & 0x3F) as usize)
        } else if total >= 2 && (*in_ptr & 0x40) == 0 {
            let hdr = u16::from_be_bytes([*in_ptr, *in_ptr.add(1)]);
            (2usize, 2usize + (hdr & 0x3FFF) as usize)
        } else {
            return 0;
        };

        if total < pkt_len {
            return 0;
        }
        NET.indone = hdr_len as i32;

        let qidx = (SYNC.q_in.max(0) as usize) % Q_SIZE;
        let slot_ptr = (&raw mut SYNC.queue as *mut CQueueSlot).add(qidx);
        let compressed = (*in_ptr & 0x80) != 0;
        let payload = std::slice::from_raw_parts(in_ptr.add(hdr_len), pkt_len - hdr_len);

        let decoded_size = if compressed {
            let mut st = NET_LOCK.lock().unwrap();
            let Some(dec) = st.decompress.as_mut() else {
                eprintln!("Compression error: decompressor not initialized");
                APP.quit = 1;
                return 0;
            };
            let before_in = dec.total_in();
            let before_out = dec.total_out();
            let out_buf = &mut (*slot_ptr).buf;
            match dec.decompress(payload, out_buf, FlushDecompress::Sync) {
                Ok(Status::Ok) | Ok(Status::BufError) | Ok(Status::StreamEnd) => {
                    let consumed = (dec.total_in() - before_in) as usize;
                    let produced = (dec.total_out() - before_out) as usize;
                    if consumed != payload.len() {
                        eprintln!("HELP ({})", payload.len() - consumed);
                        return 0;
                    }
                    produced
                }
                Err(e) => {
                    eprintln!("Compression error: {}", e);
                    APP.quit = 1;
                    return 0;
                }
            }
        } else {
            let out_buf = &mut (*slot_ptr).buf;
            out_buf[..payload.len()].copy_from_slice(payload);
            payload.len()
        };

        (*slot_ptr).size = decoded_size as i32;

        auto_tick(&raw mut WORLD.map2 as *mut CMap);
        prefetch((*slot_ptr).buf.as_ptr(), (*slot_ptr).size);

        SYNC.q_in = ((qidx + 1) % Q_SIZE) as i32;
        SYNC.q_size += 1;

        let rem = total.saturating_sub(pkt_len);
        if rem > 0 {
            let dst = &raw mut NET.inbuf as *mut u8;
            std::ptr::copy(dst.add(pkt_len), dst, rem);
        }
        NET.inused = rem as i32;

        SYNC.lasttick -= 1;
        SYNC.lastticksize -= pkt_len as i32;

        1
    }
}
