"""Convert and slice Nano Banana gritty PBR JPGs into clean 512x512 PNGs for Blender + glTF."""
import os
import bpy
import numpy as np

ART_DIR = r"C:\Users\Stephen\.gemini\antigravity\brain\88758901-f077-432b-8c53-e9de2652d9e6"
OUT_DIR = os.path.abspath(os.path.join("tools", "blender", "textures"))
os.makedirs(OUT_DIR, exist_ok=True)


def save_resized(src_path: str, dst_path: str, size: int = 512):
    img = bpy.data.images.load(src_path, check_existing=False)
    img.scale(size, size)
    img.filepath_raw = dst_path
    img.file_format = "PNG"
    img.save()
    bpy.data.images.remove(img)
    print(f"Saved {dst_path} ({size}x{size})")


def slice_quadrants(src_path: str):
    img = bpy.data.images.load(src_path, check_existing=False)
    w, h = img.size[0], img.size[1]
    px = np.array(img.pixels[:], dtype=np.float32).reshape((h, w, 4))
    bpy.data.images.remove(img)

    hw, hh = w // 2, h // 2
    # Blender pixel rows are bottom-to-top!
    # Top-left = steel plate, Top-right = chainmail, Bottom-left = wool cloth, Bottom-right = saddle leather
    margin = max(8, w // 64)
    quads = {
        "steel_plate.png": px[hh + margin : h - margin, margin : hw - margin, :],
        "chainmail.png": px[hh + margin : h - margin, hw + margin : w - margin, :],
        "wool_cloth.png": px[margin : hh - margin, margin : hw - margin, :],
        "saddle_leather.png": px[margin : hh - margin, hw + margin : w - margin, :],
    }
    for name, arr in quads.items():
        qh, qw = arr.shape[0], arr.shape[1]
        out_img = bpy.data.images.new(name, width=qw, height=qh, alpha=True)
        out_img.pixels.foreach_set(arr.ravel())
        out_img.scale(512, 512)
        dst = os.path.join(OUT_DIR, name)
        out_img.filepath_raw = dst
        out_img.file_format = "PNG"
        out_img.save()
        bpy.data.images.remove(out_img)
        print(f"Saved quadrant {dst} (512x512)")

    # Also generate luma-normalized neutral grayscale detail maps (mean ~0.84) for dyeable
    # 3D character cloth & steel plate so dyes stay vivid while showing crisp woven fabric & rivets!
    for src_key, dst_name in [("wool_cloth.png", "cloth_weave_light.png"), ("steel_plate.png", "steel_light.png")]:
        arr = quads[src_key]
        lum = 0.299 * arr[:, :, 0] + 0.587 * arr[:, :, 1] + 0.114 * arr[:, :, 2]
        mean = float(np.mean(lum)) + 1e-4
        norm = np.clip((lum / mean) * 0.84, 0.32, 1.0)
        rgba = np.stack([norm, norm, norm, np.ones_like(norm)], axis=-1)
        qh, qw = rgba.shape[0], rgba.shape[1]
        out_img = bpy.data.images.new(dst_name, width=qw, height=qh, alpha=True)
        out_img.pixels.foreach_set(rgba.ravel())
        out_img.scale(256, 256)
        dst = os.path.join(OUT_DIR, dst_name)
        out_img.filepath_raw = dst
        out_img.file_format = "PNG"
        out_img.save()
        bpy.data.images.remove(out_img)
        print(f"Saved detail map {dst} (256x256)")


def slice_atlas(src_path: str, tl: str, tr: str, bl: str, br: str):
    img = bpy.data.images.load(src_path, check_existing=False)
    w, h = img.size[0], img.size[1]
    px = np.array(img.pixels[:], dtype=np.float32).reshape((h, w, 4))
    bpy.data.images.remove(img)
    hw, hh = w // 2, h // 2
    margin = max(8, w // 64)
    quads = {
        tl: px[hh + margin : h - margin, margin : hw - margin, :],
        tr: px[hh + margin : h - margin, hw + margin : w - margin, :],
        bl: px[margin : hh - margin, margin : hw - margin, :],
        br: px[margin : hh - margin, hw + margin : w - margin, :],
    }
    for name, arr in quads.items():
        qh, qw = arr.shape[0], arr.shape[1]
        out_img = bpy.data.images.new(name, width=qw, height=qh, alpha=True)
        out_img.pixels.foreach_set(arr.ravel())
        out_img.scale(512, 512)
        dst = os.path.join(OUT_DIR, name)
        out_img.filepath_raw = dst
        out_img.file_format = "PNG"
        out_img.save()
        bpy.data.images.remove(out_img)
        print(f"Saved atlas quadrant {dst} (512x512)")


save_resized(os.path.join(ART_DIR, "tex_flagstone_1798322663356.jpg"), os.path.join(OUT_DIR, "flagstone.png"), 512)
save_resized(os.path.join(ART_DIR, "tex_stone_wall_1798322706310.jpg"), os.path.join(OUT_DIR, "stone_wall.png"), 512)
save_resized(os.path.join(ART_DIR, "tex_aged_oak_1798322719777.jpg"), os.path.join(OUT_DIR, "aged_oak.png"), 512)
slice_quadrants(os.path.join(ART_DIR, "tex_armor_cloth_1798322732847.jpg"))
save_resized(os.path.join(ART_DIR, "tex_moss_grass_1798324040640.jpg"), os.path.join(OUT_DIR, "moss_grass.png"), 512)
save_resized(os.path.join(ART_DIR, "tex_mud_earth_1798324050306.jpg"), os.path.join(OUT_DIR, "mud_earth.png"), 512)
slice_atlas(
    os.path.join(ART_DIR, "tex_biome_stone_1798324060723.jpg"),
    "gothic_stone.png", "limestone.png", "glacial_ice.png", "brick_tan.png",
)
slice_atlas(
    os.path.join(ART_DIR, "tex_nature_fabric_1798324068534.jpg"),
    "tree_bark.png", "foliage.png", "crimson_velvet.png", "cavern_rock.png",
)
