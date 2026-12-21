//! Pixel color pipeline (`irgb_blend`, `shine_pix`, `colorize_pix`, `colorbalance`)
//! and `dd_copysprite*` convenience wrappers.
//! Direct ABI-compatible port of the corresponding functions in `Astonia_3_Client/moac/dd.c`.

use crate::display::cache::{dd_copysprite_fx, CACHE};

use crate::game::overlays::CDdfx;

const DDFX_NLIGHT: i8 = 15;

const REDCOL: f64 = 0.40;
const GREENCOL: f64 = 0.70;
const BLUECOL: f64 = 0.70;

#[inline]
const fn iget_r(c: u16) -> i32 {
    ((c >> 10) & 31) as i32
}

#[inline]
const fn iget_g(c: u16) -> i32 {
    ((c >> 5) & 31) as i32
}

#[inline]
const fn iget_b(c: u16) -> i32 {
    (c & 31) as i32
}

#[inline]
const fn irgb(r: i32, g: i32, b: i32) -> u16 {
    (((r) << 10) | ((g) << 5) | (b)) as u16
}


pub fn shine_pix(mut irgb_val: u16, shine: u16) -> u16 {
    unsafe {
        if irgb_val == CACHE.rgbcolorkey {
            return irgb_val;
        }
        let s = shine as f64;
        let mut r = iget_r(irgb_val) as f64 / 15.5;
        let mut g = iget_g(irgb_val) as f64 / 15.5;
        let mut b = iget_b(irgb_val) as f64 / 15.5;

        r = ((r * r * r * r) * s + r * (100.0 - s)) / 200.0;
        g = ((g * g * g * g) * s + g * (100.0 - s)) / 200.0;
        b = ((b * b * b * b) * s + b * (100.0 - s)) / 200.0;

        if r > 1.0 {
            r = 1.0;
        }
        if g > 1.0 {
            g = 1.0;
        }
        if b > 1.0 {
            b = 1.0;
        }

        irgb_val = irgb((r * 31.0) as i32, (g * 31.0) as i32, (b * 31.0) as i32);
        if irgb_val == CACHE.rgbcolorkey {
            irgb_val.wrapping_sub(1)
        } else {
            irgb_val
        }
    }
}

pub fn colorize_pix(irgb_val: u16, c1v: u16, c2v: u16, c3v: u16) -> i32 {
    unsafe {
        if irgb_val == CACHE.rgbcolorkey {
            return irgb_val as i32;
        }
        let mut rf = iget_r(irgb_val) as f64 / 32.0;
        let mut gf = iget_g(irgb_val) as f64 / 32.0;
        let mut bf = iget_b(irgb_val) as f64 / 32.0;
        let mut c1 = 0.0f64;
        let mut c2 = 0.0f64;
        let mut c3 = 0.0f64;
        let mut shine = 0.0f64;

        let m = rf.max(gf).max(bf) + 0.000001;
        let (rm, gm, bm) = (rf / m, gf / m, bf / m);
        if c1v != 0 && gm > 0.99 && rm < GREENCOL && bm < GREENCOL {
            c1 = gf - bf.max(rf);
            if (c1v & 0x8000) != 0 {
                shine += gm - rm.max(bm);
            }
            gf -= c1;
        }

        let m = rf.max(gf).max(bf) + 0.000001;
        let (rm, gm, bm) = (rf / m, gf / m, bf / m);
        if c2v != 0 && bm > 0.99 && rm < BLUECOL && gm < BLUECOL {
            c2 = bf - rf.max(gf);
            if (c2v & 0x8000) != 0 {
                shine += bm - rm.max(gm);
            }
            bf -= c2;
        }

        let m = rf.max(gf).max(bf) + 0.000001;
        let (rm, gm, bm) = (rf / m, gf / m, bf / m);
        if c3v != 0 && rm > 0.99 && gm < REDCOL && bm < REDCOL {
            c3 = rf - gf.max(bf);
            if (c3v & 0x8000) != 0 {
                shine += rm - gm.max(bm);
            }
            rf -= c3;
        }

        rf = rf.max(0.0);
        gf = gf.max(0.0);
        bf = bf.max(0.0);

        let r = (2.0 * c1 * iget_r(c1v) as f64
            + 2.0 * c2 * iget_r(c2v) as f64
            + 2.0 * c3 * iget_r(c3v) as f64
            + rf * 31.0)
            .min(31.0) as i32;
        let g = (2.0 * c1 * iget_g(c1v) as f64
            + 2.0 * c2 * iget_g(c2v) as f64
            + 2.0 * c3 * iget_g(c3v) as f64
            + gf * 31.0)
            .min(31.0) as i32;
        let b = (2.0 * c1 * iget_b(c1v) as f64
            + 2.0 * c2 * iget_b(c2v) as f64
            + 2.0 * c3 * iget_b(c3v) as f64
            + bf * 31.0)
            .min(31.0) as i32;

        let mut out = irgb(r, g, b);
        if shine > 0.1 {
            out = shine_pix(out, (shine * 50.0) as u16);
        }
        if out == CACHE.rgbcolorkey {
            out.wrapping_sub(1) as i32
        } else {
            out as i32
        }
    }
}

pub fn colorbalance(
    irgb_val: u16,
    mut cr: i8,
    mut cg: i8,
    cb: i8,
    light: i8,
    sat: i8,
) -> u16 {
    unsafe {
        if irgb_val == CACHE.rgbcolorkey {
            return irgb_val;
        }
        let mut r = iget_r(irgb_val) * 8;
        let mut g = iget_g(irgb_val) * 8;
        let mut b = iget_b(irgb_val) * 8;

        if light != 0 {
            let l = light as i32;
            r += l;
            g += l;
            b += l;
        }

        if sat != 0 {
            let s = sat as i32;
            let grey = (r + g + b) / 3;
            r = ((r * (20 - s)) + (grey * s)) / 20;
            g = ((g * (20 - s)) + (grey * s)) / 20;
            b = ((b * (20 - s)) + (grey * s)) / 20;
        }

        // Preserve original C colorbalance scaling (`cg*=0.75` applied twice, `cb` unscaled).
        cr = (cr as f64 * 0.75) as i8;
        cg = (cg as f64 * 0.75) as i8;
        cg = (cg as f64 * 0.75) as i8;

        let cr_i = cr as i32;
        let cg_i = cg as i32;
        let cb_i = cb as i32;
        r += cr_i;
        g -= cr_i / 2;
        b -= cr_i / 2;
        r -= cg_i / 2;
        g += cg_i;
        b -= cg_i / 2;
        r -= cb_i / 2;
        g -= cb_i / 2;
        b += cb_i;

        if r < 0 {
            r = 0;
        }
        if g < 0 {
            g = 0;
        }
        if b < 0 {
            b = 0;
        }
        if r > 255 {
            g += (r - 255) / 2;
            b += (r - 255) / 2;
            r = 255;
        }
        if g > 255 {
            r += (g - 255) / 2;
            b += (g - 255) / 2;
            g = 255;
        }
        if b > 255 {
            r += (b - 255) / 2;
            g += (b - 255) / 2;
            b = 255;
        }
        if r > 255 {
            r = 255;
        }
        if g > 255 {
            g = 255;
        }
        if b > 255 {
            b = 255;
        }

        let out = irgb(r / 8, g / 8, b / 8);
        if out == CACHE.rgbcolorkey {
            out.wrapping_sub(1)
        } else {
            out
        }
    }
}

#[inline]
fn zero_ddfx() -> CDdfx {
    CDdfx {
        sprite: 0,
        sink: 0,
        scale: 100,
        cr: 0,
        cg: 0,
        cb: 0,
        clight: 0,
        sat: 0,
        c1: 0,
        c2: 0,
        c3: 0,
        shine: 0,
        light: 0,
        freeze: 0,
        grid: 0,
        ml: 0,
        ll: 0,
        rl: 0,
        ul: 0,
        dl: 0,
        align: 0,
        clipsx: 0,
        clipex: 0,
        clipsy: 0,
        clipey: 0,
    }
}

pub fn dd_copysprite(sprite: i32, scrx: i32, scry: i32, light: i32, align: i32) {
    let mut ddfx = zero_ddfx();
    ddfx.sprite = sprite;
    ddfx.light = DDFX_NLIGHT;
    ddfx.align = align as i8;
    let l = light as i8;
    ddfx.ml = l;
    ddfx.ll = l;
    ddfx.rl = l;
    ddfx.ul = l;
    ddfx.dl = l;
    dd_copysprite_fx(&mut ddfx, scrx, scry);
}
