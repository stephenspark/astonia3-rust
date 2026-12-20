//! Client network session, framing, zlib decompression, registry unique-id persistence,
//! and shared client globals.
//! Replaces the remaining OS/Winsock/zlib code in `Astonia_3_Client/moac/client.c`.

use std::ffi::c_char;
use std::io::{ErrorKind, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, TcpStream};
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use flate2::{Decompress, FlushDecompress, Status};
use windows_sys::Win32::Foundation::ERROR_SUCCESS;
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyA, RegQueryValueExA, RegSetValueExA, HKEY, HKEY_CURRENT_USER,
    REG_DWORD,
};
use windows_sys::Win32::System::SystemInformation::GetTickCount;

use crate::protocol::decrypt;
use crate::questlog::{CQuest, CShrinePpd};
use crate::skill::V_MAX;
use crate::sv_dispatch::{prefetch, CQueueSlot};
use crate::sv_effects::{CCeffectSlot, CPlayer};
use crate::sv_map::{auto_tick, CMap};

const DIST: usize = 36;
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

const ZERO_COMPLEX: crate::sv_map::CComplexSprite = crate::sv_map::CComplexSprite {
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

#[no_mangle]
pub static mut display_gfx: i32 = 0;
#[no_mangle]
pub static mut display_time: i32 = 0;
#[no_mangle]
pub static mut rec_bytes: i32 = 0;
#[no_mangle]
pub static mut sent_bytes: i32 = 0;

#[no_mangle]
pub static mut sock: i32 = -1;
#[no_mangle]
pub static mut sockstate: i32 = 0;
#[no_mangle]
pub static mut socktime: u32 = 0;
#[no_mangle]
pub static mut socktimeout: i32 = 0;
#[no_mangle]
pub static mut change_area: i32 = 0;
#[no_mangle]
pub static mut kicked_out: i32 = 0;
#[no_mangle]
pub static mut target_port: i32 = 5556;
#[no_mangle]
pub static mut backup_server: i32 = 0;
#[no_mangle]
pub static mut developer_server: i32 = 0;
#[no_mangle]
pub static mut unique: u32 = 0;
#[no_mangle]
pub static mut usum: u32 = 0;

#[no_mangle]
pub static mut sock_server: u32 = 0;
#[no_mangle]
pub static mut sock_port: u16 = 1080;
#[no_mangle]
pub static mut sock_user: [u8; 80] = {
    let mut b = [0u8; 80];
    b[0] = b'a';
    b[1] = b's';
    b[2] = b't';
    b[3] = b'o';
    b[4] = b'n';
    b[5] = b'i';
    b[6] = b'a';
    b
};
#[no_mangle]
pub static mut sock_done: i32 = 0;

// `DEVELOPER` + `DB` mode defaults to 127.0.0.1
#[no_mangle]
pub static mut target_server: i32 = LOCALHOST_U32;
#[no_mangle]
pub static mut update_server: i32 = LOCALHOST_U32;
#[no_mangle]
pub static mut base_server: i32 = LOCALHOST_U32;

#[no_mangle]
pub static mut username: [u8; 40] = [0; 40];
#[no_mangle]
pub static mut password: [u8; 16] = [0; 16];
#[no_mangle]
pub static mut zsinit: i32 = 0;

#[no_mangle]
pub static mut tick: i32 = 0;
#[no_mangle]
pub static mut mirror: i32 = 0;
#[no_mangle]
pub static mut newmirror: i32 = 0;
#[no_mangle]
pub static mut lasttick: i32 = 0;
#[no_mangle]
pub static mut lastticksize: i32 = 0;
#[no_mangle]
pub static mut realtime: i32 = 0;

#[no_mangle]
pub static mut queue: [CQueueSlot; Q_SIZE] = [const {
    CQueueSlot {
        buf: [0; 131_072],
        size: 0,
    }
}; Q_SIZE];
#[no_mangle]
pub static mut q_in: i32 = 0;
#[no_mangle]
pub static mut q_out: i32 = 0;
#[no_mangle]
pub static mut q_size: i32 = 0;

#[no_mangle]
pub static mut server_cycles: i32 = 0;
#[no_mangle]
pub static mut ticksize: i32 = 0;
#[no_mangle]
pub static mut inused: i32 = 0;
#[no_mangle]
pub static mut indone: i32 = 0;
#[no_mangle]
pub static mut login_done: i32 = 0;
#[no_mangle]
pub static mut inbuf: [u8; MAX_INBUF] = [0; MAX_INBUF];
#[no_mangle]
pub static mut outused: i32 = 0;
#[no_mangle]
pub static mut outbuf: [u8; MAX_OUTBUF] = [0; MAX_OUTBUF];

#[no_mangle]
pub static mut act: i32 = 0;
#[no_mangle]
pub static mut actx: i32 = 0;
#[no_mangle]
pub static mut acty: i32 = 0;
#[no_mangle]
pub static mut cflags: u32 = 0;
#[no_mangle]
pub static mut csprite: u32 = 0;

#[no_mangle]
pub static mut originx: i32 = 0;
#[no_mangle]
pub static mut originy: i32 = 0;
#[no_mangle]
pub static mut map: [CMap; MAP_CELLS] = [ZERO_MAP; MAP_CELLS];
#[no_mangle]
pub static mut map2: [CMap; MAP_CELLS] = [ZERO_MAP; MAP_CELLS];

#[no_mangle]
pub static mut value: [[i32; V_MAX]; 2] = [[0; V_MAX]; 2];
#[no_mangle]
pub static mut item: [i32; INVENTORYSIZE] = [0; INVENTORYSIZE];
#[no_mangle]
pub static mut item_flags: [i32; INVENTORYSIZE] = [0; INVENTORYSIZE];
#[no_mangle]
pub static mut hp: i32 = 0;
#[no_mangle]
pub static mut mana: i32 = 0;
#[no_mangle]
pub static mut rage: i32 = 0;
#[no_mangle]
pub static mut endurance: i32 = 0;
#[no_mangle]
pub static mut lifeshield: i32 = 0;
#[no_mangle]
pub static mut experience: i32 = 0;
#[no_mangle]
pub static mut experience_used: i32 = 0;
#[no_mangle]
pub static mut mil_exp: i32 = 0;
#[no_mangle]
pub static mut gold: i32 = 0;

#[no_mangle]
pub static mut player: [CPlayer; MAXCHARS] = [ZERO_PLAYER; MAXCHARS];
#[no_mangle]
pub static mut ceffect: [CCeffectSlot; MAXEF] = [CCeffectSlot { words: [0; 8] }; MAXEF];
#[no_mangle]
pub static mut ueffect: [u8; MAXEF] = [0; MAXEF];

#[no_mangle]
pub static mut con_type: i32 = 0;
#[no_mangle]
pub static mut con_name: [u8; 80] = [0; 80];
#[no_mangle]
pub static mut con_cnt: i32 = 0;
#[no_mangle]
pub static mut container: [i32; CONTAINERSIZE] = [0; CONTAINERSIZE];
#[no_mangle]
pub static mut price: [i32; CONTAINERSIZE] = [0; CONTAINERSIZE];
#[no_mangle]
pub static mut itemprice: [i32; CONTAINERSIZE] = [0; CONTAINERSIZE];
#[no_mangle]
pub static mut cprice: i32 = 0;

#[no_mangle]
pub static mut lookinv: [i32; 12] = [0; 12];
#[no_mangle]
pub static mut looksprite: i32 = 0;
#[no_mangle]
pub static mut lookc1: i32 = 0;
#[no_mangle]
pub static mut lookc2: i32 = 0;
#[no_mangle]
pub static mut lookc3: i32 = 0;
#[no_mangle]
pub static mut look_name: [u8; 80] = [0; 80];
#[no_mangle]
pub static mut look_desc: [u8; 1024] = [0; 1024];

#[no_mangle]
pub static mut pent_str: [[u8; 80]; 7] = [[0; 80]; 7];

#[no_mangle]
pub static mut pspeed: i32 = 0;
#[no_mangle]
pub static mut pcombat: i32 = 0;
#[no_mangle]
pub static mut may_teleport: [i32; 64 + 32] = [0; 64 + 32];

#[no_mangle]
pub static mut quest: [CQuest; MAXQUEST] = [CQuest { bits: 0 }; MAXQUEST];
#[no_mangle]
pub static mut shrine: CShrinePpd = CShrinePpd {
    used: [0; MAXSHRINE / 32],
    continuity: 0,
};

extern "C" {
    static mut show_look: i32;
    static mut quit: i32;
    static vendor: i32;

}

// -------------------------------------------------------------------------
// Internal Rust TCP & zlib state
// -------------------------------------------------------------------------

struct NetState {
    stream: Option<TcpStream>,
    decompress: Option<Decompress>,
    sock_msg: [u8; 8],
}

static NET: Mutex<NetState> = Mutex::new(NetState {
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
        unique ^= 0xFE2A_BC82;
        usum = unique ^ 0x3E5F_BA04;
        RegSetValueExA(
            hk,
            b"fInput1\0".as_ptr(),
            0,
            REG_DWORD,
            &raw const unique as *const u8,
            4,
        );
        RegSetValueExA(
            hk,
            b"fInput2\0".as_ptr(),
            0,
            REG_DWORD,
            &raw const usum as *const u8,
            4,
        );
        RegCloseKey(hk);
    }
}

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
            &raw mut unique as *mut u8,
            &mut size,
        );
        size = 4;
        RegQueryValueExA(
            hk,
            b"fInput2\0".as_ptr(),
            std::ptr::null(),
            &mut ty,
            &raw mut usum as *mut u8,
            &mut size,
        );
        RegCloseKey(hk);

        if (unique ^ 0x3E5F_BA04) != usum {
            unique = 0;
            usum = 0;
        } else {
            unique ^= 0xFE2A_BC82;
        }
    }
}

#[no_mangle]
pub extern "C" fn sv_unique(buf: *const u8) {
    if buf.is_null() {
        return;
    }
    unsafe {
        let val = u32::from_le_bytes([*buf.add(1), *buf.add(2), *buf.add(3), *buf.add(4)]);
        if unique != val {
            unique = val;
            save_unique();
        }
    }
}

// -------------------------------------------------------------------------
// State reset (`bzero_client`) and session close (`close_client`)
// -------------------------------------------------------------------------

#[no_mangle]
pub extern "C" fn bzero_client(part: i32) {
    unsafe {
        if part == 0 {
            lasttick = 0;
            lastticksize = 0;

            std::ptr::write_bytes(&raw mut queue as *mut u8, 0, std::mem::size_of_val(&*(&raw const queue)));
            q_in = 0;
            q_out = 0;
            q_size = 0;

            server_cycles = 0;
            zsinit = 0;
            if let Ok(mut st) = NET.lock() {
                st.decompress = None;
            }

            ticksize = 0;
            inused = 0;
            indone = 0;
            login_done = 0;
            sock_done = 0;
            std::ptr::write_bytes(&raw mut inbuf as *mut u8, 0, MAX_INBUF);

            outused = 0;
            std::ptr::write_bytes(&raw mut outbuf as *mut u8, 0, MAX_OUTBUF);
        }

        if part == 1 {
            act = 0;
            actx = 0;
            acty = 0;

            cflags = 0;
            csprite = 0;

            originx = 0;
            originy = 0;
            std::ptr::write_bytes(&raw mut map as *mut u8, 0, std::mem::size_of_val(&*(&raw const map)));
            std::ptr::write_bytes(&raw mut map2 as *mut u8, 0, std::mem::size_of_val(&*(&raw const map2)));

            std::ptr::write_bytes(&raw mut value as *mut u8, 0, std::mem::size_of_val(&*(&raw const value)));
            std::ptr::write_bytes(&raw mut item as *mut u8, 0, std::mem::size_of_val(&*(&raw const item)));
            std::ptr::write_bytes(&raw mut item_flags as *mut u8, 0, std::mem::size_of_val(&*(&raw const item_flags)));
            hp = 0;
            mana = 0;
            endurance = 0;
            lifeshield = 0;
            experience = 0;
            experience_used = 0;
            mil_exp = 0;
            gold = 0;

            std::ptr::write_bytes(&raw mut player as *mut u8, 0, std::mem::size_of_val(&*(&raw const player)));
            std::ptr::write_bytes(&raw mut ceffect as *mut u8, 0, std::mem::size_of_val(&*(&raw const ceffect)));
            std::ptr::write_bytes(&raw mut ueffect as *mut u8, 0, MAXEF);

            con_cnt = 0;
            std::ptr::write_bytes(&raw mut container as *mut u8, 0, std::mem::size_of_val(&*(&raw const container)));
            std::ptr::write_bytes(&raw mut price as *mut u8, 0, std::mem::size_of_val(&*(&raw const price)));
            std::ptr::write_bytes(&raw mut itemprice as *mut u8, 0, std::mem::size_of_val(&*(&raw const itemprice)));
            cprice = 0;

            std::ptr::write_bytes(&raw mut lookinv as *mut u8, 0, std::mem::size_of_val(&*(&raw const lookinv)));
            show_look = 0;

            pspeed = 0;
            pcombat = 0;
            for i in 0..7 {
                pent_str[i][0] = 0;
            }
            std::ptr::write_bytes(
                &raw mut may_teleport as *mut u8,
                0,
                std::mem::size_of_val(&*(&raw const may_teleport)),
            );
        }
    }
}

#[no_mangle]
pub extern "C" fn close_client() -> i32 {
    if let Ok(mut st) = NET.lock() {
        st.stream = None;
        st.decompress = None;
    }
    unsafe {
        sock = -1;
        zsinit = 0;
        sockstate = 0;
        socktime = 0;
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
    let u = unsafe { unique };

    buf[0..4].copy_from_slice(&local_ip.to_ne_bytes());
    buf[4..8].copy_from_slice(&peer_ip.to_ne_bytes());
    buf[8..12].copy_from_slice(&u.to_le_bytes());
    let _ = stream.write_all(&buf);
}

// -------------------------------------------------------------------------
// Non-blocking polling state machine (`poll_network`)
// -------------------------------------------------------------------------

#[no_mangle]
pub extern "C" fn poll_network() -> i32 {
    unsafe {
        if sockstate < 0 {
            return -1;
        }

        // State 0: create socket and connect
        if sockstate == 0 && kicked_out == 0 {
            if GetTickCount() < socktime {
                return 0;
            }

            if let Ok(mut st) = NET.lock() {
                st.stream = None;
                st.decompress = None;
                st.sock_msg = [0; 8];
            }
            sock = -1;
            zsinit = 0;
            change_area = 0;
            kicked_out = 0;

            bzero_client(0);

            if socktimeout == 0 {
                socktimeout = unix_now();
            }

            let target_ip = target_server as u32;
            let port = target_port as u16;
            let connect_addr = if sock_server != 0 {
                let ip = u32_to_ipv4(sock_server);
                let sp = sock_port;
                let user_slice = &*(&raw const sock_user);
                let user_len = cstr_slice_len(user_slice);
                let user_str = std::str::from_utf8(&user_slice[..user_len]).unwrap_or("astonia");
                let msg = format!(
                    "trying sock server at {}:{} as {}. will connect to {}:{}\0",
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
                    if let Ok(mut st) = NET.lock() {
                        st.stream = Some(stream);
                    }
                    sock = 1;
                    sockstate = 2;
                }
                Err(e) => {
                    let msg = format!("connect failed ({})\0", e);
                    crate::log::note_str(&msg);
                    sockstate = 0;
                    socktime = GetTickCount().wrapping_add(5000);
                    return -1;
                }
            }
        }

        // State 2: initialize zlib decompressor and send login handshake
        if sockstate == 2 {
            let mut st = NET.lock().unwrap();
            st.decompress = Some(Decompress::new(true));
            zsinit = 1;

            if let Some(stream) = st.stream.as_mut() {
                if sock_server != 0 {
                    let mut pkt = [0u8; 96];
                    pkt[0] = 4;
                    pkt[1] = 1;
                    pkt[2..4].copy_from_slice(&(target_port as u16).to_be_bytes());
                    pkt[4..8].copy_from_slice(&(target_server as u32).to_be_bytes());
                    let u = &*(&raw const sock_user);
                    let ulen = cstr_slice_len(u).min(79);
                    pkt[8..8 + ulen].copy_from_slice(&u[..ulen]);
                    pkt[8 + ulen] = 0;
                    let _ = stream.write_all(&pkt[..8 + ulen + 1]);
                }

                // Send username (40 bytes)
                let uname = *(&raw const username);
                let _ = stream.write_all(&uname);

                // Send obfuscated password (16 bytes)
                let mut pw = *(&raw const password);
                decrypt(uname.as_ptr() as *const c_char, pw.as_mut_ptr() as *mut c_char);
                let _ = stream.write_all(&pw);

                // Send vendor (4 bytes)
                let _ = stream.write_all(&(vendor as u32).to_le_bytes());

                // Send client local/peer IP + unique ID (12 bytes)
                send_login_info(stream);
                sockstate = 3;
            } else {
                let _ = crate::log_fail!("stream missing in sockstate 2");
                sockstate = -5;
                return -1;
            }
        }

        // Wait for SOCKS4 reply if configured
        if sock_server != 0 && sock_done < 8 {
            let mut st = NET.lock().unwrap();
            let NetState { stream, sock_msg, .. } = &mut *st;
            if let Some(stream) = stream.as_mut() {
                let done = sock_done.max(0) as usize;
                match stream.read(&mut sock_msg[done..8]) {
                    Ok(0) => {
                        crate::log_addline!("connection lost during read (EOF)\n");
                        sockstate = 0;
                        socktimeout = unix_now();
                        return -1;
                    }
                    Ok(n) => {
                        sock_done += n as i32;
                        return 0;
                    }
                    Err(e) if e.kind() == ErrorKind::WouldBlock => return 0,
                    Err(e) => {
                        let msg = format!("connection lost during read ({})\n\0", e);
                        crate::log::addline_str(&msg);
                        sockstate = 0;
                        socktimeout = unix_now();
                        return -1;
                    }
                }
            }
            return 0;
        }

        if change_area != 0 {
            sockstate = 0;
            socktimeout = unix_now();
            return 0;
        }

        if kicked_out != 0 {
            sockstate = -6;
            close_client();
            return -1;
        }

        if sockstate == 3 && login_done != 0 {
            sockstate = 4;
        }

        let mut st = NET.lock().unwrap();
        let Some(stream) = st.stream.as_mut() else {
            return 0;
        };

        // Send outgoing buffer when fully logged in
        if outused > 0 && sockstate == 4 {
            let used = outused as usize;
            let out_slice = std::slice::from_raw_parts(&raw const outbuf as *const u8, used);
            match stream.write(out_slice) {
                Ok(0) => {
                    crate::log_addline!("connection lost during write (EOF)\n");
                    sockstate = 0;
                    socktimeout = unix_now();
                    return -1;
                }
                Ok(n) => {
                    if n < used {
                        let dst = &raw mut outbuf as *mut u8;
                        std::ptr::copy(dst.add(n), dst, used - n);
                    }
                    outused = (used - n) as i32;
                    sent_bytes += n as i32;
                }
                Err(e) if e.kind() == ErrorKind::WouldBlock => {}
                Err(e) => {
                    let msg = format!("connection lost during write ({})\n\0", e);
                    crate::log::addline_str(&msg);
                    sockstate = 0;
                    socktimeout = unix_now();
                    return -1;
                }
            }
        }

        // Receive incoming bytes into `inbuf`
        let used = inused.max(0) as usize;
        let avail = MAX_INBUF.saturating_sub(used);
        if avail > 0 {
            let dst = std::slice::from_raw_parts_mut((&raw mut inbuf as *mut u8).add(used), avail);
            match stream.read(dst) {
                Ok(0) => {
                    crate::log_addline!("connection lost during read (EOF)\n");
                    sockstate = 0;
                    socktimeout = unix_now();
                    return -1;
                }
                Ok(n) => {
                    inused += n as i32;
                    rec_bytes += n as i32;
                }
                Err(e) if e.kind() == ErrorKind::WouldBlock => return 0,
                Err(e) => {
                    let msg = format!("connection lost during read ({})\n\0", e);
                    crate::log::addline_str(&msg);
                    sockstate = 0;
                    socktimeout = unix_now();
                    return -1;
                }
            }
        } else {
            return 0;
        }

        // Count complete ticks currently buffered in `inbuf`
        let total = inused as usize;
        let in_ptr = &raw const inbuf as *const u8;
        loop {
            let cur = lastticksize as usize;
            if total >= cur + 1 && (*in_ptr.add(cur) & 0x40) != 0 {
                lastticksize += 1 + (*in_ptr.add(cur) & 0x3F) as i32;
            } else if total >= cur + 2 {
                let hdr = u16::from_be_bytes([*in_ptr.add(cur), *in_ptr.add(cur + 1)]);
                lastticksize += 2 + (hdr & 0x3FFF) as i32;
            } else {
                break;
            }
            lasttick += 1;
        }

        0
    }
}

// -------------------------------------------------------------------------
// Tick framing & zlib decompression (`next_tick`)
// -------------------------------------------------------------------------

#[no_mangle]
pub extern "C" fn next_tick() -> i32 {
    unsafe {
        if q_size == Q_SIZE as i32 {
            return 0;
        }

        let total = inused.max(0) as usize;
        let in_ptr = &raw const inbuf as *const u8;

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
        indone = hdr_len as i32;

        let qidx = (q_in.max(0) as usize) % Q_SIZE;
        let slot_ptr = (&raw mut queue as *mut CQueueSlot).add(qidx);
        let compressed = (*in_ptr & 0x80) != 0;
        let payload = std::slice::from_raw_parts(in_ptr.add(hdr_len), pkt_len - hdr_len);

        let decoded_size = if compressed {
            let mut st = NET.lock().unwrap();
            let Some(dec) = st.decompress.as_mut() else {
                eprintln!("Compression error: decompressor not initialized");
                quit = 1;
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
                    quit = 1;
                    return 0;
                }
            }
        } else {
            let out_buf = &mut (*slot_ptr).buf;
            out_buf[..payload.len()].copy_from_slice(payload);
            payload.len()
        };

        (*slot_ptr).size = decoded_size as i32;

        auto_tick(&raw mut map2 as *mut CMap);
        prefetch((*slot_ptr).buf.as_ptr(), (*slot_ptr).size);

        q_in = ((qidx + 1) % Q_SIZE) as i32;
        q_size += 1;

        let rem = total.saturating_sub(pkt_len);
        if rem > 0 {
            let dst = &raw mut inbuf as *mut u8;
            std::ptr::copy(dst.add(pkt_len), dst, rem);
        }
        inused = rem as i32;

        lasttick -= 1;
        lastticksize -= pkt_len as i32;

        1
    }
}
