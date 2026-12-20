//! NeuQuant Neural-Net Quantization Algorithm (Anthony Dekker, 1994).
//! Direct ABI-compatible port of `Astonia_3_Client/moac/neuquant.c`.

use std::sync::Mutex;

const PRIME1: usize = 499;
const PRIME2: usize = 491;
const PRIME3: usize = 487;
const PRIME4: usize = 503;

const NETBIASSHIFT: i32 = 4;
const NCYCLES: i32 = 100;

const INTBIASSHIFT: i32 = 16;
const INTBIAS: i32 = 1 << INTBIASSHIFT;
const GAMMASHIFT: i32 = 10;
const BETASHIFT: i32 = 10;
const BETA: i32 = INTBIAS >> BETASHIFT;
const BETAGAMMA: i32 = INTBIAS << (GAMMASHIFT - BETASHIFT);

const RADIUSBIASSHIFT: i32 = 6;
const RADIUSBIAS: i32 = 1 << RADIUSBIASSHIFT;
const RADIUSDEC: i32 = 30;

const ALPHABIASSHIFT: i32 = 10;
const INITALPHA: i32 = 1 << ALPHABIASSHIFT;

const RADBIASSHIFT: i32 = 8;
const RADBIAS: i32 = 1 << RADBIASSHIFT;
const ALPHARADBSHIFT: i32 = ALPHABIASSHIFT + RADBIASSHIFT;
const ALPHARADBIAS: i32 = 1 << ALPHARADBSHIFT;

#[no_mangle]
pub static mut netsize: i32 = 256;

#[no_mangle]
pub static mut alphadec: i32 = 0;

struct NeuQuant {
    picture_ptr: usize,
    lengthcount: usize,
    samplefac: i32,
    network: [[i32; 4]; 256],
    netindex: [i32; 256],
    bias: [i32; 256],
    freq: [i32; 256],
    radpower: [i32; 32],
}

static STATE: Mutex<NeuQuant> = Mutex::new(NeuQuant {
    picture_ptr: 0,
    lengthcount: 0,
    samplefac: 1,
    network: [[0; 4]; 256],
    netindex: [0; 256],
    bias: [0; 256],
    freq: [0; 256],
    radpower: [0; 32],
});

#[inline]
fn current_netsize() -> usize {
    let n = unsafe { netsize };
    n.clamp(1, 256) as usize
}

#[no_mangle]
pub extern "C" fn initnet(thepic: *mut u8, len: i32, sample: i32) {
    let ns = current_netsize();
    let mut st = STATE.lock().unwrap();
    st.picture_ptr = thepic as usize;
    st.lengthcount = len.max(0) as usize;
    st.samplefac = sample.max(1);

    for i in 0..ns {
        let v = ((i as i32) << (NETBIASSHIFT + 8)) / (ns as i32);
        st.network[i][0] = v;
        st.network[i][1] = v;
        st.network[i][2] = v;
        st.freq[i] = INTBIAS / (ns as i32);
        st.bias[i] = 0;
    }
}

#[no_mangle]
pub extern "C" fn unbiasnet() {
    let ns = current_netsize();
    let mut st = STATE.lock().unwrap();
    for i in 0..ns {
        for j in 0..3 {
            st.network[i][j] >>= NETBIASSHIFT;
        }
        st.network[i][3] = i as i32;
    }
}

#[no_mangle]
pub extern "C" fn writecolourmap(pal: *mut u16) {
    if pal.is_null() {
        return;
    }
    let ns = current_netsize();
    let st = STATE.lock().unwrap();
    unsafe {
        for j in 0..ns {
            let r = st.network[j][0] as u16;
            let g = st.network[j][1] as u16;
            let b = st.network[j][2] as u16;
            *pal.add(j) = (r << 10) | (g << 5) | b;
        }
    }
}

#[no_mangle]
pub extern "C" fn inxbuild() {
    let ns = current_netsize();
    let maxnetpos = (ns - 1) as i32;
    let mut st = STATE.lock().unwrap();

    let mut previouscol: i32 = 0;
    let mut startpos: i32 = 0;

    for i in 0..ns {
        let mut smallpos = i;
        let mut smallval = st.network[i][1];
        for j in (i + 1)..ns {
            if st.network[j][1] < smallval {
                smallpos = j;
                smallval = st.network[j][1];
            }
        }
        if i != smallpos {
            st.network.swap(i, smallpos);
        }
        if smallval != previouscol {
            if (0..256).contains(&previouscol) {
                st.netindex[previouscol as usize] = (startpos + i as i32) >> 1;
            }
            for j in (previouscol + 1)..smallval {
                if (0..256).contains(&j) {
                    st.netindex[j as usize] = i as i32;
                }
            }
            previouscol = smallval;
            startpos = i as i32;
        }
    }
    if (0..256).contains(&previouscol) {
        st.netindex[previouscol as usize] = (startpos + maxnetpos) >> 1;
    }
    for j in (previouscol + 1)..256 {
        if j >= 0 {
            st.netindex[j as usize] = maxnetpos;
        }
    }
}

#[no_mangle]
pub extern "C" fn inxsearch(b: i32, g: i32, r: i32) -> i32 {
    let ns = current_netsize() as i32;
    let st = STATE.lock().unwrap();

    let mut bestd = 1000;
    let mut best = -1;
    let mut i = st.netindex[g.clamp(0, 255) as usize];
    let mut j = i - 1;

    while i < ns || j >= 0 {
        if i < ns {
            let p = &st.network[i as usize];
            let mut dist = p[1] - g;
            if dist >= bestd {
                i = ns;
            } else {
                i += 1;
                if dist < 0 {
                    dist = -dist;
                }
                dist += (p[0] - b).abs();
                if dist < bestd {
                    dist += (p[2] - r).abs();
                    if dist < bestd {
                        bestd = dist;
                        best = p[3];
                    }
                }
            }
        }
        if j >= 0 {
            let p = &st.network[j as usize];
            let mut dist = g - p[1];
            if dist >= bestd {
                j = -1;
            } else {
                j -= 1;
                if dist < 0 {
                    dist = -dist;
                }
                dist += (p[0] - b).abs();
                if dist < bestd {
                    dist += (p[2] - r).abs();
                    if dist < bestd {
                        bestd = dist;
                        best = p[3];
                    }
                }
            }
        }
    }
    best
}

impl NeuQuant {
    fn contest(&mut self, ns: usize, b: i32, g: i32, r: i32) -> usize {
        let mut bestd = i32::MAX;
        let mut bestbiasd = bestd;
        let mut bestpos = 0usize;
        let mut bestbiaspos = 0usize;

        for i in 0..ns {
            let n = &self.network[i];
            let dist = (n[0] - b).abs() + (n[1] - g).abs() + (n[2] - r).abs();
            if dist < bestd {
                bestd = dist;
                bestpos = i;
            }
            let biasdist = dist - (self.bias[i] >> (INTBIASSHIFT - NETBIASSHIFT));
            if biasdist < bestbiasd {
                bestbiasd = biasdist;
                bestbiaspos = i;
            }
            let betafreq = self.freq[i] >> BETASHIFT;
            self.freq[i] -= betafreq;
            self.bias[i] += betafreq << GAMMASHIFT;
        }
        self.freq[bestpos] += BETA;
        self.bias[bestpos] -= BETAGAMMA;
        bestbiaspos
    }

    fn altersingle(&mut self, alpha: i32, i: usize, b: i32, g: i32, r: i32) {
        let n = &mut self.network[i];
        n[0] -= (alpha * (n[0] - b)) / INITALPHA;
        n[1] -= (alpha * (n[1] - g)) / INITALPHA;
        n[2] -= (alpha * (n[2] - r)) / INITALPHA;
    }

    fn alterneigh(&mut self, ns: usize, rad: i32, i: usize, b: i32, g: i32, r: i32) {
        let ii = i as i32;
        let lo = (ii - rad).max(-1);
        let hi = (ii + rad).min(ns as i32);

        let mut j = ii + 1;
        let mut k = ii - 1;
        let mut q = 0usize;
        while j < hi || k > lo {
            q += 1;
            let a = self.radpower.get(q).copied().unwrap_or(0);
            if j < hi {
                let p = &mut self.network[j as usize];
                p[0] -= (a * (p[0] - b)) / ALPHARADBIAS;
                p[1] -= (a * (p[1] - g)) / ALPHARADBIAS;
                p[2] -= (a * (p[2] - r)) / ALPHARADBIAS;
                j += 1;
            }
            if k > lo {
                let p = &mut self.network[k as usize];
                p[0] -= (a * (p[0] - b)) / ALPHARADBIAS;
                p[1] -= (a * (p[1] - g)) / ALPHARADBIAS;
                p[2] -= (a * (p[2] - r)) / ALPHARADBIAS;
                k -= 1;
            }
        }
    }
}

#[no_mangle]
pub extern "C" fn learn() {
    let ns = current_netsize();
    let initrad = (ns as i32) >> 3;
    let initradius = initrad * RADIUSBIAS;

    let mut st = STATE.lock().unwrap();
    if st.picture_ptr == 0 || st.lengthcount < 3 {
        return;
    }

    let adec = 30 + ((st.samplefac - 1) / 3);
    unsafe { alphadec = adec };

    let len = st.lengthcount;
    let pic = unsafe { std::slice::from_raw_parts(st.picture_ptr as *const u8, len) };

    let samplepixels = (len as i32) / (3 * st.samplefac);
    let delta = samplepixels / NCYCLES;
    let mut alpha = INITALPHA;
    let mut radius = initradius;

    let mut rad = radius >> RADIUSBIASSHIFT;
    if rad <= 1 {
        rad = 0;
    }
    for i in 0..(rad as usize).min(st.radpower.len()) {
        let ii = i as i32;
        st.radpower[i] = alpha * (((rad * rad - ii * ii) * RADBIAS) / (rad * rad));
    }

    eprintln!("beginning 1D learning: initial radius={}", rad);

    let step = if len % PRIME1 != 0 {
        3 * PRIME1
    } else if len % PRIME2 != 0 {
        3 * PRIME2
    } else if len % PRIME3 != 0 {
        3 * PRIME3
    } else {
        3 * PRIME4
    };

    let mut pos = 0usize;
    let mut i = 0i32;
    while i < samplepixels {
        let b = (pic[pos] as i32) << NETBIASSHIFT;
        let g = (pic[pos + 1] as i32) << NETBIASSHIFT;
        let r = (pic[pos + 2] as i32) << NETBIASSHIFT;
        let j = st.contest(ns, b, g, r);

        st.altersingle(alpha, j, b, g, r);
        if rad != 0 {
            st.alterneigh(ns, rad, j, b, g, r);
        }

        pos += step;
        if pos >= len {
            pos -= len;
        }

        i += 1;
        if delta > 0 && i % delta == 0 {
            alpha -= alpha / adec;
            radius -= radius / RADIUSDEC;
            rad = radius >> RADIUSBIASSHIFT;
            if rad <= 1 {
                rad = 0;
            }
            for k in 0..(rad as usize).min(st.radpower.len()) {
                let kk = k as i32;
                st.radpower[k] = alpha * (((rad * rad - kk * kk) * RADBIAS) / (rad * rad));
            }
        }
    }

    eprintln!(
        "finished 1D learning: final alpha={} !",
        (alpha as f32) / (INITALPHA as f32)
    );
}
