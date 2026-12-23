//! Animated/world sprite transformations (`trans_asprite`).
//! Extracted from `sprite.rs`.

use super::{abs, irgb, trans_charno, CharSpriteOut};

#[derive(Default)]
pub struct AspriteOut {
    pub scale: u8,
    pub cr: u8,
    pub cg: u8,
    pub cb: u8,
    pub light: u8,
    pub sat: u8,
    pub c1: u16,
    pub c2: u16,
    pub c3: u16,
    pub shine: u16,
}

pub fn trans_asprite(mn: i32, mut sprite: i32, attick: i32, out: &mut AspriteOut) -> i32 {
    use crate::net::PLAYER_STATE;
    use crate::util::rrand;

    let mut help: i32 = 0;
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
    let edi: i32 = 0;
    let _ = (help, edi);

    match sprite {
        60042 => {
            sprite = 1012 + ((attick / 8) % 8);
        }
        60043 => {
            sprite = 1012 + ((attick / 4) % 8);
        }
        60044 => {
            sprite = 1012 + ((attick / 2) % 8);
        }
        60045 => {
            sprite = 1012 + (attick % 8);
        }
        11204 => {
            sprite += ((attick / 4) % 3);
        }
        11127 => {
            help = (attick / 4) % 16;
            if help < 8 {
                sprite += help;
            } else {
                sprite += 15 - help;
            }
        }
        11139 => {
            sprite += ((mn % 73 + unsafe { PLAYER_STATE.originx })
                + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                + (attick) / 4)
                % 8;
        }
        13063 | 13071 | 13079 | 13087 | 13095 | 13214 | 13223 => {
            sprite += ((mn % 73 + unsafe { PLAYER_STATE.originx })
                + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                + (attick) / 5)
                % 8;
        }
        13232 => {
            sprite += ((mn % 73 + unsafe { PLAYER_STATE.originx })
                + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                + (attick) / 5)
                % 16;
        }
        12163 | 14353 => {
            help = (mn % 73 + unsafe { PLAYER_STATE.originx })
                + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                + (attick / 31);
            if help % 17 < 14 {
                sprite = 14353
                    + ((mn % 73 + unsafe { PLAYER_STATE.originx })
                        + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                        + (attick) / 5)
                        % 8;
            } else if help % 17 < 16 {
                sprite = 14353
                    + ((mn % 73 + unsafe { PLAYER_STATE.originx })
                        + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                        + (attick) / 9)
                        % 8;
            } else {
                sprite = 14353
                    + ((mn % 73 + unsafe { PLAYER_STATE.originx })
                        + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                        + (attick) / 2)
                        % 8;
            }
        }
        12164 | 12165 | 12166 | 14361 => {
            sprite = 14361
                + ((mn % 73 + unsafe { PLAYER_STATE.originx })
                    + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                    + (attick) / 5)
                    % 8;
        }
        1024 => {
            sprite += ((mn % 73 + unsafe { PLAYER_STATE.originx })
                + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                + (attick) / 3)
                % 10;
        }
        1034 => {
            sprite += ((mn % 73 + unsafe { PLAYER_STATE.originx })
                + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                + (attick * 24 / crate::net::current_tickrate()) / 3)
                % 24;
        }
        1060..=1131 => {
            c3 = irgb(20, 20, 30);
            c2 = c3;
            c1 = c2;
        }
        14363 => {
            sprite = 14361
                + ((mn % 73 + unsafe { PLAYER_STATE.originx })
                    + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                    + (attick) / 8)
                    % 8;
            light = -30;
            cr = -10;
        }
        14364 => {
            sprite = 14361
                + ((mn % 73 + unsafe { PLAYER_STATE.originx })
                    + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                    + (attick) / 16)
                    % 8;
            light = -60;
            cr = -20;
        }
        14365 => {
            sprite = 14361
                + ((mn % 73 + unsafe { PLAYER_STATE.originx })
                    + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                    + (attick) / 32)
                    % 8;
            light = -90;
            cr = -30;
        }
        14366 => {
            sprite = 14361
                + ((mn % 73 + unsafe { PLAYER_STATE.originx })
                    + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                    + (attick) / 64)
                    % 8;
            light = -120;
            cr = -40;
        }
        14205 | 14207 => {
            c2 = irgb(0, 16, 0);
        }
        14224 => {
            c2 = irgb(0, 16, 0);
        }
        14228 => {
            c2 = irgb(4, 4, 4);
        }
        14136 => {
            sprite = 14136
                + ((mn % 73 + unsafe { PLAYER_STATE.originx })
                    + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                    + (attick) / 3)
                    % 8;
            c2 = irgb(0, 16, 0);
        }
        14137 => {
            sprite = 14136;
            c2 = irgb(4, 4, 4);
        }
        14138 => {
            sprite = 14136
                + ((mn % 73 + unsafe { PLAYER_STATE.originx })
                    + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                    + (attick) / 3)
                    % 8;
            c2 = irgb(16, 12, 0);
        }
        14139 => {
            sprite = 14136
                + ((mn % 73 + unsafe { PLAYER_STATE.originx })
                    + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                    + (attick) / 3)
                    % 8;
            c2 = irgb(16, 0, 0);
        }
        14140 => {
            sprite = 14136
                + ((mn % 73 + unsafe { PLAYER_STATE.originx })
                    + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                    + (attick) / 3)
                    % 8;
            c2 = irgb(0, 0, 16);
        }
        14141 => {
            sprite = 14136
                + ((mn % 73 + unsafe { PLAYER_STATE.originx })
                    + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                    + (attick) / 3)
                    % 8;
            c2 = irgb(16, 16, 24);
        }
        14159 => {
            sprite = 14159
                + ((mn % 73 + unsafe { PLAYER_STATE.originx })
                    + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                    + (attick) / 3)
                    % 8;
            c2 = irgb(0, 16, 0);
        }
        14160 => {
            c2 = irgb(4, 4, 4);
        }
        14161 => {
            sprite = 14159
                + ((mn % 73 + unsafe { PLAYER_STATE.originx })
                    + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                    + (attick) / 3)
                    % 8;
            c2 = irgb(16, 12, 0);
        }
        14162 => {
            sprite = 14159
                + ((mn % 73 + unsafe { PLAYER_STATE.originx })
                    + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                    + (attick) / 3)
                    % 8;
            c2 = irgb(16, 0, 0);
        }
        14163 => {
            sprite = 14159
                + ((mn % 73 + unsafe { PLAYER_STATE.originx })
                    + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                    + (attick) / 3)
                    % 8;
            c2 = irgb(0, 0, 16);
        }
        14164 => {
            sprite = 14159
                + ((mn % 73 + unsafe { PLAYER_STATE.originx })
                    + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                    + (attick) / 3)
                    % 8;
            c2 = irgb(16, 16, 24);
        }
        14190 => {
            sprite = 14190
                + ((mn % 73 + unsafe { PLAYER_STATE.originx })
                    + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                    + (attick) / 3)
                    % 8;
            c2 = irgb(0, 16, 0);
        }
        14191 => {
            sprite = 14190
                + ((mn % 73 + unsafe { PLAYER_STATE.originx })
                    + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                    + (attick) / 3)
                    % 8;
            c2 = irgb(16, 12, 0);
        }
        14192 => {
            sprite = 14190
                + ((mn % 73 + unsafe { PLAYER_STATE.originx })
                    + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                    + (attick) / 3)
                    % 8;
            c2 = irgb(16, 0, 0);
        }
        14193 => {
            sprite = 14190
                + ((mn % 73 + unsafe { PLAYER_STATE.originx })
                    + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                    + (attick) / 3)
                    % 8;
            c2 = irgb(0, 0, 16);
        }
        14194 => {
            sprite = 14190
                + ((mn % 73 + unsafe { PLAYER_STATE.originx })
                    + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                    + (attick) / 3)
                    % 8;
            c2 = irgb(16, 16, 24);
        }
        14200 => {
            sprite = 14200
                + ((mn % 73 + unsafe { PLAYER_STATE.originx })
                    + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                    + (attick) / 3)
                    % 4;
            c2 = irgb(0, 16, 0);
        }
        14201 => {
            sprite = 14200
                + ((mn % 73 + unsafe { PLAYER_STATE.originx })
                    + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                    + (attick) / 3)
                    % 4;
            c2 = irgb(16, 12, 0);
        }
        14202 => {
            sprite = 14200
                + ((mn % 73 + unsafe { PLAYER_STATE.originx })
                    + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                    + (attick) / 3)
                    % 4;
            c2 = irgb(16, 0, 0);
        }
        14203 => {
            sprite = 14200
                + ((mn % 73 + unsafe { PLAYER_STATE.originx })
                    + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                    + (attick) / 3)
                    % 4;
            c2 = irgb(0, 0, 16);
        }
        14275 => {
            sprite = 14275
                + ((mn % 73 + unsafe { PLAYER_STATE.originx })
                    + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                    + (attick) / 3)
                    % 8;
            c2 = irgb(0, 16, 0);
        }
        14276 => {
            sprite = 14275
                + ((mn % 73 + unsafe { PLAYER_STATE.originx })
                    + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                    + (attick) / 3)
                    % 8;
            c2 = irgb(16, 12, 0);
        }
        14277 => {
            sprite = 14275
                + ((mn % 73 + unsafe { PLAYER_STATE.originx })
                    + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                    + (attick) / 3)
                    % 8;
            c2 = irgb(16, 0, 0);
        }
        14256 => {
            c2 = irgb(16, 12, 0);
        }
        14241..=14247 => {
            c2 = irgb(16, 12, 0);
        }
        14248 => {
            sprite = 14248
                + ((mn % 73 + unsafe { PLAYER_STATE.originx })
                    + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                    + (attick) / 3)
                    % 8;
            c2 = irgb(16, 12, 0);
        }
        14257..=14262 => {
            c2 = irgb(16, 12, 0);
        }
        14378 => {
            sprite = 14378;
            c2 = irgb(4, 4, 4);
        }
        14379 => {
            sprite = 14378
                + ((mn % 73 + unsafe { PLAYER_STATE.originx })
                    + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                    + (attick) / 3)
                    % 8;
            c2 = irgb(16, 0, 0);
        }
        14380 => {
            sprite = 14389;
            c2 = irgb(4, 4, 4);
        }
        14381 => {
            sprite = 14386
                + ((mn % 73 + unsafe { PLAYER_STATE.originx })
                    + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                    + (attick) / 3)
                    % 8;
            c2 = irgb(16, 0, 0);
        }
        14382 => {
            sprite = 14394;
            c2 = irgb(4, 4, 4);
        }
        14383 => {
            sprite = 14394
                + ((mn % 73 + unsafe { PLAYER_STATE.originx })
                    + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                    + (attick) / 3)
                    % 8;
            c2 = irgb(16, 0, 0);
        }
        14384 => {
            sprite = 14402;
            c2 = irgb(4, 4, 4);
        }
        14385 => {
            sprite = 14402
                + ((mn % 73 + unsafe { PLAYER_STATE.originx })
                    + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                    + (attick) / 3)
                    % 8;
            c2 = irgb(16, 0, 0);
        }
        14411 => {
            sprite = 14411
                + ((mn % 73 + unsafe { PLAYER_STATE.originx })
                    + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                    + (attick) / 3)
                    % 8;
        }
        16035 => {
            sprite = 16039;
        }
        16036 => {
            sprite = 16043;
        }
        16037 => {
            sprite = 16043;
        }
        16038 => {
            sprite = 16039;
        }
        16051 => {
            sprite = 16055;
        }
        16052 => {
            sprite = 16059;
        }
        16053 => {
            sprite = 16059;
        }
        16054 => {
            sprite = 16055;
        }
        16055 => {
            sprite = 16087;
        }
        16056 => {
            sprite = 16091;
        }
        16057 => {
            sprite = 16091;
        }
        16058 => {
            sprite = 16087;
        }
        21340 => {
            c2 = irgb(0, 0, abs(31 - (attick % 63)));
        }
        21681 => {
            sprite = 21689;
        }
        21682 => {
            sprite = 21693;
        }
        21683 => {
            sprite = 21693;
        }
        21684 => {
            sprite = 21689;
        }
        21685 => {
            sprite = 21705;
        }
        21686 => {
            sprite = 21709;
        }
        21687 => {
            sprite = 21709;
        }
        21688 => {
            sprite = 21705;
        }
        20026 => {
            sprite += ((mn % 73 + unsafe { PLAYER_STATE.originx })
                + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                + (attick) / 3)
                % 8;
        }
        50022 | 10004 => {
            sprite = 10004
                + ((mn % 73 + unsafe { PLAYER_STATE.originx })
                    + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                    + (attick) / 2)
                    % 8;
        }
        20044 | 20054 | 20064 | 20074 | 20283 => {
            sprite += ((mn % 73 + unsafe { PLAYER_STATE.originx })
                + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                + (attick) / 4)
                % 8;
        }
        20284 => {
            sprite = 20283
                + ((mn % 73 + unsafe { PLAYER_STATE.originx })
                    + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                    + (attick) / 4)
                    % 8;
            c3 = irgb(0, 12, 4);
        }
        20926 => {
            sprite = 20926
                + ((mn % 73 + unsafe { PLAYER_STATE.originx })
                    + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                    + (attick) / 3)
                    % 8;
        }
        21086 | 21090 | 21094 => {
            sprite += ((mn % 73 + unsafe { PLAYER_STATE.originx })
                + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                + (attick) / 2)
                % 3;
        }
        11113 | 20111 | 20521 | 20530 | 20704 | 20713 | 20722 | 20731 => {
            sprite += ((mn % 73 + unsafe { PLAYER_STATE.originx })
                + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                + (attick) / 2)
                % 8;
        }
        20754 => {
            sprite += ((mn % 73 + unsafe { PLAYER_STATE.originx })
                + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                + (attick) / 4)
                % 3;
        }
        20388 | 20397 | 20406 | 20415 => {
            help = ((mn % 73 + unsafe { PLAYER_STATE.originx })
                + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                + attick / 10
                + rrand(2));
            help %= 50;
            if help > 15 {
                sprite += 5;
            } else if help < 8 {
                sprite += help;
            } else {
                sprite = sprite + 15 - help;
            }
        }
        22500 => {
            sprite += ((mn % 73 + unsafe { PLAYER_STATE.originx })
                + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                + (attick) / 2)
                % 8;
        }
        22508 => {
            sprite += ((mn % 73 + unsafe { PLAYER_STATE.originx })
                + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                + (attick) / 2)
                % 8;
        }
        50132 | 50136 => {
            sprite += ((mn % 73 + unsafe { PLAYER_STATE.originx })
                + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                + (attick) / 2)
                % 4;
        }
        50265 => {
            sprite += (((mn % 73 + unsafe { PLAYER_STATE.originx })
                + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                + (attick) / 2)
                % 16);
        }
        50289 => {
            help = (((mn % 73 + unsafe { PLAYER_STATE.originx })
                + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                + (attick) / 2)
                % 16);
            if help > 7 {
                help = 15 - help;
            }
            sprite += help;
        }
        50297 => {
            help = (((mn % 73 + unsafe { PLAYER_STATE.originx })
                + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                + (attick) / 2)
                % 16);
            if help > 7 {
                help = 15 - help;
            }
            sprite += help;
        }
        51085 | 51086 => {
            c2 = irgb(0, 0, abs(30 - (attick % 61)) / 2 + 10);
            light = abs(30 - (attick % 61)) / 2;
            cg = 10;
            shine = 5;
        }
        51098 => {
            c2 = irgb(0, 0, abs(30 - (attick % 61)) / 2 + 10);
        }
        51600 => {
            sprite += ((((mn % 73 + unsafe { PLAYER_STATE.originx })
                + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                + (attick))
                % 8)
                * 2);
        }
        51601 => {
            sprite += ((((mn % 73 + unsafe { PLAYER_STATE.originx })
                + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                + (attick))
                % 8)
                * 2);
        }
        51617 => {
            cr = -30;
        }
        51625 => {
            help = (((mn % 73 + unsafe { PLAYER_STATE.originx })
                + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                + (attick) / 2)
                % 10);
            if help > 4 {
                help = 9 - help;
            }
            sprite += help;
        }
        51632 => {
            light = -20;
            shine = 5;
            cr = 10;
        }
        56002 => {
            help = (attick / 2) % 8;
            if help > 3 {
                sprite = 56002 + 7 - help;
            } else {
                sprite = 56002 + help;
            }
        }
        59000 => {
            sprite = 14205;
            c2 = irgb(16, 12, 0);
        }
        59001 => {
            sprite = 14207;
            c2 = irgb(16, 12, 0);
        }
        59002..=59010 => {
            sprite = sprite - 59002 + 14330;
            light = -20;
        }
        59011..=59019 => {
            sprite = sprite - 59011 + 14330;
            light = -10;
        }
        59020 => {
            sprite = 14256;
            c2 = irgb(12, 0, 0);
            scale = 75;
        }
        59021..=59028 => {
            sprite = sprite - 59021 + 14241;
            c2 = irgb(16, 0, 0);
        }
        59029 => {
            sprite = 14248
                + ((mn % 73 + unsafe { PLAYER_STATE.originx })
                    + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                    + (attick) / 3)
                    % 8;
            c2 = irgb(16, 0, 0);
        }
        59030 => {
            sprite = 14257;
            c2 = irgb(20, 0, 0);
        }
        59031 => {
            sprite = 14257;
            c2 = irgb(18, 0, 0);
        }
        59032 => {
            sprite = 14257;
            c2 = irgb(16, 0, 0);
        }
        59033 => {
            sprite = 14257;
            c2 = irgb(14, 0, 0);
        }
        59034..=59039 => {
            sprite = sprite - 59034 + 14257;
            c2 = irgb(12, 0, 0);
        }
        59040 => {
            sprite = 14256;
            c2 = irgb(14, 0, 0);
            scale = 80;
        }
        59041 => {
            sprite = 14256;
            c2 = irgb(16, 0, 0);
            scale = 90;
        }
        59042 => {
            sprite = 14256;
            c2 = irgb(18, 0, 0);
            scale = 100;
        }
        59043 => {
            sprite = 14256;
            c2 = irgb(20, 0, 0);
            scale = 110;
        }
        59044..=59053 => {
            sprite = sprite + 20909 - 59044;
            cr = 20;
            cg = 10;
            light = 30;
        }
        59054..=59067 => {
            sprite = sprite + 21302 - 59054;
            cr = 10;
            light = -20;
        }
        59068..=59081 => {
            sprite = sprite + 21302 - 59068;
            cr = 15;
            light = -30;
        }
        59082..=59085 => {
            sprite = sprite + 21252 - 59082;
            scale = 80;
        }
        59086..=59093 => {
            sprite = sprite + 21256 - 59086;
            cr = 40;
            cg = 40;
            light = -10;
        }
        59094..=59099 => {
            sprite = sprite + 21209 - 59094;
            sat = 10;
            cr = -10;
            cg = -10;
            light = 10;
            cb = 5;
        }
        59100..=59105 => {
            sprite = sprite + 21209 - 59100;
            sat = 15;
            cr = -30;
            cg = -30;
            light = 15;
            cb = -5;
        }
        59106 | 59107 => {
            sprite = sprite + 21209 - 59106;
            c3 = irgb(0, 0, 24);
        }
        59108..=59116 => {
            sprite = sprite + 12090 - 59108;
            cr = 30;
            cb = -20;
            cg = 10;
            light = 20;
            sat = 5;
        }
        59117..=59120 => {
            sprite = sprite + 12110 - 59117;
            cr = 30;
            cb = -20;
            cg = 10;
            light = 20;
            sat = 5;
        }
        59121..=59129 => {
            sprite = sprite + 20318 - 59121;
            cr = -10;
            cg = -10;
            sat = 5;
            light = -60;
        }
        59130..=59138 => {
            sprite = sprite + 20309 - 59130;
            sat = 10;
            light = -90;
        }
        59139 | 59140 => {
            sprite = sprite + 21269 - 59139;
            sat = 5;
            light = -30;
            cg = 30;
        }
        59141 | 59142 => {
            sprite = sprite + 21309 - 59141;
            light = -80;
            cr = 10;
            cg = 45;
        }
        59143 | 59144 => {
            sprite = sprite + 21240 - 59143;
            light = -120;
            cg = 30;
            cb = -30;
        }
        59145..=59150 => {
            sprite = sprite + 21209 - 59145;
            light = -70;
            cg = 30;
            sat = 10;
        }
        59151..=59154 => {
            sprite = sprite + 21252 - 59151;
            scale = 80;
            cg = 30;
            light = -20;
        }
        59155..=59162 => {
            sprite = sprite + 14030 - 59155;
            light = -30;
            cr = 10;
        }
        59163..=59170 => {
            sprite = sprite + 14060 - 59163;
            light = -30;
            cr = 10;
        }
        59171..=59192 => {
            sprite = sprite + 14090 - 59171;
            light = -20;
            cg = 20;
        }
        59193 => {
            sprite = 14092;
            light = -5;
        }
        59194 => {
            sprite = 0;
        }
        59195 => {
            c2 = irgb(
                abs(30 - (attick % 61)) / 4,
                abs(30 - (attick % 61)) / 2 + 5,
                abs(30 - (attick % 61)) / 4,
            );
            light = abs(30 - (attick % 61)) / 3;
            shine = 5;
            sprite = 51085;
        }
        59196 => {
            sprite = 51110
                + ((mn % 73 + unsafe { PLAYER_STATE.originx })
                    + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                    + (attick) / 3)
                    % 8;
            c2 = irgb(0, 16, 0);
        }
        59197 => {
            sprite = 51110
                + ((mn % 73 + unsafe { PLAYER_STATE.originx })
                    + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                    + (attick) / 3)
                    % 8;
            c2 = irgb(16, 12, 0);
        }
        59198 => {
            sprite = 51110
                + ((mn % 73 + unsafe { PLAYER_STATE.originx })
                    + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                    + (attick) / 3)
                    % 8;
            c2 = irgb(16, 0, 0);
        }
        59199 => {
            sprite = 51110
                + ((mn % 73 + unsafe { PLAYER_STATE.originx })
                    + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                    + (attick) / 3)
                    % 8;
            c2 = irgb(0, 0, 16);
        }
        59200..=59239 => {
            sprite = sprite - 59200 + 10120;
            sat = 20;
            light = -30;
            cr = 50;
            cg = 50;
            shine = 50;
        }
        59240..=59249 => {
            sprite = sprite - 59240 + 10190;
            sat = 20;
            light = -30;
            cr = 50;
            cg = 50;
            shine = 50;
        }
        59250..=59259 => {
            sprite = sprite - 59250 + 10220;
            sat = 20;
            light = -30;
            cr = 50;
            cg = 50;
            shine = 50;
        }
        59260..=59269 => {
            sprite = sprite - 59260 + 10250;
            sat = 20;
            light = -30;
            cr = 50;
            cg = 50;
            shine = 50;
        }
        59270..=59279 => {
            sprite = sprite - 59270 + 10280;
            sat = 20;
            light = -30;
            cr = 50;
            cg = 50;
            shine = 50;
        }
        59288 => {
            sprite = 50510;
            sat = 20;
            light = 50;
            cr = 80;
            cg = 80;
            shine = 95;
        }
        59280 => {
            sprite = 50025;
            sat = 20;
            light = 0;
            cr = 50;
            cg = 50;
            shine = 60;
        }
        59281 => {
            sprite = 50026;
            sat = 20;
            light = 0;
            cr = 50;
            cg = 50;
            shine = 60;
        }
        59282 => {
            sprite = 50122;
            sat = 20;
            light = 60;
            cr = 80;
            cg = 80;
            shine = 85;
        }
        59283 => {
            sprite = 50123;
            sat = 20;
            light = 60;
            cr = 80;
            cg = 80;
            shine = 85;
        }
        59284 => {
            sprite = 50124;
            sat = 20;
            light = 60;
            cr = 80;
            cg = 80;
            shine = 85;
        }
        59285 => {
            sprite = 50125;
            sat = 20;
            light = 60;
            cr = 80;
            cg = 80;
            shine = 85;
        }
        59286 => {
            sprite = 50126;
            sat = 20;
            light = 60;
            cr = 80;
            cg = 80;
            shine = 85;
        }
        59287 => {
            sprite = 50141;
            sat = 20;
            light = 0;
            cr = 50;
            cg = 50;
            shine = 60;
        }
        59289 => {
            sprite = 50512;
            sat = 20;
            light = 40;
            cr = 80;
            cg = 80;
            shine = 85;
        }
        59290 => {
            sprite = 50513;
            sat = 20;
            light = 60;
            cr = 80;
            cg = 80;
            shine = 95;
        }
        59291 => {
            sprite = 51617;
            sat = 20;
            light = 20;
            cr = 65;
            cg = 80;
            shine = 95;
        }
        59299 => {
            sprite = 51617;
            sat = 20;
            light = 40;
            shine = 100;
        }
        59300..=59339 => {
            sprite = sprite - 59300 + 10120;
            sat = 20;
            light = -10;
            shine = 40;
        }
        59340..=59349 => {
            sprite = sprite - 59340 + 10190;
            sat = 20;
            light = -10;
            shine = 40;
        }
        59350..=59359 => {
            sprite = sprite - 59350 + 10220;
            sat = 20;
            light = -10;
            shine = 40;
        }
        59360..=59369 => {
            sprite = sprite - 59360 + 10250;
            sat = 20;
            light = -10;
            shine = 40;
        }
        59370..=59379 => {
            sprite = sprite - 59370 + 10280;
            sat = 20;
            light = -10;
            shine = 40;
        }
        59388 => {
            sprite = 50510;
            sat = 20;
            light = 80;
            shine = 95;
        }
        59380 => {
            sprite = 50025;
            sat = 20;
            light = 0;
            shine = 60;
        }
        59381 => {
            sprite = 50026;
            sat = 20;
            light = 0;
            shine = 60;
        }
        59382 => {
            sprite = 50122;
            sat = 20;
            light = 90;
            shine = 85;
        }
        59383 => {
            sprite = 50123;
            sat = 20;
            light = 90;
            shine = 85;
        }
        59384 => {
            sprite = 50124;
            sat = 20;
            light = 90;
            shine = 85;
        }
        59385 => {
            sprite = 50125;
            sat = 20;
            light = 90;
            shine = 85;
        }
        59386 => {
            sprite = 50126;
            sat = 20;
            light = 90;
            shine = 85;
        }
        59387 => {
            sprite = 50141;
            sat = 20;
            light = 0;
            shine = 60;
        }
        59389 => {
            sprite = 50512;
            sat = 20;
            light = 40;
            shine = 85;
        }
        59390 => {
            sprite = 50513;
            sat = 20;
            light = 90;
            shine = 95;
        }
        59391 => {
            sprite = 51055;
            c1 = irgb(16, 2, 2);
            c2 = irgb(10, 2, 2);
        }
        59392 => {
            sprite = 51055;
            c1 = irgb(2, 16, 2);
            c2 = irgb(10, 2, 2);
        }
        59393 => {
            sprite = 51055;
            c1 = irgb(2, 2, 16);
            c2 = irgb(10, 2, 2);
        }
        59394 => {
            sprite = 51055;
            c1 = irgb(16, 16, 2);
            c2 = irgb(10, 2, 2);
        }
        59395 => {
            sprite = 51055;
            c1 = irgb(16, 2, 2);
            c2 = irgb(2, 10, 2);
        }
        59396 => {
            sprite = 51055;
            c1 = irgb(2, 16, 2);
            c2 = irgb(2, 10, 2);
        }
        59397 => {
            sprite = 51055;
            c1 = irgb(2, 2, 16);
            c2 = irgb(2, 10, 2);
        }
        59398 => {
            sprite = 51055;
            c1 = irgb(16, 16, 2);
            c2 = irgb(2, 10, 2);
        }
        59399 => {
            sprite = 51055;
            c1 = irgb(16, 2, 2);
            c2 = irgb(2, 2, 10);
        }
        59400 => {
            sprite = 51055;
            c1 = irgb(2, 16, 2);
            c2 = irgb(2, 2, 10);
        }
        59401 => {
            sprite = 51055;
            c1 = irgb(2, 2, 16);
            c2 = irgb(2, 2, 10);
        }
        59402 => {
            sprite = 51055;
            c1 = irgb(16, 16, 2);
            c2 = irgb(2, 2, 10);
        }
        59403 => {
            sprite = 51055;
            c1 = irgb(16, 2, 2);
            c2 = irgb(4, 4, 4);
        }
        59404 => {
            sprite = 51055;
            c1 = irgb(2, 16, 2);
            c2 = irgb(4, 4, 4);
        }
        59405..=59413 => {
            sprite = sprite - 59405 + 20815;
            light = 60 * edi;
        }
        59414..=59422 => {
            sprite = sprite - 59414 + 20815;
            light = 40 * edi;
        }
        59423..=59431 => {
            sprite = sprite - 59423 + 20815;
            light = 20 * edi;
        }
        59432..=59440 => {
            sprite = sprite - 59432 + 51057;
            cr = 20;
            cg = 20;
            light = 10;
            scale = 80;
        }
        59441..=59449 => {
            sprite = sprite - 59441 + 51057;
            cr = 25;
            light = -40;
            shine = 0;
        }
        59450..=59458 => {
            sprite = sprite - 59450 + 51057;
            sat = 8;
            light = 20;
            scale = 105;
        }
        59459..=59467 => {
            sprite = sprite - 59459 + 51057;
            cg = 10;
            light = -20;
            shine = 10;
            scale = 110;
        }
        59468 => {
            sprite = 51068;
            cr = 20;
            cg = 20;
            light = 10;
            scale = 80;
        }
        59469 => {
            sprite = 51068;
            cr = 25;
            light = -40;
            shine = 0;
        }
        59470 => {
            sprite = 51068;
            sat = 8;
            light = 20;
            scale = 105;
        }
        59471 => {
            sprite = 51068;
            cg = 10;
            light = -20;
            shine = 10;
            scale = 110;
        }
        59472 => {
            sprite = 51068;
            cg = 10;
            light = -20;
            shine = 25;
            scale = 150;
        }
        59473 => {
            sprite = 51084;
            sat = 20;
            light = 25;
            shine = 40;
        }
        59474 => {
            sprite = 51084;
            sat = 20;
            light = 25;
            cr = 50;
            cg = 50;
            shine = 50;
        }
        59475..=59483 => {
            sprite = sprite - 59475 + 22462;
            light = 10 - 40 * edi;
            cr = -10;
            cg = 5;
            shine = 15;
        }
        59484 => {
            sprite = 15447;
        }
        59485 => {
            sprite = 15486;
        }
        59486 => {
            sprite = 15457;
        }
        59487 => {
            sprite = 15488;
        }
        59488 => {
            sprite = 20640;
            cr = 50;
        }
        59489 => {
            sprite = 20640;
            cg = 50;
        }
        59490 => {
            sprite = 20640;
            cb = 50;
        }
        59491 => {
            sprite = 20640;
            cr = 40;
            cg = 40;
            light = 20;
        }
        59492 => {
            sprite = 20640;
            sat = 20;
            light = -50;
        }
        59493 => {
            sprite = 20640;
            sat = 20;
            light = 50;
        }
        59494 => {
            sprite = sprite - 59494
                + 20044
                + ((mn % 73 + unsafe { PLAYER_STATE.originx })
                    + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                    + (attick) / 4)
                    % 8;
            light = -20;
            cg = 50;
            cr = -100;
        }
        59495 => {
            sprite = sprite - 59495
                + 20054
                + ((mn % 73 + unsafe { PLAYER_STATE.originx })
                    + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                    + (attick) / 4)
                    % 8;
            light = -20;
            cg = 50;
            cr = -100;
        }
        59496 => {
            sprite = sprite - 59496
                + 20064
                + ((mn % 73 + unsafe { PLAYER_STATE.originx })
                    + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                    + (attick) / 4)
                    % 8;
            light = -20;
            cg = 50;
            cr = -100;
        }
        59497 => {
            sprite = sprite - 59497
                + 20074
                + ((mn % 73 + unsafe { PLAYER_STATE.originx })
                    + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                    + (attick) / 4)
                    % 8;
            light = -20;
            cg = 50;
            cr = -100;
        }
        59498..=59506 => {
            sprite = sprite - 59498 + 20636;
            cg = 15;
            light = -40;
        }
        59507..=59512 => {
            sprite = sprite - 59507 + 15279;
            cg = 20;
            light = -20;
        }
        59513 => {
            sprite = 15432;
            cg = 20;
            light = -20;
        }
        59514 => {
            sprite = 15439;
            cg = 20;
            light = -20;
        }
        59515 => {
            sprite = sprite - 59515
                + 20044
                + ((mn % 73 + unsafe { PLAYER_STATE.originx })
                    + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                    + (attick) / 4)
                    % 8;
            light = -20;
            cr = 50;
            cg = -50;
        }
        59516 => {
            sprite = sprite - 59516
                + 20054
                + ((mn % 73 + unsafe { PLAYER_STATE.originx })
                    + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                    + (attick) / 4)
                    % 8;
            light = -20;
            cr = 50;
            cg = -50;
        }
        59517 => {
            sprite = sprite - 59517
                + 20064
                + ((mn % 73 + unsafe { PLAYER_STATE.originx })
                    + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                    + (attick) / 4)
                    % 8;
            light = -20;
            cr = 50;
            cg = -50;
        }
        59518 => {
            sprite = sprite - 59518
                + 20074
                + ((mn % 73 + unsafe { PLAYER_STATE.originx })
                    + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                    + (attick) / 4)
                    % 8;
            light = -20;
            cr = 50;
            cg = -50;
        }
        59519..=59527 => {
            sprite = sprite - 59519 + 20636;
            cr = 15;
            light = -40;
        }
        59528..=59533 => {
            sprite = sprite - 59528 + 15279;
            cr = 20;
            light = -20;
        }
        59534 => {
            sprite = 15432;
            cr = 20;
            light = -20;
        }
        59535 => {
            sprite = 15439;
            cr = 20;
            light = -20;
        }
        59536..=59544 => {
            sprite = sprite - 59536 + 20636;
            light = -40;
        }
        59545 | 59546 => {
            sprite = sprite - 59545 + 20122;
            sat = 20;
            cg = 60;
            light = 20;
            shine = 30;
        }
        59547 | 59548 => {
            sprite = sprite - 59547 + 20122;
            sat = 20;
            cr = 60;
            light = 20;
            shine = 30;
        }
        59549 => {
            sprite = 50004;
            sat = 20;
            cg = 60;
            light = 20;
            shine = 30;
        }
        59550 => {
            sprite = 50004;
            sat = 20;
            cr = 60;
            light = 20;
            shine = 30;
        }
        59551 => {
            sprite = 15432;
        }
        59552 => {
            sprite = 15439;
        }
        59553 => {
            sprite = 20779;
            light = 70;
            shine = 70;
            cr = 75;
            cg = 75;
        }
        59554..=59562 => {
            sprite = sprite + 20300 - 59554;
            light = -50;
            cr = 15;
        }
        59563..=59570 => {
            sprite = sprite + 14030 - 59563;
            light = -50;
            cr = 30;
            cg = 10;
        }
        59571..=59574 => {
            sprite = sprite + 20272 - 59571;
            c1 = irgb(20, 8, 0);
        }
        59575..=59583 => {
            sprite = sprite + 20327 - 59575;
            cr = 5;
            sat = 10;
            light = -100;
        }
        59584..=59592 => {
            sprite = sprite + 20327 - 59584;
            cr = 5;
            sat = 7;
            light = -50;
        }
        59593..=59600 => {
            sprite = sprite + 14060 - 59593;
            light = 15;
            cr = -10;
            cg = -15;
            cb = 5;
        }
        59601..=59618 => {
            sprite = sprite + 23900 - 59601;
            light -= 30;
        }
        59619..=59627 => {
            sprite = sprite + 23036 - 59619;
            light -= 30;
        }
        59628..=59636 => {
            sprite = sprite + 23927 - 59628;
            light -= 30;
        }
        59637..=59645 => {
            sprite = sprite + 21789 - 59637;
            light = 15;
            cr = 25;
            cg = 10;
        }
        59646..=59654 => {
            sprite = sprite + 12050 - 59646;
            sat = 12;
            light = 25;
            cr = 20;
            cg = 15;
        }
        59655 => {
            sprite = 51099;
            sat = 20;
            cr = 40;
            cg = 30;
            light = 40;
            scale = 95;
        }
        59656 => {
            sprite = 51100;
            sat = 20;
            cr = 40;
            cg = 30;
            light = 40;
            scale = 95;
        }
        59657 => {
            sprite = 51101;
            sat = 20;
            cr = 40;
            cg = 30;
            light = 40;
            scale = 95;
        }
        59658 => {
            sprite = 51102;
            sat = 20;
            cr = 40;
            cg = 30;
            light = 40;
            scale = 95;
        }
        59659 => {
            sprite = 51103;
            sat = 20;
            cr = 40;
            cg = 30;
            light = 40;
            scale = 95;
        }
        59660 => {
            sprite = 51099;
            sat = 20;
            light = 125;
            scale = 110;
        }
        59661 => {
            sprite = 51100;
            sat = 20;
            light = 125;
            scale = 110;
        }
        59662 => {
            sprite = 51101;
            sat = 20;
            light = 125;
            scale = 110;
        }
        59663 => {
            sprite = 51102;
            sat = 20;
            light = 125;
            scale = 110;
        }
        59664 => {
            sprite = 51103;
            sat = 20;
            light = 125;
            scale = 110;
        }
        59665 => {
            sprite = 51110
                + ((mn % 73 + unsafe { PLAYER_STATE.originx })
                    + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                    + (attick) / 3)
                    % 8;
            c2 = irgb(16, 16, 24);
        }
        59666..=59669 => {
            sprite = sprite - 59666 + 51104;
            cg = 40;
            light = -90;
            shine = 0;
        }
        59670..=59673 => {
            sprite = sprite - 59670 + 17000;
            cg = 40;
            light = -50;
            shine = 0;
        }
        59674..=59677 => {
            sprite = sprite - 59674 + 17032;
            cg = 40;
            light = -50;
            shine = 0;
        }
        59678..=59681 => {
            sprite = sprite - 59678 + 17048;
            light = 30;
            cr = 40;
            shine = 10;
        }
        59682..=59685 => {
            sprite = sprite - 59682 + 51104;
            cg = 30;
            cr = 30;
            light = -90;
            shine = 0;
        }
        59686..=59689 => {
            sprite = sprite - 59686 + 17000;
            cg = 30;
            cr = 30;
            light = -50;
            shine = 0;
        }
        59690..=59693 => {
            sprite = sprite - 59690 + 17032;
            cg = 30;
            cr = 30;
            light = -50;
            shine = 0;
        }
        59694..=59697 => {
            sprite = sprite - 59694 + 51104;
            cr = 40;
            light = -90;
            shine = 0;
        }
        59698..=59701 => {
            sprite = sprite - 59698 + 17000;
            cr = 40;
            light = -50;
            shine = 0;
        }
        59702..=59705 => {
            sprite = sprite - 59702 + 17032;
            cr = 40;
            light = -50;
            shine = 0;
        }
        59706..=59709 => {
            sprite = sprite - 59706 + 51104;
            cb = 50;
            cr = -10;
            light = -100;
            shine = 0;
        }
        59710..=59713 => {
            sprite = sprite - 59710 + 17000;
            cb = 50;
            cr = -10;
            light = -60;
            shine = 0;
        }
        59714..=59717 => {
            sprite = sprite - 59714 + 17032;
            cb = 50;
            cr = -10;
            light = -60;
            shine = 0;
        }
        59718..=59721 => {
            sprite = sprite - 59718 + 51104;
            cb = 40;
            cr = -10;
            light = -40;
            shine = 5;
        }
        59722..=59725 => {
            sprite = sprite - 59722 + 17000;
            cb = 40;
            cr = -10;
            light = -10;
            shine = 5;
        }
        59726..=59729 => {
            sprite = sprite - 59726 + 17032;
            cb = 40;
            cr = -10;
            light = -10;
            shine = 5;
        }
        59730 => {
            sprite = 20044
                + ((mn % 73 + unsafe { PLAYER_STATE.originx })
                    + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                    + (attick) / 4)
                    % 8;
            light = -20;
            sat = 20;
            cb = 50;
        }
        59731 => {
            sprite = 20054
                + ((mn % 73 + unsafe { PLAYER_STATE.originx })
                    + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                    + (attick) / 4)
                    % 8;
            light = -20;
            sat = 20;
            cb = 50;
        }
        59732 => {
            sprite = 20064
                + ((mn % 73 + unsafe { PLAYER_STATE.originx })
                    + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                    + (attick) / 4)
                    % 8;
            light = -20;
            sat = 20;
            cb = 50;
        }
        59733 => {
            sprite = 20074
                + ((mn % 73 + unsafe { PLAYER_STATE.originx })
                    + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                    + (attick) / 4)
                    % 8;
            light = -20;
            sat = 20;
            cb = 50;
        }
        59734 => {
            sprite = 20044
                + ((mn % 73 + unsafe { PLAYER_STATE.originx })
                    + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                    + (attick) / 4)
                    % 8;
            light = 20;
            sat = 20;
            cb = 30;
        }
        59735 => {
            sprite = 20054
                + ((mn % 73 + unsafe { PLAYER_STATE.originx })
                    + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                    + (attick) / 4)
                    % 8;
            light = 20;
            sat = 20;
            cb = 30;
        }
        59736 => {
            sprite = 20064
                + ((mn % 73 + unsafe { PLAYER_STATE.originx })
                    + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                    + (attick) / 4)
                    % 8;
            light = 20;
            sat = 20;
            cb = 30;
        }
        59737 => {
            sprite = 20074
                + ((mn % 73 + unsafe { PLAYER_STATE.originx })
                    + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                    + (attick) / 4)
                    % 8;
            light = 20;
            sat = 20;
            cb = 30;
        }
        59738 => {
            sprite = 51118;
            c2 = irgb(0, 16, 0);
        }
        59739..=59742 => {
            sprite = sprite - 59739 + 17048;
            sat = 20;
            light = 30;
            cg = 50;
            shine = 10;
        }
        59743 => {
            sprite = 14200
                + ((mn % 73 + unsafe { PLAYER_STATE.originx })
                    + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                    + (attick) / 3)
                    % 4;
            c2 = irgb(16, 16, 24);
        }
        59744..=59761 => {
            sprite = sprite - 59744 + 20797;
            light = 65;
            sat = 12;
            shine = 18;
            cb = 5;
        }
        59762..=59770 => {
            sprite = sprite - 59762 + 21780;
            light = -20;
            shine = 5;
            cr = 10;
        }
        59771 => {
            sprite = 10318;
            sat = 15;
            cg = 70;
            light = -40;
        }
        59772 => {
            sprite = 50337;
            scale = 150;
            sat = 20;
            cr = 80;
            shine = 10;
            light = -10;
        }
        59780..=59788 => {
            sprite = sprite - 59780 + 30060;
            shine = 10;
            light = -55;
            cg = 50;
            cr = 20;
        }
        59790..=59797 => {
            sprite = sprite - 59790 + 14030;
            cg = 50;
            light = -55;
        }
        59798 => {
            sprite = 10004
                + ((mn % 73 + unsafe { PLAYER_STATE.originx })
                    + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                    + (attick) / 2)
                    % 8;
            light = -20;
            cg = 100;
            cr = -100;
        }
        59799 => {
            sprite = 50023;
            light = -20;
            cg = 100;
            cr = -100;
        }
        59800 => {
            sprite = 10004
                + ((mn % 73 + unsafe { PLAYER_STATE.originx })
                    + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                    + (attick) / 2)
                    % 8;
            light = -20;
            cb = 100;
            cr = -100;
        }
        59801 => {
            sprite = 50023;
            light = -20;
            cb = 100;
            cr = -100;
        }
        59802 => {
            sprite = 22500
                + ((mn % 73 + unsafe { PLAYER_STATE.originx })
                    + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                    + (attick) / 2)
                    % 8;
            c3 = irgb(4, 6, 0);
        }
        59803 => {
            sprite = 22508
                + ((mn % 73 + unsafe { PLAYER_STATE.originx })
                    + (mn / 73 + unsafe { PLAYER_STATE.originy }) * 256
                    + (attick) / 2)
                    % 8;
            c3 = irgb(4, 6, 0);
        }
        59804 => {
            sprite = 50075;
            scale = 35;
        }
        60000..=60014 => {
            sprite = 11020 + (sprite - 60000);
            sat = 10;
            light = 125;
            scale = 70;
        }
        60015..=60041 => {
            sprite = 14433 + (sprite - 60015);
            sat = 10;
        }
        _ => {}
    }

    if sprite >= 100_000 {
        let mut cout = CharSpriteOut { scale, cr, cg, cb, light, sat, c1, c2, c3, shine };
        let nr = trans_charno((sprite - 100_000) / 1000, Some(&mut cout));
        scale = cout.scale;
        cr = cout.cr;
        cg = cout.cg;
        cb = cout.cb;
        light = cout.light;
        sat = cout.sat;
        c1 = cout.c1;
        c2 = cout.c2;
        c3 = cout.c3;
        shine = cout.shine;
        sprite = nr * 1000 + sprite % 1000 + 100_000;
    }

    out.scale = scale as u8;
    out.cr = cr as u8;
    out.cg = cg as u8;
    out.cb = cb as u8;
    out.light = light as u8;
    out.sat = sat as u8;
    out.c1 = c1 as u16;
    out.c2 = c2 as u16;
    out.c3 = c3 as u16;
    out.shine = shine as u16;
    sprite
}
