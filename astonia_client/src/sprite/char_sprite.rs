//! Character sprite number resolution, scaling, and palette/colorization table (`trans_charno`).
//! Extracted from `sprite.rs`.

use super::irgb;
use crate::app::APP;
use crate::net::SYNC;

#[derive(Default)]
pub struct CharSpriteOut {
    pub scale: i32,
    pub cr: i32,
    pub cg: i32,
    pub cb: i32,
    pub light: i32,
    pub sat: i32,
    pub c1: i32,
    pub c2: i32,
    pub c3: i32,
    pub shine: i32,
}

pub fn trans_charno(mut csprite: i32, out: Option<&mut CharSpriteOut>) -> i32 {
    let mut scale: i32 = 100;
    let mut cr: i32 = 0;
    let mut cg: i32 = 0;
    let mut cb: i32 = 0;
    let mut light: i32 = 0;
    let mut sat: i32 = 0;
    let mut c1: i32 = 0;
    let mut c2: i32 = 0;
    let mut c3: i32 = 0;
    let mut shine: i32 = 0;
    let mut helper: i32 = 0;
    let _ = helper;

    match csprite {
        121 => {
            csprite = 8;
            scale = 105;
        }
        122 => {
            csprite = 8;
            scale = 110;
        }
        123 => {
            csprite = 8;
            scale = 115;
        }
        124 => {
            csprite = 8;
            scale = 120;
        }
        125 => {
            csprite = 16;
            scale = 100;
            cb = 50;
        }
        126 => {
            csprite = 16;
            scale = 100;
            cr = 50;
        }
        127 => {
            csprite = 16;
            scale = 120;
        }
        134 => {
            csprite = 21;
            scale = 60;
            light = -50;
            cg = 80;
        }
        135 => {
            csprite = 22;
            scale = 75;
        }
        136 => {
            csprite = 22;
            scale = 100;
        }
        137 => {
            csprite = 22;
            scale = 100;
        }
        138 => {
            csprite = 22;
            scale = 110;
        }
        139 => {
            csprite = 22;
            scale = 125;
        }
        140 => {
            csprite = 13;
            scale = 90;
            c3 = 0x001f;
        }
        141 => {
            csprite = 13;
            scale = 105;
            c3 = 0x03700;
        }
        142 => {
            csprite = 13;
            scale = 95;
            c3 = 0x7c1f;
        }
        143 => {
            csprite = 4;
            scale = 90;
            c3 = 0x001f;
        }
        144 => {
            csprite = 4;
            scale = 105;
            c3 = 0x03700;
        }
        145 => {
            csprite = 4;
            scale = 95;
            c3 = 0x7c1f;
        }
        146 => {
            csprite = 2;
            c1 = 0x4108;
            c2 = 0x1884;
            c3 = 0x2884;
        }
        147 => {
            csprite = 4;
            c1 = 0x1092;
            c2 = 0x49c8;
            c3 = 0x1092;
        }
        148 => {
            csprite = 1;
            c1 = 0x2108;
            c2 = 0x6284;
            c3 = 0x318C;
        }
        149 => {
            csprite = 2;
            c1 = 0x4108;
            c2 = 0x1884;
            c3 = 0x2884;
        }
        150 => {
            csprite = 3;
            c1 = 0x4252;
            c2 = 0x40C6;
            c3 = 0x294A;
        }
        151 => {
            csprite = 2;
            c1 = 0x4863;
            c2 = 0x5A44;
            c3 = 0x5a44;
        }
        152 => {
            csprite = 1;
            c1 = 0x18c6;
            c2 = 0x3104;
            c3 = 0x2108;
        }
        153 => {
            csprite = 2;
            c1 = 0x1098;
            c2 = 0x3104;
            c3 = 0x1090;
        }
        154 => {
            csprite = 29;
            scale = 95;
            sat = 10;
            cr = 50;
        }
        155 => {
            csprite = 29;
            sat = 10;
            cr = 70;
        }
        156 => {
            csprite = 30;
        }
        157 => {
            csprite = 39;
            helper = SYNC.with_borrow(|s| s.tick) & 31;
            if helper > 15 {
                helper = 32 - helper;
            }
            if APP.with_borrow(|app| app.reduce_anim != 0) {
                helper = 16;
            }
            sat = 5;
            light = -80;
            cr = 60 + helper * 3;
        }
        158 => {
            csprite = 2;
            c1 = 0x108c;
            c2 = 0x3d88;
            c3 = 0x108c;
        }
        159 => {
            csprite = 4;
            c1 = 0x108c;
            c2 = 0x3d88;
            c3 = 0x108c;
        }
        160 => {
            csprite = 2;
            c1 = 0x108c;
            c2 = 0x48c0;
            c3 = 0x3842;
        }
        161 => {
            csprite = 4;
            c1 = 0x108c;
            c2 = 0x48c0;
            c3 = 0x3842;
        }
        162 => {
            csprite = 2;
            c1 = 0x108c;
            c2 = 0x4a04;
            c3 = 0x3842;
        }
        163 => {
            csprite = 4;
            c1 = 0x108c;
            c2 = 0x4a04;
            c3 = 0x3842;
        }
        164 => {
            csprite = 2;
            c1 = 0x2188;
            c2 = 0x18c6;
            c3 = 0x1204;
        }
        165 => {
            csprite = 4;
            c1 = 0x2188;
            c2 = 0x18c6;
            c3 = 0x1204;
        }
        166 => {
            csprite = 2;
            c1 = 0x2188;
            c2 = 0x4a04;
            c3 = 0x1204;
        }
        167 => {
            csprite = 4;
            c1 = 0x2188;
            c2 = 0x4a04;
            c3 = 0x1204;
        }
        168 => {
            csprite = 2;
            c1 = 0x2188;
            c2 = 0x3d88;
            c3 = 0x3842;
        }
        169 => {
            csprite = 4;
            c1 = 0x2188;
            c2 = 0x3d88;
            c3 = 0x3842;
        }
        170 => {
            csprite = 2;
            c1 = 0x4a52;
            c2 = 0x18c6;
            c3 = 0x2108;
        }
        171 => {
            csprite = 4;
            c1 = 0x4a52;
            c2 = 0x18c6;
            c3 = 0x2108;
        }
        173 => {
            csprite = 8;
            scale = 110;
            cr = 50;
        }
        174 => {
            csprite = 8;
            scale = 110;
            cb = 50;
        }
        176 => {
            csprite = 1;
            c1 = 0x18cc;
            c2 = 0x5a68;
            c3 = 0x5ad6;
        }
        177 => {
            csprite = 3;
            c1 = 0x18cc;
            c2 = 0x5a68;
            c3 = 0x5ad6;
        }
        178 => {
            csprite = 1;
            c1 = 0x5294;
            c2 = 0x14a5;
            c3 = 0x108c;
        }
        179 => {
            csprite = 3;
            c1 = 0x5294;
            c2 = 0x14a5;
            c3 = 0x108c;
        }
        180 => {
            csprite = 1;
            c1 = 0x481c;
            c2 = 0x394a;
            c3 = 0x3084;
        }
        181 => {
            csprite = 3;
            c1 = 0x481c;
            c2 = 0x394a;
            c3 = 0x3084;
        }
        182 => {
            csprite = 1;
            c1 = 0x18cc;
            c2 = 0x394a;
            c3 = 0x5ad6;
        }
        183 => {
            csprite = 3;
            c1 = 0x18cc;
            c2 = 0x394a;
            c3 = 0x5ad6;
        }
        184 => {
            csprite = 1;
            c1 = 0x5294;
            c2 = 0x5a68;
            c3 = 0x108c;
        }
        185 => {
            csprite = 3;
            c1 = 0x5294;
            c2 = 0x5a68;
            c3 = 0x108c;
        }
        186 => {
            csprite = 1;
            c1 = 0x481c;
            c2 = 0x14a5;
            c3 = 0x3084;
        }
        187 => {
            csprite = 3;
            c1 = 0x481c;
            c2 = 0x14a5;
            c3 = 0x3084;
        }
        188 => {
            csprite = 1;
            c1 = 0x320c;
            c2 = 0x4944;
            c3 = 0x4084;
        }
        189 => {
            csprite = 3;
            c1 = 0x320c;
            c2 = 0x4944;
            c3 = 0x4084;
        }
        190 => {
            csprite = 33;
            cr = 50;
        }
        200 => {
            csprite = 54;
            c1 = 0x3def;
            c2 = 0x0300;
            c3 = 0x4108;
        }
        201 => {
            csprite = 59;
            c1 = 0x4042;
            c2 = 0x2118;
            c3 = 0x4210;
        }
        202 => {
            csprite = 47;
            c1 = 0x1204;
            c2 = 0x1184;
            c3 = 0x1CE7;
        }
        203 => {
            csprite = 47;
            c1 = 0x2308;
            c2 = 0x4310;
            c3 = 0x3108;
        }
        204 => {
            csprite = 55;
            c1 = 0x6050;
            c2 = 0x0858;
            c3 = 0x0858;
        }
        205 => {
            csprite = 49;
            c1 = 0x3def;
            c2 = 0x294a;
            c3 = 0x5220;
        }
        206 => {
            csprite = 52;
            c1 = 0x4980;
            c2 = 0x4a40;
            c3 = 0x0000;
        }
        207 => {
            csprite = 54;
            c1 = 0x3def;
            c2 = 0x294a;
            c3 = 0x5220;
        }
        208 => {
            csprite = 49;
            c1 = 0x70e7;
            c2 = 0x4084;
            c3 = 0x730c;
        }
        209 => {
            csprite = 49;
            c1 = 0x2884;
            c2 = 0x2884;
            c3 = 0x1ce7;
        }
        210 => {
            csprite = 49;
            c1 = 0x21c8;
            c2 = 0x4108;
            c3 = 0x59e7;
        }
        211 => {
            csprite = 49;
            c1 = 0x21c8;
            c2 = 0x4108;
            c3 = 0x4948;
        }
        212 => {
            csprite = 49;
            c1 = 0x21c8;
            c2 = 0x4108;
            c3 = 0x14a5;
        }
        213 => {
            csprite = 57;
            c1 = 0x739c;
            c2 = 0x739c;
            c3 = 0x1ce7;
        }
        214 => {
            csprite = 57;
            c1 = 0x5294;
            c2 = 0x5294;
            c3 = 0x3d47;
        }
        215 => {
            csprite = 49;
            c1 = 0x5294;
            c2 = 0x5294;
            c3 = 0x3d47;
        }
        216 => {
            csprite = 43;
            light = 40;
        }
        217 => {
            csprite = 43;
            light = 40;
            cr = 10;
        }
        218 => {
            csprite = 43;
            light = 40;
            cb = 10;
        }
        219 => {
            csprite = 43;
            light = 40;
            cg = 10;
        }
        220 => {
            csprite = 36;
            light = -10;
            cg = 20;
            scale = 90;
        }
        221 => {
            csprite = 36;
            light = -10;
            cg = 20;
            scale = 100;
        }
        222 => {
            csprite = 36;
            light = -10;
            cg = 20;
            scale = 110;
        }
        223 => {
            csprite = 35;
            cg = 10;
            scale = 90;
        }
        224 => {
            csprite = 35;
            cg = 10;
            scale = 100;
        }
        225 => {
            csprite = 35;
            cg = 10;
            scale = 110;
        }
        226 => {
            csprite = 42;
            sat = 15;
            cb = 60;
            light = 100;
            scale = 110;
        }
        227 => {
            csprite = 39;
            sat = 12;
            cb = 15;
            light = 30;
            scale = 110;
        }
        228 => {
            csprite = 44;
            sat = 15;
            cb = 60;
            light = 100;
        }
        229 => {
            csprite = 59;
            c1 = 0x5000;
            c2 = 0x3ca5;
            c3 = 0x5294;
        }
        230 => {
            csprite = 47;
            c1 = 0x5000;
            c2 = 0x3ca5;
            c3 = 0x5294;
        }
        231 => {
            csprite = 47;
            c1 = 0x21e8;
            c2 = 0x1144;
            c3 = 0x1ce7;
            scale = 95;
        }
        232 => {
            csprite = 47;
            c1 = 0x3c05;
            c2 = 0x6012;
            c3 = 0x5ad6;
        }
        233 => {
            csprite = 47;
            c1 = 0x6fb7;
            c2 = 0x2110;
            c3 = 0x5ad6;
        }
        234 => {
            csprite = 54;
            c1 = 0x6fb7;
            c2 = 0x2110;
            c3 = 0x5ad6;
        }
        235 => {
            csprite = 55;
            c1 = irgb(31, 0, 0);
            c2 = irgb(31, 0, 0);
            c3 = 0x5ad6;
        }
        236 => {
            csprite = 55;
            c1 = irgb(0, 31, 0);
            c2 = irgb(0, 31, 0);
            c3 = 0x5ad6;
        }
        237 => {
            csprite = 55;
            c1 = irgb(0, 0, 31);
            c2 = irgb(0, 0, 31);
            c3 = 0x5ad6;
        }
        238 => {
            csprite = 55;
            c1 = irgb(31, 31, 0);
            c2 = irgb(31, 31, 0);
            c3 = 0x5ad6;
        }
        239 => {
            csprite = 55;
            c1 = irgb(31, 0, 31);
            c2 = irgb(31, 0, 31);
            c3 = 0x5ad6;
        }
        240 => {
            csprite = 55;
            c1 = irgb(0, 31, 31);
            c2 = irgb(0, 31, 31);
            c3 = 0x5ad6;
        }
        241 => {
            csprite = 55;
            c1 = irgb(31, 16, 16);
            c2 = irgb(31, 16, 16);
            c3 = 0x5ad6;
        }
        242 => {
            csprite = 55;
            c1 = irgb(16, 16, 31);
            c2 = irgb(16, 16, 31);
            c3 = 0x5ad6;
        }
        243 => {
            csprite = 33;
            sat = 20;
            light = 0;
            shine = 0;
            scale = 80;
        }
        244 => {
            csprite = 33;
            sat = 20;
            light = 10;
            shine = 10;
            scale = 85;
        }
        245 => {
            csprite = 33;
            sat = 20;
            light = 20;
            shine = 20;
            scale = 90;
        }
        246 => {
            csprite = 33;
            sat = 20;
            light = 30;
            shine = 30;
            scale = 95;
        }
        247 => {
            csprite = 33;
            sat = 20;
            light = 40;
            shine = 40;
            scale = 100;
        }
        248 => {
            csprite = 33;
            sat = 20;
            light = 50;
            shine = 50;
            scale = 105;
        }
        249 => {
            csprite = 33;
            sat = 20;
            light = 60;
            shine = 60;
            scale = 110;
        }
        250 => {
            csprite = 33;
            sat = 20;
            light = 70;
            shine = 70;
            scale = 115;
        }
        251 => {
            csprite = 33;
            sat = 20;
            light = 35;
            shine = 35;
            scale = 80;
            cr = 50;
            cg = 50;
        }
        252 => {
            csprite = 33;
            sat = 20;
            light = 40;
            shine = 40;
            scale = 85;
            cr = 50;
            cg = 50;
        }
        253 => {
            csprite = 33;
            sat = 20;
            light = 45;
            shine = 45;
            scale = 90;
            cr = 50;
            cg = 50;
        }
        254 => {
            csprite = 33;
            sat = 20;
            light = 50;
            shine = 50;
            scale = 95;
            cr = 50;
            cg = 50;
        }
        255 => {
            csprite = 33;
            sat = 20;
            light = 55;
            shine = 55;
            scale = 100;
            cr = 50;
            cg = 50;
        }
        256 => {
            csprite = 33;
            sat = 20;
            light = 60;
            shine = 60;
            scale = 105;
            cr = 50;
            cg = 50;
        }
        257 => {
            csprite = 33;
            sat = 20;
            light = 65;
            shine = 65;
            scale = 110;
            cr = 50;
            cg = 50;
        }
        258 => {
            csprite = 33;
            sat = 20;
            light = 70;
            shine = 70;
            scale = 115;
            cr = 50;
            cg = 50;
        }
        259 => {
            csprite = 55;
            c1 = irgb(24, 8, 8);
            c2 = irgb(24, 8, 8);
            c3 = 0x5ad6;
        }
        260 => {
            csprite = 55;
            c1 = irgb(8, 24, 8);
            c2 = irgb(8, 24, 8);
            c3 = 0x5ad6;
        }
        261 => {
            csprite = 55;
            c1 = irgb(8, 8, 24);
            c2 = irgb(8, 8, 24);
            c3 = 0x5ad6;
        }
        262 => {
            csprite = 55;
            c1 = irgb(24, 24, 8);
            c2 = irgb(24, 24, 8);
            c3 = 0x5ad6;
        }
        263 => {
            csprite = 55;
            c1 = irgb(24, 8, 24);
            c2 = irgb(24, 8, 24);
            c3 = 0x5ad6;
        }
        264 => {
            csprite = 55;
            c1 = irgb(8, 24, 24);
            c2 = irgb(8, 24, 24);
            c3 = 0x5ad6;
        }
        265 => {
            csprite = 55;
            c1 = irgb(24, 24, 24);
            c2 = irgb(24, 24, 24);
            c3 = 0x5ad6;
        }
        266 => {
            csprite = 55;
            c1 = irgb(16, 16, 16);
            c2 = irgb(16, 16, 16);
            c3 = 0x5ad6;
        }
        267 => {
            csprite = 50;
            c1 = irgb(31, 0, 0);
            c2 = irgb(31, 0, 0);
            c3 = 0x5ad6;
        }
        268 => {
            csprite = 50;
            c1 = irgb(0, 31, 0);
            c2 = irgb(0, 31, 0);
            c3 = 0x5ad6;
        }
        269 => {
            csprite = 50;
            c1 = irgb(0, 0, 31);
            c2 = irgb(0, 0, 31);
            c3 = 0x5ad6;
        }
        270 => {
            csprite = 50;
            c1 = irgb(31, 31, 0);
            c2 = irgb(31, 31, 0);
            c3 = 0x5ad6;
        }
        271 => {
            csprite = 50;
            c1 = irgb(31, 0, 31);
            c2 = irgb(31, 0, 31);
            c3 = 0x5ad6;
        }
        272 => {
            csprite = 50;
            c1 = irgb(0, 31, 31);
            c2 = irgb(0, 31, 31);
            c3 = 0x5ad6;
        }
        273 => {
            csprite = 50;
            c1 = irgb(31, 16, 16);
            c2 = irgb(31, 16, 16);
            c3 = 0x5ad6;
        }
        274 => {
            csprite = 50;
            c1 = irgb(16, 16, 31);
            c2 = irgb(16, 16, 31);
            c3 = 0x5ad6;
        }
        275 => {
            csprite = 50;
            c1 = irgb(24, 8, 8);
            c2 = irgb(24, 8, 8);
            c3 = 0x5ad6;
        }
        276 => {
            csprite = 50;
            c1 = irgb(8, 24, 8);
            c2 = irgb(8, 24, 8);
            c3 = 0x5ad6;
        }
        277 => {
            csprite = 50;
            c1 = irgb(8, 8, 24);
            c2 = irgb(8, 8, 24);
            c3 = 0x5ad6;
        }
        278 => {
            csprite = 50;
            c1 = irgb(24, 24, 8);
            c2 = irgb(24, 24, 8);
            c3 = 0x5ad6;
        }
        279 => {
            csprite = 50;
            c1 = irgb(24, 8, 24);
            c2 = irgb(24, 8, 24);
            c3 = 0x5ad6;
        }
        280 => {
            csprite = 50;
            c1 = irgb(8, 24, 24);
            c2 = irgb(8, 24, 24);
            c3 = 0x5ad6;
        }
        281 => {
            csprite = 50;
            c1 = irgb(24, 24, 24);
            c2 = irgb(24, 24, 24);
            c3 = 0x5ad6;
        }
        282 => {
            csprite = 50;
            c1 = irgb(16, 16, 16);
            c2 = irgb(16, 16, 16);
            c3 = 0x5ad6;
        }
        283 => {
            csprite = 51;
            c1 = irgb(31, 0, 0);
            c2 = irgb(31, 0, 0);
            c3 = 0x5ad6;
        }
        284 => {
            csprite = 51;
            c1 = irgb(0, 31, 0);
            c2 = irgb(0, 31, 0);
            c3 = 0x5ad6;
        }
        285 => {
            csprite = 51;
            c1 = irgb(0, 0, 31);
            c2 = irgb(0, 0, 31);
            c3 = 0x5ad6;
        }
        286 => {
            csprite = 51;
            c1 = irgb(31, 31, 0);
            c2 = irgb(31, 31, 0);
            c3 = 0x5ad6;
        }
        287 => {
            csprite = 51;
            c1 = irgb(31, 0, 31);
            c2 = irgb(31, 0, 31);
            c3 = 0x5ad6;
        }
        288 => {
            csprite = 51;
            c1 = irgb(0, 31, 31);
            c2 = irgb(0, 31, 31);
            c3 = 0x5ad6;
        }
        289 => {
            csprite = 51;
            c1 = irgb(31, 16, 16);
            c2 = irgb(31, 16, 16);
            c3 = 0x5ad6;
        }
        290 => {
            csprite = 51;
            c1 = irgb(16, 16, 31);
            c2 = irgb(16, 16, 31);
            c3 = 0x5ad6;
        }
        291 => {
            csprite = 51;
            c1 = irgb(24, 8, 8);
            c2 = irgb(24, 8, 8);
            c3 = 0x5ad6;
        }
        292 => {
            csprite = 51;
            c1 = irgb(8, 24, 8);
            c2 = irgb(8, 24, 8);
            c3 = 0x5ad6;
        }
        293 => {
            csprite = 51;
            c1 = irgb(8, 8, 24);
            c2 = irgb(8, 8, 24);
            c3 = 0x5ad6;
        }
        294 => {
            csprite = 51;
            c1 = irgb(24, 24, 8);
            c2 = irgb(24, 24, 8);
            c3 = 0x5ad6;
        }
        295 => {
            csprite = 51;
            c1 = irgb(24, 8, 24);
            c2 = irgb(24, 8, 24);
            c3 = 0x5ad6;
        }
        296 => {
            csprite = 51;
            c1 = irgb(8, 24, 24);
            c2 = irgb(8, 24, 24);
            c3 = 0x5ad6;
        }
        297 => {
            csprite = 51;
            c1 = irgb(24, 24, 24);
            c2 = irgb(24, 24, 24);
            c3 = 0x5ad6;
        }
        298 => {
            csprite = 51;
            c1 = irgb(16, 16, 16);
            c2 = irgb(16, 16, 16);
            c3 = 0x5ad6;
        }
        299 => {
            csprite = 8;
            cg = 5;
            light = -80;
            shine = 70;
        }
        300 => {
            csprite = 24;
            cr = 20;
            cg = 20;
            light = 10;
            scale = 80;
        }
        301 => {
            csprite = 24;
            cr = 25;
            light = -40;
            shine = 0;
        }
        302 => {
            csprite = 24;
            sat = 8;
            light = 20;
            scale = 105;
        }
        303 => {
            csprite = 24;
            cg = 10;
            light = -20;
            shine = 10;
            scale = 110;
        }
        304 => {
            csprite = 24;
            cg = 10;
            light = -20;
            shine = 25;
            scale = 150;
        }
        305 => {
            csprite = 58;
            c1 = irgb(16, 16, 31);
            c2 = irgb(4, 4, 12);
            c3 = irgb(28, 24, 0);
        }
        306 => {
            csprite = 12;
            sat = 10;
            light = 30;
        }
        307 => {
            csprite = 19;
            sat = 8;
            cr = 15;
            light = 15;
            scale = 120;
        }
        308 => {
            csprite = 21;
            cg = 120;
            light = -125;
            scale = 80;
        }
        309 => {
            csprite = 21;
            cg = 120;
            light = -125;
            scale = 120;
        }
        310 => {
            csprite = 40;
            cg = 40;
            light = -10;
        }
        311 => {
            csprite = 46;
            c1 = 0x41aa;
            c2 = 0x360a;
            c3 = 0x7f92;
            scale = 80;
            shine = 25;
        }
        312 => {
            csprite = 53;
            c1 = 0x41aa;
            c2 = 0x360a;
            c3 = 0x7f92;
        }
        313 => {
            csprite = 58;
            c1 = irgb(18, 18, 18);
            c2 = irgb(22, 22, 22);
            c3 = irgb(12, 7, 6);
        }
        314 => {
            csprite = 13;
            c3 = 0x3def;
        }
        315 => {
            csprite = 54;
            c1 = 0x7380;
            c2 = 0x739c;
        }
        316 => {
            csprite = 59;
            c1 = 0x7380;
            c2 = 0x739c;
            c3 = 0x739c;
        }
        317 => {
            csprite = 113;
            c1 = 0x4829;
            c2 = 0x18EF;
            c3 = 0x6646;
        }
        318 => {
            csprite = 111;
            c1 = 0x4829;
            c2 = 0x18EF;
            c3 = 0x6646;
        }
        319 => {
            csprite = 30;
            light = -50;
            cg = 40;
        }
        320 => {
            csprite = 49;
            c1 = 0x2421;
            c2 = 0x3C22;
            c3 = 0x6646;
        }
        321 => {
            csprite = 49;
            c1 = 0x3031;
            c2 = 0x2837;
            c3 = 0x1C42;
        }
        322 => {
            csprite = 41;
            cr = 10;
            scale = 110;
        }
        323 => {
            csprite = 41;
            cr = 10;
            scale = 120;
        }
        324 => {
            csprite = 13;
            c3 = 0x6E82;
            cg = 70;
            light = -10;
        }
        325 => {
            csprite = 9;
            cg = 20;
            scale = 110;
            light = -10;
        }
        326 => {
            csprite = 9;
            cr = 20;
            scale = 110;
            light = -10;
        }
        327 => {
            csprite = 9;
            scale = 110;
            light = -10;
        }
        328 => {
            csprite = 21;
            cr = 120;
            cg = 60;
            light = -125;
        }
        329 => {
            csprite = 21;
            cr = 100;
            cg = 80;
            light = -125;
        }
        330 => {
            csprite = 21;
            cr = 120;
            cg = 30;
            light = -125;
        }
        331 => {
            csprite = 36;
            light = -10;
            cr = 20;
            scale = 100;
        }
        332 => {
            csprite = 43;
            light = 50;
            cr = 10;
            shine = 20;
        }
        333 => {
            csprite = 8;
            shine = 20;
            light = -20;
        }
        334 => {
            csprite = 43;
            light = 30;
            sat = 20;
        }
        335 => {
            csprite = 19;
            sat = 20;
            cr = 40;
            cg = 30;
            light = 40;
            scale = 95;
        }
        336 => {
            csprite = 19;
            sat = 20;
            cr = 40;
            cg = 35;
            light = 45;
        }
        337 => {
            csprite = 19;
            sat = 20;
            cr = 45;
            cg = 30;
            light = 20;
            scale = 105;
        }
        338 => {
            csprite = 19;
            sat = 20;
            light = 125;
            scale = 110;
        }
        339 => {
            csprite = 14;
            c1 = 0x2965;
            c2 = 0x318D;
            c3 = 0x4DC1;
        }
        340 => {
            csprite = 14;
            c1 = 0x2965;
            c2 = 0x318D;
            c3 = 0x1C41;
        }
        341 => {
            csprite = 11;
            c1 = 0x2165;
            c2 = 0x30A5;
            c3 = 0x1C41;
        }
        342 => {
            csprite = 11;
            c1 = 0x2172;
            c2 = 0x1C2E;
            c3 = 0x1C4E;
        }
        343 => {
            csprite = 11;
            c1 = 0x2172;
            c2 = 0x198A;
            c3 = 0x1C4E;
        }
        344 => {
            csprite = 48;
            c1 = 0x2A5F;
            c2 = 0x4A55;
            c3 = 0x3421;
        }
        345 => {
            csprite = 48;
            c1 = 0x52DF;
            c2 = 0x4A55;
            c3 = 0x3421;
        }
        346 => {
            csprite = 34;
            c1 = 0x7FFF;
            c2 = 0x56B5;
            c3 = 0x7FDF;
        }
        347 => {
            csprite = 34;
            c1 = 0x5C34;
            c2 = 0x3C54;
            c3 = 0x7FDF;
        }
        348 => {
            csprite = 34;
            c1 = 0x7329;
            c2 = 0x6681;
            c3 = 0x7FDF;
        }
        349 => {
            csprite = 34;
            c1 = 0x2C39;
            c2 = 0x1CEF;
            c3 = 0x7FDF;
        }
        350 => {
            csprite = 35;
            cr = 20;
            cb = 40;
            light = -20;
        }
        351 => {
            csprite = 100;
            c1 = 0x0819;
            c2 = 0x2014;
            c3 = 0x5E00;
        }
        352 => {
            csprite = 110;
            c1 = 0x0819;
            c2 = 0x2014;
            c3 = 0x5E00;
        }
        353 => {
            csprite = 35;
            sat = 20;
            cr = 40;
        }
        354 => {
            csprite = 35;
            sat = 20;
            cg = 40;
        }
        355 => {
            csprite = 35;
            sat = 20;
            cb = 40;
        }
        356 => {
            csprite = 35;
            sat = 20;
            cr = 40;
            cg = 40;
        }
        357 => {
            csprite = 35;
            sat = 20;
            light = 40;
        }
        360 => {
            csprite = 45;
            c1 = 0x0431;
            c2 = 0x2110;
            c3 = 0x6622;
        }
        361 => {
            csprite = 39;
            sat = 20;
            light = -50;
            cr = 30;
        }
        400 => {
            csprite = 16;
            scale = 180;
        }
        401 => {
            csprite = 22;
            c1 = 0x3D88;
            c2 = 0x3D46;
            c3 = 0x6A8C;
            scale = 96;
        }
        402 => {
            csprite = 22;
            c1 = 0x3D88;
            c2 = 0x2D26;
            c3 = 0x34E6;
            scale = 90;
        }
        403 => {
            csprite = 22;
            c1 = 0x3D88;
            c2 = 0x2D26;
            c3 = 0x4D50;
            scale = 96;
        }
        404 => {
            csprite = 22;
            c1 = 0x3D88;
            c2 = 0x2D26;
            c3 = 0x6F0F;
            scale = 100;
        }
        405 => {
            csprite = 22;
            c1 = 0x55A6;
            c2 = 0x1839;
            c3 = 0x5568;
            scale = 95;
        }
        406 => {
            csprite = 32;
            scale = 110;
        }
        407 => {
            csprite = 27;
            scale = 110;
        }
        408 => {
            csprite = 29;
            scale = 110;
        }
        409 => {
            csprite = 34;
            c1 = 0x7D31;
            c2 = 0x316B;
            c3 = 0x5568;
        }
        411 => {
            csprite = 34;
            c1 = 0x6E0C;
            c2 = 0x62B5;
            c3 = 0x5568;
        }
        412 => {
            csprite = 42;
            cr = 40;
            cg = 70;
            cb = 60;
        }
        410 => {
            csprite = 34;
            c1 = 0x7D21;
            c2 = 0x7BBC;
            c3 = 0x5568;
        }
        413 => {
            csprite = 48;
            c1 = 0x197A;
            c2 = 0x4A55;
            c3 = 0x3421;
        }
        414 => {
            csprite = 48;
            c1 = 0x7063;
            c2 = 0x4A55;
            c3 = 0x3421;
        }
        415 => {
            csprite = 48;
            c1 = 0x7F28;
            c2 = 0x7F28;
            c3 = 0x7F28;
        }
        416 => {
            csprite = 48;
            c1 = 0xFFFF;
            c2 = 0xFFFF;
            c3 = 0xFFFF;
        }
        417 => {
            csprite = 39;
            scale = 100;
        }
        418 => {
            csprite = 39;
            scale = 103;
        }
        419 => {
            csprite = 39;
            scale = 116;
        }
        420 => {
            csprite = 39;
            scale = 119;
        }
        421 => {
            csprite = 39;
            scale = 112;
        }
        422 => {
            csprite = 39;
            scale = 115;
        }
        423 => {
            csprite = 39;
            scale = 118;
        }
        424 => {
            csprite = 39;
            scale = 121;
        }
        425 => {
            csprite = 39;
            scale = 124;
        }
        426 => {
            csprite = 39;
            scale = 127;
        }
        500 => {
            csprite = 55;
            c1 = irgb(31, 24, 24);
            c2 = irgb(31, 24, 24);
            c3 = 0x5ad6;
        }
        501 => {
            csprite = 55;
            c1 = irgb(24, 31, 24);
            c2 = irgb(24, 31, 24);
            c3 = 0x5ad6;
        }
        502 => {
            csprite = 55;
            c1 = irgb(24, 24, 31);
            c2 = irgb(24, 24, 31);
            c3 = 0x5ad6;
        }
        503 => {
            csprite = 55;
            c1 = irgb(31, 31, 24);
            c2 = irgb(31, 31, 24);
            c3 = 0x5ad6;
        }
        504 => {
            csprite = 55;
            c1 = irgb(31, 24, 31);
            c2 = irgb(31, 24, 31);
            c3 = 0x5ad6;
        }
        505 => {
            csprite = 55;
            c1 = irgb(24, 31, 31);
            c2 = irgb(24, 31, 31);
            c3 = 0x5ad6;
        }
        506 => {
            csprite = 55;
            c1 = irgb(31, 8, 8);
            c2 = irgb(31, 8, 8);
            c3 = 0x5ad6;
        }
        507 => {
            csprite = 55;
            c1 = irgb(8, 8, 31);
            c2 = irgb(8, 8, 31);
            c3 = 0x5ad6;
        }
        508 => {
            csprite = 55;
            c1 = irgb(16, 8, 8);
            c2 = irgb(16, 8, 8);
            c3 = 0x5ad6;
        }
        509 => {
            csprite = 55;
            c1 = irgb(8, 16, 8);
            c2 = irgb(8, 16, 8);
            c3 = 0x5ad6;
        }
        510 => {
            csprite = 55;
            c1 = irgb(8, 8, 16);
            c2 = irgb(8, 8, 16);
            c3 = 0x5ad6;
        }
        511 => {
            csprite = 55;
            c1 = irgb(16, 16, 8);
            c2 = irgb(16, 16, 8);
            c3 = 0x5ad6;
        }
        512 => {
            csprite = 55;
            c1 = irgb(16, 8, 16);
            c2 = irgb(16, 8, 16);
            c3 = 0x5ad6;
        }
        513 => {
            csprite = 55;
            c1 = irgb(8, 16, 16);
            c2 = irgb(8, 16, 16);
            c3 = 0x5ad6;
        }
        514 => {
            csprite = 55;
            c1 = irgb(8, 31, 8);
            c2 = irgb(8, 31, 8);
            c3 = 0x5ad6;
        }
        515 => {
            csprite = 55;
            c1 = irgb(31, 8, 31);
            c2 = irgb(31, 8, 31);
            c3 = 0x5ad6;
        }
        516 => {
            csprite = 50;
            c1 = irgb(31, 24, 24);
            c2 = irgb(31, 24, 24);
            c3 = 0x5ad6;
        }
        517 => {
            csprite = 50;
            c1 = irgb(24, 31, 24);
            c2 = irgb(24, 31, 24);
            c3 = 0x5ad6;
        }
        518 => {
            csprite = 50;
            c1 = irgb(24, 24, 31);
            c2 = irgb(24, 24, 31);
            c3 = 0x5ad6;
        }
        519 => {
            csprite = 50;
            c1 = irgb(31, 31, 24);
            c2 = irgb(31, 31, 24);
            c3 = 0x5ad6;
        }
        520 => {
            csprite = 50;
            c1 = irgb(31, 24, 31);
            c2 = irgb(31, 24, 31);
            c3 = 0x5ad6;
        }
        521 => {
            csprite = 50;
            c1 = irgb(24, 31, 31);
            c2 = irgb(24, 31, 31);
            c3 = 0x5ad6;
        }
        522 => {
            csprite = 50;
            c1 = irgb(31, 8, 8);
            c2 = irgb(31, 8, 8);
            c3 = 0x5ad6;
        }
        523 => {
            csprite = 50;
            c1 = irgb(8, 8, 31);
            c2 = irgb(8, 8, 31);
            c3 = 0x5ad6;
        }
        524 => {
            csprite = 50;
            c1 = irgb(16, 8, 8);
            c2 = irgb(16, 8, 8);
            c3 = 0x5ad6;
        }
        525 => {
            csprite = 50;
            c1 = irgb(8, 16, 8);
            c2 = irgb(8, 16, 8);
            c3 = 0x5ad6;
        }
        526 => {
            csprite = 50;
            c1 = irgb(8, 8, 16);
            c2 = irgb(8, 8, 16);
            c3 = 0x5ad6;
        }
        527 => {
            csprite = 50;
            c1 = irgb(16, 16, 8);
            c2 = irgb(16, 16, 8);
            c3 = 0x5ad6;
        }
        528 => {
            csprite = 50;
            c1 = irgb(16, 8, 16);
            c2 = irgb(16, 8, 16);
            c3 = 0x5ad6;
        }
        529 => {
            csprite = 50;
            c1 = irgb(8, 16, 16);
            c2 = irgb(8, 16, 16);
            c3 = 0x5ad6;
        }
        530 => {
            csprite = 50;
            c1 = irgb(8, 31, 8);
            c2 = irgb(8, 31, 8);
            c3 = 0x5ad6;
        }
        531 => {
            csprite = 50;
            c1 = irgb(31, 8, 31);
            c2 = irgb(31, 8, 31);
            c3 = 0x5ad6;
        }
        532 => {
            csprite = 51;
            c1 = irgb(31, 24, 24);
            c2 = irgb(31, 24, 24);
            c3 = 0x5ad6;
        }
        533 => {
            csprite = 51;
            c1 = irgb(24, 31, 24);
            c2 = irgb(24, 31, 24);
            c3 = 0x5ad6;
        }
        534 => {
            csprite = 51;
            c1 = irgb(24, 24, 31);
            c2 = irgb(24, 24, 31);
            c3 = 0x5ad6;
        }
        535 => {
            csprite = 51;
            c1 = irgb(31, 31, 24);
            c2 = irgb(31, 31, 24);
            c3 = 0x5ad6;
        }
        536 => {
            csprite = 51;
            c1 = irgb(31, 24, 31);
            c2 = irgb(31, 24, 31);
            c3 = 0x5ad6;
        }
        537 => {
            csprite = 51;
            c1 = irgb(24, 31, 31);
            c2 = irgb(24, 31, 31);
            c3 = 0x5ad6;
        }
        538 => {
            csprite = 51;
            c1 = irgb(31, 8, 8);
            c2 = irgb(31, 8, 8);
            c3 = 0x5ad6;
        }
        539 => {
            csprite = 51;
            c1 = irgb(8, 8, 31);
            c2 = irgb(8, 8, 31);
            c3 = 0x5ad6;
        }
        540 => {
            csprite = 51;
            c1 = irgb(16, 8, 8);
            c2 = irgb(16, 8, 8);
            c3 = 0x5ad6;
        }
        541 => {
            csprite = 51;
            c1 = irgb(8, 16, 8);
            c2 = irgb(8, 16, 8);
            c3 = 0x5ad6;
        }
        542 => {
            csprite = 51;
            c1 = irgb(8, 8, 16);
            c2 = irgb(8, 8, 16);
            c3 = 0x5ad6;
        }
        543 => {
            csprite = 51;
            c1 = irgb(16, 16, 8);
            c2 = irgb(16, 16, 8);
            c3 = 0x5ad6;
        }
        544 => {
            csprite = 51;
            c1 = irgb(16, 8, 16);
            c2 = irgb(16, 8, 16);
            c3 = 0x5ad6;
        }
        545 => {
            csprite = 51;
            c1 = irgb(8, 16, 16);
            c2 = irgb(8, 16, 16);
            c3 = 0x5ad6;
        }
        546 => {
            csprite = 51;
            c1 = irgb(8, 31, 8);
            c2 = irgb(8, 31, 8);
            c3 = 0x5ad6;
        }
        547 => {
            csprite = 51;
            c1 = irgb(31, 8, 31);
            c2 = irgb(31, 8, 31);
            c3 = 0x5ad6;
        }
        550 => {
            csprite = 19;
            sat = 10;
            cr = 5;
            light = -5;
            scale = 135;
        }
        551 => {
            csprite = 37;
            sat = 10;
            cr = 5;
            light = -50;
        }
        552 => {
            csprite = 30;
            light = -40;
            sat = 10;
            cg = 30;
            scale = 80;
        }
        553 => {
            csprite = 30;
            light = -40;
            sat = 10;
            cg = 30;
            scale = 90;
        }
        554 => {
            csprite = 30;
            light = -40;
            sat = 10;
            cg = 30;
            scale = 100;
        }
        555 => {
            csprite = 30;
            light = -40;
            sat = 10;
            cg = 30;
            scale = 110;
        }
        556 => {
            csprite = 30;
            light = 10;
            sat = 15;
            cb = 20;
            scale = 60;
        }
        557 => {
            csprite = 30;
            light = 10;
            sat = 15;
            cb = 20;
            scale = 80;
        }
        558 => {
            csprite = 30;
            light = 10;
            sat = 15;
            cb = 20;
            scale = 100;
        }
        559 => {
            csprite = 30;
            light = 10;
            sat = 15;
            cb = 20;
            scale = 120;
        }
        560 => {
            csprite = 30;
            light = 10;
            sat = 15;
            cb = 20;
            scale = 140;
        }
        561 => {
            csprite = 30;
            light = 10;
            sat = 15;
            cb = 20;
            scale = 160;
        }
        562 => {
            csprite = 30;
            light = -20;
            sat = 15;
            cr = 60;
            scale = 60;
        }
        563 => {
            csprite = 30;
            light = -20;
            sat = 15;
            cr = 60;
            scale = 80;
        }
        564 => {
            csprite = 30;
            light = -20;
            sat = 15;
            cr = 60;
            scale = 100;
        }
        565 => {
            csprite = 30;
            light = -20;
            sat = 15;
            cr = 60;
            scale = 120;
        }
        566 => {
            csprite = 30;
            light = -20;
            sat = 15;
            cr = 60;
            scale = 140;
        }
        567 => {
            csprite = 30;
            light = -20;
            sat = 15;
            cr = 60;
            scale = 160;
        }
        568 => {
            csprite = 58;
            c1 = irgb(16, 31, 16);
            c2 = irgb(6, 20, 6);
            c3 = irgb(28, 16, 16);
        }
        _ => {}
    }

    if let Some(o) = out {
        o.scale = scale;
        o.cr = cr;
        o.cg = cg;
        o.cb = cb;
        o.light = light;
        o.sat = sat;
        o.c1 = c1;
        o.c2 = c2;
        o.c3 = c3;
        o.shine = shine;
    }
    csprite
}
