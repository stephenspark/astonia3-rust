"""
Reusable 2D Painterly Isometric HD Sprite Pipeline for Astonia 3.

Provides:
  1. Pure-Python `.pak` sprite reader (`read_pak_sprite(spr_id)`) returning
     exact `(w, h, xoff, yoff, rgba)` from `assets/gfx/*.pak`.
  2. Exact 3x3 seamless periodic `(u, v)` metatile slicer (`slice_ground_3x3`)
     for Astonia's 9-tile ground sets (`(x % 3) + (y % 3) * 3`), preserving
     the exact interlocking `.pak` / `HEAD` alpha masks with zero tile seams.
  3. Clean white-background alpha extractor (`extract_white_bg_prop`) with
     border flood-fill, interior-hole cutout (wheel spokes, tree branches,
     railing gaps), color decontamination (zero white halo), and supersampled
     area downscaling aligned to the exact legacy 4x bounding box.
"""

import collections
import os
import struct
import zlib
import numpy as np
import bpy

REPO = r"C:\PersonalProjects\astonia3-modded"
GFX_DIR = os.path.join(REPO, "assets", "gfx")
GFX_HD_DIR = os.path.join(REPO, "assets", "gfx_hd")

_PAK_CACHE = {}


def hd_path(spr_id: int) -> str:
    bucket = (spr_id // 1000) * 1000
    return os.path.join(GFX_HD_DIR, f"{bucket:08d}", f"{spr_id:08d}.png")


def _load_pak(bucket: int):
    if bucket in _PAK_CACHE:
        return _PAK_CACHE[bucket]
    path = os.path.join(GFX_DIR, f"{bucket:08d}.pak")
    if not os.path.exists(path):
        _PAK_CACHE[bucket] = None
        return None
    data = open(path, "rb").read()
    _savetime, dat_cnt = struct.unpack_from("<ii", data, 0)
    dat = {}
    last_off = 0
    last_tot = 0
    for i in range(dat_cnt):
        off, tot, did, dtype = struct.unpack_from("<IIii", data, 8 + i * 16)
        dat[did] = (off, tot, dtype)
        last_off, last_tot = off, tot
    pal_off = last_off + last_tot
    pal_cnt = struct.unpack_from("<I", data, pal_off)[0] & 0x00FFFFFF
    pal = struct.unpack_from(f"<{pal_cnt}H", data, pal_off + 4)
    entry = (data, dat, pal)
    _PAK_CACHE[bucket] = entry
    return entry


def _rgb555_to_f32(c: int):
    r = ((c >> 10) & 0x1F) / 31.0
    g = ((c >> 5) & 0x1F) / 31.0
    b = (c & 0x1F) / 31.0
    return r, g, b


def read_pak_sprite(spr_id: int):
    """Return `(w, h, xoff, yoff, rgba_f32)` from `assets/gfx/*.pak`, or None."""
    bucket = (spr_id // 1000) * 1000
    entry = _load_pak(bucket)
    if entry is None:
        return None
    data, dat, pal = entry
    if spr_id not in dat:
        return None
    off, tot, dtype = dat[spr_id]
    rec = data[off : off + tot]
    compsize, realsize = struct.unpack_from("<II", rec, 0)
    uncomp = zlib.decompress(rec[8 : 8 + compsize])
    meta = 8 + compsize
    xres, yres, xoff, yoff = struct.unpack_from("<HHhh", rec, meta)
    pixels = xres * yres
    rgba = np.zeros((pixels, 4), dtype=np.float32)

    pos = 0
    if dtype == 1:
        for i in range(pixels):
            a = uncomp[pos]; pos += 1
            if a != 0:
                r, g, b = uncomp[pos], uncomp[pos + 1], uncomp[pos + 2]
                pos += 3
                rgba[i] = (r / 31.0, g / 31.0, b / 31.0, a / 31.0)
    elif dtype == 2:
        for i in range(pixels):
            a = uncomp[pos]; pos += 1
            if a != 0:
                p = uncomp[pos]; pos += 1
                r, g, b = _rgb555_to_f32(pal[p])
                rgba[i] = (r, g, b, a / 31.0)
    elif dtype == 3:
        pal_cnt = len(pal)
        if pal_cnt <= 128:
            amask = (128 | 64) if pal_cnt <= 64 else 128
            for i in range(pixels):
                byte = uncomp[pos]; pos += 1
                if byte != 0:
                    raw_a = byte & amask
                    a = 31 if raw_a == amask else (raw_a >> 3)
                    p = byte & (~amask)
                    r, g, b = _rgb555_to_f32(pal[p])
                    rgba[i] = (r, g, b, a / 31.0)
        else:
            alphas = uncomp[pos : pos + pixels]
            pos += pixels
            for i in range(pixels):
                a = alphas[i]
                if a != 0:
                    p = uncomp[pos]; pos += 1
                    r, g, b = _rgb555_to_f32(pal[p])
                    rgba[i] = (r, g, b, a / 31.0)
    return xres, yres, xoff, yoff, rgba.reshape((yres, xres, 4))


def load_rgba_srgb(path: str) -> np.ndarray:
    img = bpy.data.images.load(os.path.abspath(path), check_existing=False)
    img.colorspace_settings.name = "Non-Color"
    w, h = img.size
    buf = np.empty(w * h * 4, dtype=np.float32)
    img.pixels.foreach_get(buf)
    bpy.data.images.remove(img)
    return buf.reshape((h, w, 4))[::-1, :, :].copy()


def save_rgba_srgb(path: str, arr: np.ndarray):
    h, w, _ = arr.shape
    os.makedirs(os.path.dirname(os.path.abspath(path)), exist_ok=True)
    img = bpy.data.images.new(os.path.basename(path), width=w, height=h, alpha=True)
    img.colorspace_settings.name = "Non-Color"
    img.pixels.foreach_set(np.clip(arr[::-1, :, :], 0.0, 1.0).astype(np.float32).ravel())
    img.filepath_raw = os.path.abspath(path)
    img.file_format = "PNG"
    img.save()
    bpy.data.images.remove(img)


def bilinear_sample(img: np.ndarray, x: np.ndarray, y: np.ndarray, wrap: bool = False) -> np.ndarray:
    h, w, _ = img.shape
    if wrap:
        x = np.mod(x, w)
        y = np.mod(y, h)
        x0 = np.floor(x).astype(np.int32) % w
        y0 = np.floor(y).astype(np.int32) % h
        x1 = (x0 + 1) % w
        y1 = (y0 + 1) % h
    else:
        x = np.clip(x, 0.0, w - 1.0001)
        y = np.clip(y, 0.0, h - 1.0001)
        x0 = np.floor(x).astype(np.int32)
        y0 = np.floor(y).astype(np.int32)
        x1 = np.minimum(x0 + 1, w - 1)
        y1 = np.minimum(y0 + 1, h - 1)
    fx = (x - np.floor(x))[..., None]
    fy = (y - np.floor(y))[..., None]
    c00 = img[y0, x0]
    c10 = img[y0, x1]
    c01 = img[y1, x0]
    c11 = img[y1, x1]
    return (c00 * (1.0 - fx) + c10 * fx) * (1.0 - fy) + (c01 * (1.0 - fx) + c11 * fx) * fy


def resize_area_rgba(img: np.ndarray, out_w: int, out_h: int) -> np.ndarray:
    """Premultiplied 4x4 supersampled RGBA resize (zero background bleed)."""
    in_h, in_w, _ = img.shape
    pm = img.copy()
    pm[..., :3] *= pm[..., 3:4]
    ys = (np.arange(out_h, dtype=np.float32)[:, None] + 0.5) * (in_h / out_h)
    xs = (np.arange(out_w, dtype=np.float32)[None, :] + 0.5) * (in_w / out_w)
    dx = (in_w / out_w) / 4.0
    dy = (in_h / out_h) / 4.0
    acc = np.zeros((out_h, out_w, 4), dtype=np.float32)
    for oy in (-1.5, -0.5, 0.5, 1.5):
        for ox in (-1.5, -0.5, 0.5, 1.5):
            acc += bilinear_sample(
                pm,
                np.broadcast_to(xs + ox * dx, (out_h, out_w)),
                np.broadcast_to(ys + oy * dy, (out_h, out_w)),
                wrap=False,
            )
    acc /= 16.0
    out = np.zeros_like(acc)
    a = acc[..., 3:4]
    out[..., 3:4] = a
    out[..., :3] = np.where(a > 1e-4, np.clip(acc[..., :3] / np.maximum(a, 1e-4), 0.0, 1.0), 0.0)
    return out


def upscale_pak_alpha_4x(pak_rgba: np.ndarray, scale: int = 4) -> np.ndarray:
    """Smoothly upscale a legacy `.pak` alpha mask by 4x without introducing gaps."""
    h, w, _ = pak_rgba.shape
    a = pak_rgba[..., 3:4]
    # Bilinear upscale with crisp sigmoid/threshold so interlocking edges stay watertight
    ys = (np.arange(h * scale, dtype=np.float32)[:, None] + 0.5) / scale - 0.5
    xs = (np.arange(w * scale, dtype=np.float32)[None, :] + 0.5) / scale - 0.5
    up = bilinear_sample(a, np.broadcast_to(xs, (h * scale, w * scale)),
                         np.broadcast_to(ys, (h * scale, w * scale)), wrap=False)
    # Keep interlocking coverage airtight (>= 0.42 -> 1.0, smooth anti-aliased edge)
    return np.clip((up - 0.22) / 0.36, 0.0, 1.0)


def slice_ground_3x3(
    src_path: str,
    sprite_ids: list[int],
    slope: float = 0.74,
    span: float = 470.0,
    margin: float = 0.16,
    contrast: float = 1.12,
    tint_rgb: tuple[float, float, float] = (1.0, 1.0, 1.0),
    source_axis_aligned: bool = False,
    preview_path: str | None = None,
):
    """
    Slice a square painterly ground texture into a seamless 3x3 isometric metatile set.
    `sprite_ids` must have length 9 (or 18 for 2 interleaved 3x3 sets; pass 9 at a time).
    Uses exact `.pak` dimensions & 4x interlocking alpha masks for zero tile seams.
    """
    src = load_rgba_srgb(src_path)
    sh, sw, _ = src.shape
    N = 512

    def sample_uv_raw(u_arr, v_arr):
        if source_axis_aligned:
            # Source is already top-down axis-aligned (0/90 deg) or isotropic;
            # sample centered crop in [0, sw) x [0, sh) so mapping (u,v) -> iso projects to 2:1 diamonds!
            sx = sw * 0.5 + (u_arr - 0.5) * (sw * (1.0 - margin * 1.15))
            sy = sh * 0.5 + (v_arr - 0.5) * (sh * (1.0 - margin * 1.15))
            return bilinear_sample(src, sx, sy, wrap=False)
        du = u_arr - 0.5
        dv = v_arr - 0.5
        sx = sw * 0.5 + (du - dv) * span
        sy = sh * 0.5 + (du + dv) * (span * slope)
        return bilinear_sample(src, sx, sy, wrap=False)

    u_grid = np.linspace(0.0, 1.0, N, endpoint=False, dtype=np.float32)[None, :]
    v_grid = np.linspace(0.0, 1.0, N, endpoint=False, dtype=np.float32)[:, None]
    U = np.broadcast_to(u_grid, (N, N))
    V = np.broadcast_to(v_grid, (N, N))

    def blend_w(t):
        m_zone = t > (1.0 - margin)
        frac = np.clip((t - (1.0 - margin)) / margin, 0.0, 1.0)
        return np.where(m_zone, 0.5 * (1.0 + np.cos(np.pi * frac)), 1.0)[..., None]

    wu = blend_w(U)
    wv = blend_w(V)
    c00 = sample_uv_raw(U, V)
    c10 = sample_uv_raw(U - 1.0, V)
    c01 = sample_uv_raw(U, V - 1.0)
    c11 = sample_uv_raw(U - 1.0, V - 1.0)
    uv_tex = (c00 * wu + c10 * (1.0 - wu)) * wv + (c01 * wu + c11 * (1.0 - wu)) * (1.0 - wv)

    rgb = uv_tex[..., :3]
    mean_l = rgb.mean()
    rgb = (rgb - mean_l) * contrast + mean_l
    rgb[..., 0] *= tint_rgb[0]
    rgb[..., 1] *= tint_rgb[1]
    rgb[..., 2] *= tint_rgb[2]
    uv_tex[..., :3] = np.clip(rgb, 0.0, 1.0)
    uv_tex[..., 3] = 1.0

    tiles = []
    for idx, spr_id in enumerate(sprite_ids):
        pak = read_pak_sprite(spr_id)
        if pak is None:
            print(f"  WARN: sprite {spr_id} missing from .pak, skipping")
            continue
        pw_l, ph_l, _xo, _yo, pak_rgba = pak
        alpha_mask = upscale_pak_alpha_4x(pak_rgba, scale=4)
        th, tw, _ = alpha_mask.shape

        gx = idx % 3
        gy = (idx // 3) % 3
        # Slight phase offset if >9 sprites (e.g. second 9-tile variant)
        extra_off = (idx // 9) * 0.5
        cx = (gx - gy) * 80.0
        cy = (gx + gy) * 40.0

        py = np.arange(th, dtype=np.float32)[:, None] - th * 0.5 + 0.5
        px = np.arange(tw, dtype=np.float32)[None, :] - tw * 0.5 + 0.5
        acc = np.zeros((th, tw, 4), dtype=np.float32)
        for oy in (-0.25, 0.25):
            for ox in (-0.25, 0.25):
                sx = cx + px + ox
                sy = cy + py + oy
                u_s = (sx / 480.0 + sy / 240.0 + extra_off) * N
                v_s = (sy / 240.0 - sx / 480.0 + extra_off) * N
                acc += bilinear_sample(
                    uv_tex,
                    np.broadcast_to(u_s, (th, tw)),
                    np.broadcast_to(v_s, (th, tw)),
                    wrap=True,
                )
        acc *= 0.25
        blur = (
            np.roll(acc, 1, 0) + np.roll(acc, -1, 0) +
            np.roll(acc, 1, 1) + np.roll(acc, -1, 1) + acc * 2.0
        ) / 6.0
        sharp = np.clip(acc + (acc - blur) * 0.40, 0.0, 1.0)
        sharp[..., 3:4] = alpha_mask
        sharp[..., :3] = np.where(alpha_mask > 1e-4, sharp[..., :3], 0.0)
        save_rgba_srgb(hd_path(spr_id), sharp)
        tiles.append(sharp)

    if preview_path and len(tiles) >= 9:
        pw, ph = 960, 480
        prev = np.zeros((ph, pw, 4), dtype=np.float32)
        prev[..., 3] = 1.0
        for my in range(6):
            for mx in range(6):
                t = tiles[(mx % 3) + (my % 3) * 3]
                th, tw, _ = t.shape
                tx = int(pw // 2 + (mx - my) * 80 - tw // 2)
                ty = int(40 + (mx + my) * 40 - th // 2)
                if 0 <= ty and ty + th <= ph and 0 <= tx and tx + tw <= pw:
                    dst = prev[ty:ty+th, tx:tx+tw]
                    a = t[..., 3:4]
                    prev[ty:ty+th, tx:tx+tw, :3] = t[..., :3] * a + dst[..., :3] * (1.0 - a)
        save_rgba_srgb(preview_path, prev)
    print(f"  Sliced {len(tiles)} ground tiles ({sprite_ids[0]}..{sprite_ids[-1]})")
    return tiles


def extract_white_bg_rgba(
    src: np.ndarray,
    white_min: float = 0.89,
    white_sat: float = 0.075,
    hole_min: float = 0.93,
    hole_sat: float = 0.055,
    hole_min_area: int = 18,
    hole_mean_luma: float = 0.96,
    remove_holes: bool = True,
) -> np.ndarray:
    """Extract clean RGBA from a pure-white studio background with zero halo."""
    sh, sw, _ = src.shape
    rgb = src[..., :3]
    cmax = rgb.max(axis=2)
    cmin = rgb.min(axis=2)
    sat = cmax - cmin
    luma = 0.299 * rgb[..., 0] + 0.587 * rgb[..., 1] + 0.114 * rgb[..., 2]

    is_white = (cmin > white_min) & (sat < white_sat)
    bg = np.zeros((sh, sw), dtype=bool)
    q = collections.deque()
    for x in range(sw):
        if is_white[0, x]:
            bg[0, x] = True; q.append((0, x))
        if is_white[sh - 1, x]:
            bg[sh - 1, x] = True; q.append((sh - 1, x))
    for y in range(sh):
        if is_white[y, 0] and not bg[y, 0]:
            bg[y, 0] = True; q.append((y, 0))
        if is_white[y, sw - 1] and not bg[y, sw - 1]:
            bg[y, sw - 1] = True; q.append((y, sw - 1))
    while q:
        cy, cx = q.popleft()
        for ny, nx in ((cy - 1, cx), (cy + 1, cx), (cy, cx - 1), (cy, cx + 1)):
            if 0 <= ny < sh and 0 <= nx < sw and not bg[ny, nx] and is_white[ny, nx]:
                bg[ny, nx] = True
                q.append((ny, nx))

    if remove_holes:
        hole_cand = (~bg) & (cmin > hole_min) & (sat < hole_sat)
        visited = np.zeros((sh, sw), dtype=bool)
        ys_c, xs_c = np.where(hole_cand)
        for y0, x0 in zip(ys_c.tolist(), xs_c.tolist()):
            if visited[y0, x0]:
                continue
            comp = []
            cq = collections.deque([(y0, x0)])
            visited[y0, x0] = True
            while cq:
                cy, cx = cq.popleft()
                comp.append((cy, cx))
                for ny, nx in ((cy - 1, cx), (cy + 1, cx), (cy, cx - 1), (cy, cx + 1)):
                    if 0 <= ny < sh and 0 <= nx < sw and not visited[ny, nx] and hole_cand[ny, nx]:
                        visited[ny, nx] = True
                        cq.append((ny, nx))
            if len(comp) >= hole_min_area:
                vals = [luma[py, px] for py, px in comp]
                if (sum(vals) / len(vals)) >= hole_mean_luma:
                    for py, px in comp:
                        bg[py, px] = True

    bg_d1 = bg | np.roll(bg, 1, 0) | np.roll(bg, -1, 0) | np.roll(bg, 1, 1) | np.roll(bg, -1, 1)
    bg_d2 = bg_d1 | np.roll(bg_d1, 1, 0) | np.roll(bg_d1, -1, 0) | np.roll(bg_d1, 1, 1) | np.roll(bg_d1, -1, 1)
    edge_ring = bg_d2 & (~bg)

    alpha = np.where(bg, 0.0, 1.0).astype(np.float32)
    edge_a = np.clip((0.97 - luma) / 0.55, 0.0, 1.0)
    alpha = np.where(edge_ring & (luma > 0.42) & (sat < 0.15), np.minimum(alpha, edge_a), alpha)

    clean_rgb = rgb.copy()
    semi = (alpha > 0.02) & (alpha < 0.995)
    a3 = np.maximum(alpha[..., None], 0.08)
    decontam = np.clip((rgb - (1.0 - alpha[..., None]) * 1.0) / a3, 0.0, 1.0)
    clean_rgb = np.where(semi[..., None], decontam, clean_rgb)
    fringe1 = bg_d1 & (~bg)
    clean_rgb = np.where(fringe1[..., None] & (luma[..., None] > 0.45), clean_rgb * 0.72, clean_rgb)
    clean_rgb = np.where(alpha[..., None] <= 0.02, 0.0, clean_rgb)
    alpha = np.where(alpha <= 0.02, 0.0, alpha)
    return np.concatenate([clean_rgb, alpha[..., None]], axis=2)


def fit_rgba_to_pak_sprite(
    rgba: np.ndarray,
    spr_id: int,
    scale_mult: int = 4,
    fill_mode: str = "contain",
    flip_x: bool = False,
    tint_rgb: tuple[float, float, float] = (1.0, 1.0, 1.0),
    max_dim: int = 512,
) -> np.ndarray:
    """
    Fit an extracted RGBA subject cleanly onto sprite `spr_id`'s exact legacy
    4x canvas (capped at `max_dim` = 512 for the GPU atlas) anchored bottom-center
    to the legacy sprite's opaque bounding box!
    """
    pak = read_pak_sprite(spr_id)
    if pak is None:
        raise ValueError(f"Sprite {spr_id} not found in .pak")
    pw, ph, _xo, _yo, pak_rgba = pak
    # Cap canvas to ATLAS_MAX_SPRITE (512) while preserving exact aspect ratio!
    eff_scale = min(float(scale_mult), max_dim / max(pw, 1), max_dim / max(ph, 1))
    out_w = max(4, int(round(pw * eff_scale)))
    out_h = max(4, int(round(ph * eff_scale)))

    # Legacy opaque bbox in output canvas coords
    py_nz, px_nz = np.where(pak_rgba[..., 3] > 0.05)
    if len(py_nz) > 0:
        hx0 = int(round(px_nz.min() * eff_scale))
        hx1 = int(round((px_nz.max() + 1) * eff_scale)) - 1
        hy0 = int(round(py_nz.min() * eff_scale))
        hy1 = int(round((py_nz.max() + 1) * eff_scale)) - 1
    else:
        hx0, hx1, hy0, hy1 = 0, out_w - 1, 0, out_h - 1

    work = rgba[:, ::-1, :].copy() if flip_x else rgba.copy()
    if tint_rgb != (1.0, 1.0, 1.0):
        work[..., 0] = np.clip(work[..., 0] * tint_rgb[0], 0.0, 1.0)
        work[..., 1] = np.clip(work[..., 1] * tint_rgb[1], 0.0, 1.0)
        work[..., 2] = np.clip(work[..., 2] * tint_rgb[2], 0.0, 1.0)

    sy, sx = np.where(work[..., 3] > 0.12)
    if len(sy) == 0:
        raise ValueError(f"Extracted RGBA for {spr_id} is completely empty!")
    sy0, sy1 = max(0, int(sy.min()) - 1), min(work.shape[0], int(sy.max()) + 2)
    sx0, sx1 = max(0, int(sx.min()) - 1), min(work.shape[1], int(sx.max()) + 2)
    cropped = work[sy0:sy1, sx0:sx1]
    ch, cw, _ = cropped.shape

    tw = max(1, hx1 - hx0 + 1)
    th = max(1, hy1 - hy0 + 1)
    if fill_mode == "stretch":
        nw, nh = tw, th
    else:
        s = min(tw / cw, th / ch)
        nw = max(1, int(round(cw * s)))
        nh = max(1, int(round(ch * s)))

    resized = resize_area_rgba(cropped, nw, nh)
    canvas = np.zeros((out_h, out_w, 4), dtype=np.float32)
    px0 = max(0, min(out_w - nw, int(round((hx0 + hx1 + 1) * 0.5 - nw * 0.5))))
    py0 = max(0, min(out_h - nh, int(round(hy1 + 1 - nh))))
    canvas[py0:py0+nh, px0:px0+nw] = resized
    save_rgba_srgb(hd_path(spr_id), canvas)
    return canvas


def split_grid_cells(src_path: str, rows: int, cols: int, inset_px: int = 8) -> list[np.ndarray]:
    """Split a generated `rows x cols` sprite sheet cleanly into individual cell arrays."""
    arr = load_rgba_srgb(src_path)
    h, w, _ = arr.shape
    ch = h // rows
    cw = w // cols
    cells = []
    for r in range(rows):
        for c in range(cols):
            y0 = r * ch + inset_px
            y1 = (r + 1) * ch - inset_px
            x0 = c * cw + inset_px
            x1 = (c + 1) * cw - inset_px
            cells.append(arr[y0:y1, x0:x1].copy())
    return cells
