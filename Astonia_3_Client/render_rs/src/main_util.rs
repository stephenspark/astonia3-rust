//! Allocator wrapper (`xmalloc`/`xcalloc`/`xrealloc`/`xfree`/`xstrdup`), RNG, file I/O,
//! validation helpers, and `conflict.dat`/`vendor.dat` options persistence.
//! Direct ABI-compatible port of the corresponding sections in `Astonia_3_Client/moac/main.c`.

use std::ffi::{c_char, c_void, CStr};
use std::fs::File;
use std::io::{Read, Write};
use std::ptr;

const MAX_MEM: usize = 25;
const RAND_MAX: i64 = 0x7FFF;

#[repr(C)]
struct MemHeader {
    size: i32,
    id: i32,
}

const HDR_SIZE: usize = std::mem::size_of::<MemHeader>(); // 8

static MEMNAME: [&str; MAX_MEM] = [
    "MEM_ALL", "MEM_UNKNOWN", "MEM_TEMP", "MEM_GLOB", "MEM_DL", "MEM_IC", "MEM_SC", "MEM_VPC",
    "MEM_VLC", "MEM_GUI", "MEM_GAME", "MEM_EDIT", "MEM_SFX", "MEM_RES", "MEM_TEMP0", "MEM_TEMP1",
    "MEM_TEMP2", "MEM_TEMP3", "MEM_TEMP4", "MEM_TEMP5", "MEM_TEMP6", "MEM_TEMP7", "MEM_TEMP8",
    "MEM_TEMP9", "MEM_TEMP10",
];

#[no_mangle]
pub static mut memused: i32 = 0;
#[no_mangle]
pub static mut memptrused: i32 = 0;
#[no_mangle]
pub static mut maxmemsize: i32 = 0;
#[no_mangle]
pub static mut maxmemptrs: i32 = 0;
#[no_mangle]
pub static mut memptrs: [i32; MAX_MEM] = [0i32; MAX_MEM];
#[no_mangle]
pub static mut memsize: [i32; MAX_MEM] = [0i32; MAX_MEM];

extern "C" {
    fn calloc(count: usize, size: usize) -> *mut c_void;
    fn realloc(ptr: *mut c_void, size: usize) -> *mut c_void;
    fn free(ptr: *mut c_void);
    fn srand(seed: u32);
    fn rand() -> i32;
    fn _time64(t: *mut i64) -> i64;
    fn hd_launcher_load_prefs(
        username: *mut c_char,
        username_sz: i32,
        password: *mut c_char,
        password_sz: i32,
        server: *mut c_char,
        server_sz: i32,
        windowed: *mut i32,
        widescreen: *mut i32,
        sound: *mut i32,
        save_pwd: *mut i32,
    );

    static mut dd_usealpha: i32;
    static mut dd_usesysmem: i32;
    static mut dd_maxtile: i32;
    static mut dd_windowed: i32;
    static mut save_pwd: i32;
    static mut opt_res: i32;
    static mut reduce_light: i32;
    static mut reduce_anim: i32;
    static mut shade_walls: i32;
    static mut shade_floor: i32;
    static mut largetext: i32;
    static mut enable_sound: i32;
    static mut user_keys: [u8; 10];
    static mut backup_server: i32;
    static mut newlight: i32;
    static mut vendor: i32;
    static mut launcher_server: [u8; 80];
}

// --- Memory allocator (CRT-backed with MEM_* accounting) ---

#[inline]
unsafe fn track_add(id: i32, size: i32) {
    let idx = if id >= 0 && (id as usize) < MAX_MEM { id as usize } else { 1 };
    let ms = &mut *(&raw mut memsize);
    let mp = &mut *(&raw mut memptrs);
    ms[0] += size;
    ms[idx] += size;
    mp[0] += 1;
    mp[idx] += 1;
    memused += size;
    memptrused += 1;
    if ms[0] > maxmemsize {
        maxmemsize = ms[0];
    }
    if mp[0] > maxmemptrs {
        maxmemptrs = mp[0];
    }
}

#[inline]
unsafe fn track_sub(id: i32, size: i32) {
    let idx = if id >= 0 && (id as usize) < MAX_MEM { id as usize } else { 1 };
    let ms = &mut *(&raw mut memsize);
    let mp = &mut *(&raw mut memptrs);
    ms[0] -= size;
    ms[idx] -= size;
    mp[0] -= 1;
    mp[idx] -= 1;
    memused -= size;
    memptrused -= 1;
}

#[no_mangle]
pub extern "C" fn xmemcheck(ptr: *mut c_void) -> i32 {
    if ptr.is_null() {
        return 0;
    }
    unsafe {
        let hdr = (ptr as *mut u8).sub(HDR_SIZE) as *const MemHeader;
        if (*hdr).id < 0 || ((*hdr).id as usize) >= MAX_MEM {
            crate::log_note!("xmemcheck: ill mem id ({})", (*hdr).id);
            return -1;
        }
        0
    }
}

#[no_mangle]
pub extern "C" fn xmalloc(size: i32, id: i32) -> *mut c_void {
    unsafe {
        if size <= 0 {
            return ptr::null_mut();
        }
        let total = HDR_SIZE + size as usize;
        let raw = calloc(1, total) as *mut u8;
        if raw.is_null() {
            return ptr::null_mut();
        }
        let hdr = raw as *mut MemHeader;
        (*hdr).size = size;
        (*hdr).id = id;
        track_add(id, size);
        raw.add(HDR_SIZE) as *mut c_void
    }
}

#[no_mangle]
pub extern "C" fn xcalloc(size: i32, id: i32) -> *mut c_void {
    xmalloc(size, id)
}

#[no_mangle]
pub extern "C" fn xfree(ptr: *mut c_void) {
    if ptr.is_null() {
        return;
    }
    unsafe {
        let raw = (ptr as *mut u8).sub(HDR_SIZE);
        let hdr = raw as *const MemHeader;
        track_sub((*hdr).id, (*hdr).size);
        free(raw as *mut c_void);
    }
}

#[no_mangle]
pub extern "C" fn xrealloc(ptr: *mut c_void, size: i32, id: i32) -> *mut c_void {
    unsafe {
        if ptr.is_null() {
            return xmalloc(size, id);
        }
        if size <= 0 {
            xfree(ptr);
            return ptr::null_mut();
        }
        let old_raw = (ptr as *mut u8).sub(HDR_SIZE);
        let old_hdr = old_raw as *const MemHeader;
        let old_size = (*old_hdr).size;
        let old_id = (*old_hdr).id;
        let new_total = HDR_SIZE + size as usize;
        let new_raw = realloc(old_raw as *mut c_void, new_total) as *mut u8;
        if new_raw.is_null() {
            return ptr::null_mut();
        }
        if size > old_size {
            ptr::write_bytes(new_raw.add(HDR_SIZE + old_size as usize), 0, (size - old_size) as usize);
        }
        track_sub(old_id, old_size);
        let new_hdr = new_raw as *mut MemHeader;
        (*new_hdr).size = size;
        (*new_hdr).id = id;
        track_add(id, size);
        new_raw.add(HDR_SIZE) as *mut c_void
    }
}

#[no_mangle]
pub extern "C" fn xrecalloc(ptr: *mut c_void, size: i32, id: i32) -> *mut c_void {
    xrealloc(ptr, size, id)
}

#[no_mangle]
pub extern "C" fn xstrdup(src: *const c_char, id: i32) -> *mut c_char {
    if src.is_null() {
        return ptr::null_mut();
    }
    unsafe {
        let bytes = CStr::from_ptr(src).to_bytes_with_nul();
        let dst = xmalloc(bytes.len() as i32, id) as *mut u8;
        if !dst.is_null() {
            ptr::copy_nonoverlapping(bytes.as_ptr(), dst, bytes.len());
        }
        dst as *mut c_char
    }
}

#[no_mangle]
pub extern "C" fn xinfo(ptr: *mut c_void) {
    if ptr.is_null() {
        return;
    }
    unsafe {
        let hdr = (ptr as *mut u8).sub(HDR_SIZE) as *const MemHeader;
        crate::log_note!("xinfo: id={} size={}", (*hdr).id, (*hdr).size);
    }
}

#[no_mangle]
pub extern "C" fn list_mem() {
    unsafe {
        let ms = &*(&raw const memsize);
        let mp = &*(&raw const memptrs);
        for (i, name) in MEMNAME.iter().enumerate() {
            if mp[i] != 0 || ms[i] != 0 {
                let mut nbuf = [0u8; 32];
                let b = name.as_bytes();
                let n = b.len().min(31);
                nbuf[..n].copy_from_slice(&b[..n]);
                let name_s = std::ffi::CStr::from_ptr(nbuf.as_ptr() as *const c_char).to_string_lossy();
            crate::log_note!("{}: {} ptrs, {} bytes", name_s, mp[i], ms[i]);
            }
        }
    }
}

#[no_mangle]
pub extern "C" fn addptr(list: *mut *mut *mut c_void, count: *mut i32, ptr: *mut c_void, id: i32) {
    unsafe {
        let n = *count;
        *list = xrealloc(
            *list as *mut c_void,
            ((n + 1) as usize * std::mem::size_of::<*mut c_void>()) as i32,
            id,
        ) as *mut *mut c_void;
        *(*list).add(n as usize) = ptr;
        *count = n + 1;
    }
}

#[no_mangle]
pub extern "C" fn delptr(list: *mut *mut *mut c_void, count: *mut i32, ptr: *mut c_void, id: i32) {
    unsafe {
        let n = *count;
        for i in 0..n as usize {
            if *(*list).add(i) == ptr {
                for j in (i + 1)..(n as usize) {
                    *(*list).add(j - 1) = *(*list).add(j);
                }
                let new_n = n - 1;
                *count = new_n;
                *list = xrealloc(
                    *list as *mut c_void,
                    (new_n as usize * std::mem::size_of::<*mut c_void>()) as i32,
                    id,
                ) as *mut *mut c_void;
                return;
            }
        }
    }
}

// --- RNG ---

#[no_mangle]
pub extern "C" fn rrandomize() {
    unsafe {
        srand(_time64(ptr::null_mut()) as u32);
    }
}

#[no_mangle]
pub extern "C" fn rseed(seed: i32) {
    unsafe {
        srand(seed as u32);
    }
}

#[no_mangle]
pub extern "C" fn rrand(range: i32) -> i32 {
    unsafe {
        let r = rand() as i64;
        ((range as i64 * r) / (RAND_MAX + 1)) as i32
    }
}

// --- Network init stubs (`net.rs` uses pure Rust `std::net::TcpStream`) ---

#[no_mangle]
pub extern "C" fn net_init() -> i32 {
    0
}

#[no_mangle]
pub extern "C" fn net_exit() -> i32 {
    0
}

// --- Misc helpers ---

#[no_mangle]
pub extern "C" fn validate_intra(ip: u32) -> u32 {
    if (ip & 0xff00_0000) == 0x7f00_0000
        || (ip & 0xff00_0000) == 0x0a00_0000
        || (ip & 0xffff_0000) == 0xac10_0000
        || (ip & 0xffff_0000) == 0xc0a8_0000
    {
        ip
    } else {
        0
    }
}

#[no_mangle]
pub extern "C" fn check_username(mut ptr: *mut c_char) -> i32 {
    if ptr.is_null() {
        return 1;
    }
    unsafe {
        while *ptr != 0 {
            if (*ptr as u8).is_ascii_digit() {
                return 0;
            }
            ptr = ptr.add(1);
        }
        1
    }
}

#[no_mangle]
pub extern "C" fn load_ascii_file(filename: *mut c_char, id: i32) -> *mut c_char {
    if filename.is_null() {
        return ptr::null_mut();
    }
    unsafe {
        let Ok(name) = CStr::from_ptr(filename).to_str() else {
            return ptr::null_mut();
        };
        let Ok(mut f) = File::open(name) else {
            return ptr::null_mut();
        };
        let mut data = Vec::new();
        if f.read_to_end(&mut data).is_err() {
            return ptr::null_mut();
        }
        let dst = xmalloc((data.len() + 1) as i32, id) as *mut u8;
        if dst.is_null() {
            return ptr::null_mut();
        }
        ptr::copy_nonoverlapping(data.as_ptr(), dst, data.len());
        *dst.add(data.len()) = 0;
        dst as *mut c_char
    }
}

// --- Options persistence (`conflict.dat` + `vendor.dat` + `astonia_launcher.ini`) ---

#[inline]
fn write_i32(f: &mut File, v: i32) {
    let _ = f.write_all(&v.to_le_bytes());
}

#[inline]
fn read_i32(f: &mut File, dst: &mut i32) {
    let mut b = [0u8; 4];
    if f.read_exact(&mut b).is_ok() {
        *dst = i32::from_le_bytes(b);
    }
}

#[no_mangle]
pub extern "C" fn save_options() {
    unsafe {
        let Ok(mut f) = File::create("conflict.dat") else {
            return;
        };
        write_i32(&mut f, dd_usealpha);
        write_i32(&mut f, dd_usesysmem);
        write_i32(&mut f, dd_maxtile);
        let _ = f.write_all(&*(&raw const crate::net::username));
        if save_pwd != 0 {
            let _ = f.write_all(&*(&raw const crate::net::password));
        } else {
            let _ = f.write_all(&[0u8; 16]);
        }
        write_i32(&mut f, save_pwd);
        write_i32(&mut f, opt_res);
        write_i32(&mut f, reduce_light);
        write_i32(&mut f, reduce_anim);
        write_i32(&mut f, shade_walls);
        write_i32(&mut f, shade_floor);
        write_i32(&mut f, largetext);
        write_i32(&mut f, enable_sound);
        let _ = f.write_all(&*(&raw const user_keys));
        write_i32(&mut f, backup_server);
        write_i32(&mut f, newlight);
    }
}

#[no_mangle]
pub extern "C" fn load_options() {
    unsafe {
        if let Ok(mut vf) = File::open("vendor.dat") {
            let mut s = String::new();
            if vf.read_to_string(&mut s).is_ok() {
                vendor = s.trim().parse::<i32>().unwrap_or(0);
            }
        }

        // Enforce modern engine quality defaults
        dd_usealpha = 1;
        reduce_light = 0;
        reduce_anim = 0;
        shade_walls = 1;
        shade_floor = 1;
        largetext = 0;
        newlight = 1;

        if let Ok(mut f) = File::open("conflict.dat") {
            let mut v = 0i32;
            read_i32(&mut f, &mut v); dd_usealpha = v;
            read_i32(&mut f, &mut v); dd_usesysmem = v;
            read_i32(&mut f, &mut v); dd_maxtile = v;
            let _ = f.read_exact(&mut *(&raw mut crate::net::username));
            let _ = f.read_exact(&mut *(&raw mut crate::net::password));
            read_i32(&mut f, &mut v); save_pwd = v;
            read_i32(&mut f, &mut v); opt_res = v;
            read_i32(&mut f, &mut v); reduce_light = v;
            read_i32(&mut f, &mut v); reduce_anim = v;
            read_i32(&mut f, &mut v); shade_walls = v;
            read_i32(&mut f, &mut v); shade_floor = v;
            read_i32(&mut f, &mut v); largetext = v;
            read_i32(&mut f, &mut v); enable_sound = v;
            let _ = f.read_exact(&mut *(&raw mut user_keys));
            read_i32(&mut f, &mut v); backup_server = 0;
            read_i32(&mut f, &mut v); newlight = v;

            dd_usealpha = 1;
            reduce_light = 0;
            reduce_anim = 0;
            shade_walls = 1;
            shade_floor = 1;
            largetext = 0;
            newlight = 1;
        }

        hd_launcher_load_prefs(
            (*(&raw mut crate::net::username)).as_mut_ptr() as *mut c_char,
            40,
            (*(&raw mut crate::net::password)).as_mut_ptr() as *mut c_char,
            16,
            (*(&raw mut launcher_server)).as_mut_ptr() as *mut c_char,
            80,
            &raw mut dd_windowed,
            &raw mut crate::hd_widescreen,
            &raw mut enable_sound,
            &raw mut save_pwd,
        );
    }
}
