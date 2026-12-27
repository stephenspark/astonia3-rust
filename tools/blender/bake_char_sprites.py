#!/usr/bin/env python3
"""
Astonia 3 Headless Blender 5.3+ Isometric Character Sprite Sheet Baker.

Usage (procedural builder):
  blender --background --python tools/blender/bake_char_sprites.py -- \
      --builder tools/blender/models/skeleton.py \
      --archetype 8 --name "Skeleton Warrior" \
      --frames 16 --size 192 --dirs 8

Usage (external rigged .glb / .gltf / .fbx / .blend):
  blender --background --python tools/blender/bake_char_sprites.py -- \
      --input path/to/character.glb \
      --archetype 8 --name "Skeleton Warrior" \
      --frames 24 --size 192 --dirs 8 \
      --action-map idle=Idle,walk=Walk,attack1=Slash,cast=Cast,death=Death

Outputs into assets/gfx_hd/chars/<archetype>/:
  - manifest.toml
  - idle.png, walk.png, attack1.png, cast.png, death.png (8 rows × N cols)
"""

import argparse
import importlib.util
import math
import os
import sys
import tempfile

import bpy
import mathutils
import numpy as np


# Exact Astonia 3 8-direction rotation table matching DIRXADD / DIRYADD in sprite/mod.rs:
#   zdir 0: (+1, +1) SE (down-right)    -> +45 deg
#   zdir 1: ( 0, +2) S  (straight down) ->   0 deg (facing camera -Y)
#   zdir 2: (-1, +1) SW (down-left)     -> -45 deg
#   zdir 3: (-2,  0) W  (straight left) -> -90 deg
#   zdir 4: (-1, -1) NW (up-left)       -> -135 deg
#   zdir 5: ( 0, -2) N  (straight up)   -> -180 deg (away from camera)
#   zdir 6: (+1, -1) NE (up-right)      -> +135 deg
#   zdir 7: (+2,  0) E  (straight right)-> +90 deg
def zdir_to_rot_z(zdir: int, total_dirs: int = 8) -> float:
    if total_dirs == 8:
        return math.radians((1 - zdir) * 45.0)
    if total_dirs == 4:
        # 4-dir rows map to zdir 0, 2, 4, 6 (SE, SW, NW, NE)
        return math.radians((1 - zdir * 2) * 45.0)
    step = 360.0 / max(total_dirs, 1)
    return math.radians(45.0 - zdir * step)


def parse_args():
    argv = sys.argv
    if "--" in argv:
        argv = argv[argv.index("--") + 1 :]
    else:
        argv = []

    p = argparse.ArgumentParser(description="Bake isometric character sprite sheets for Astonia 3.")
    src = p.add_mutually_exclusive_group(required=True)
    src.add_argument("--builder", help="Path to procedural Python character builder module.")
    src.add_argument("--input", help="Path to external rigged .glb/.gltf/.fbx/.blend character.")

    p.add_argument("--archetype", type=int, required=True, help="Base Astonia archetype ID (e.g. 8).")
    p.add_argument("--name", default="", help="Human-readable archetype name for manifest.toml.")
    p.add_argument("--out-dir", default="", help="Output directory (defaults to assets/gfx_hd/chars/<archetype>).")
    p.add_argument("--frames", type=int, default=16, help="Frames per action (e.g. 16 or 24).")
    p.add_argument("--idle-frames", type=int, default=0, help="Override frame count for idle (0 = same as --frames).")
    p.add_argument("--dirs", type=int, default=8, choices=[4, 8], help="Directions per action (8 recommended).")
    p.add_argument("--size", type=int, default=192, help="Pixel width/height of each frame cell.")
    p.add_argument("--display-size", type=float, default=92.0, help="Logical display_w/display_h in Astonia pixels.")
    p.add_argument("--ortho-scale", type=float, default=2.85, help="Orthographic camera scale in meters.")
    p.add_argument("--target-z", type=float, default=0.987, help="Camera look-at Z height in meters (sets foot_y).")
    p.add_argument("--target-height", type=float, default=1.85, help="Auto-normalize external model height (meters).")
    p.add_argument("--actions", default="idle,walk,attack1,cast,death", help="Comma-separated action names to bake.")
    p.add_argument("--action-map", default="", help="Map logical=BlenderAction pairs for external models.")
    p.add_argument("--idle-fps", type=float, default=12.0, help="Idle playback FPS written to manifest.toml.")
    p.add_argument("--samples", type=int, default=16, help="EEVEE TAA render samples per frame.")
    p.add_argument("--preview", default="", help="Optional path to save a high-res 512px front-3/4 hero preview PNG.")
    return p.parse_args(argv)


def clear_scene():
    bpy.ops.wm.read_factory_settings(use_empty=True)


def setup_render_engine(scene, size: int, samples: int):
    scene.render.engine = "BLENDER_EEVEE"
    scene.render.resolution_x = size
    scene.render.resolution_y = size
    scene.render.resolution_percentage = 100
    scene.render.film_transparent = True
    scene.render.image_settings.file_format = "PNG"
    scene.render.image_settings.color_mode = "RGBA"
    scene.render.image_settings.color_depth = "8"
    scene.render.image_settings.compression = 15

    # EEVEE quality settings (defensive across Blender 5.x minor updates)
    eevee = scene.eevee
    if hasattr(eevee, "taa_render_samples"):
        eevee.taa_render_samples = samples
    if hasattr(eevee, "use_gtao"):
        eevee.use_gtao = True
    if hasattr(eevee, "use_raytracing"):
        eevee.use_raytracing = False  # Crisp deterministic shadows without temporal flicker across frames

    # Dark-fantasy color management: rich metallic/bone contrast without muddy blacks
    scene.view_settings.view_transform = "AgX"
    try:
        scene.view_settings.look = "AgX - Medium High Contrast"
    except Exception:
        pass
    scene.view_settings.exposure = 0.20
    scene.view_settings.gamma = 1.0


def setup_isometric_camera_and_lights(scene, ortho_scale: float, target_z: float):
    # True 2:1 orthographic isometric camera: 30 deg elevation -> 60 deg X rotation
    cam_data = bpy.data.cameras.new("IsoCam")
    cam_data.type = "ORTHO"
    cam_data.ortho_scale = ortho_scale
    cam_data.clip_start = 0.1
    cam_data.clip_end = 100.0
    cam_obj = bpy.data.objects.new("IsoCam", cam_data)
    scene.collection.objects.link(cam_obj)

    dist = 14.0
    elev = math.radians(30.0)
    cam_obj.location = (0.0, -dist * math.cos(elev), target_z + dist * math.sin(elev))
    cam_obj.rotation_euler = (math.radians(60.0), 0.0, 0.0)
    scene.camera = cam_obj

    # Subtle cool-slate ambient world (keeps dark armor/bone readable on dim tiles)
    world = bpy.data.worlds.new("IsoWorld")
    scene.world = world
    if world.node_tree is None and hasattr(world, "use_nodes"):
        world.use_nodes = True
    bg = world.node_tree.nodes.get("Background") if world.node_tree else None
    if bg is not None:
        bg.inputs[0].default_value = (0.14, 0.16, 0.21, 1.0)
        bg.inputs[1].default_value = 0.65

    def add_sun(name, rot_deg, energy, color, angle_deg=8.0):
        ldata = bpy.data.lights.new(name, type="SUN")
        ldata.energy = energy
        ldata.color = color
        ldata.angle = math.radians(angle_deg)
        lobj = bpy.data.objects.new(name, ldata)
        lobj.rotation_euler = tuple(math.radians(a) for a in rot_deg)
        scene.collection.objects.link(lobj)
        return lobj

    # 1. Warm torch/sun upper-left key light (matches Astonia's isometric world lighting)
    add_sun("KeyLight", (48.0, 12.0, -34.0), energy=3.8, color=(1.0, 0.93, 0.82), angle_deg=10.0)
    # 2. Cool moonlit steel-blue right rim light (gives sharp silhouette separation on dark floors)
    add_sun("RimLight", (68.0, -10.0, 138.0), energy=2.1, color=(0.66, 0.80, 1.0), angle_deg=14.0)
    # 3. Soft warm-neutral front-right fill so facing-front details never crush to black
    add_sun("FillLight", (32.0, 0.0, 32.0), energy=1.15, color=(0.86, 0.89, 0.96), angle_deg=25.0)

    return cam_obj


def load_builder_character(builder_path: str, scene):
    spec = importlib.util.spec_from_file_location("astonia_char_builder", builder_path)
    if spec is None or spec.loader is None:
        raise RuntimeError(f"Could not load builder script: {builder_path}")
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    if not hasattr(mod, "build_character"):
        raise RuntimeError(f"Builder {builder_path} must define build_character(scene)")
    result = mod.build_character(scene)
    return result["root"], result["armature"], result["actions"]


def import_external_character(input_path: str, scene, target_height: float, action_map_str: str):
    ext = os.path.splitext(input_path)[1].lower()
    before_objs = set(bpy.data.objects)
    if ext in (".glb", ".gltf"):
        bpy.ops.import_scene.gltf(filepath=input_path)
    elif ext == ".fbx":
        bpy.ops.import_scene.fbx(filepath=input_path)
    elif ext == ".blend":
        with bpy.data.libraries.load(input_path, link=False) as (data_from, data_to):
            data_to.objects = list(data_from.objects)
            data_to.actions = list(data_from.actions)
        for obj in data_to.objects:
            if obj is not None:
                scene.collection.objects.link(obj)
    else:
        raise RuntimeError(f"Unsupported model extension '{ext}' (use .glb, .gltf, .fbx, or .blend)")

    imported = [o for o in bpy.data.objects if o not in before_objs]
    if not imported:
        raise RuntimeError(f"No objects imported from {input_path}")

    armature = next((o for o in imported if o.type == "ARMATURE"), None)

    # Create turntable root empty and parent all top-level imported objects to it
    root = bpy.data.objects.new("CharTurntableRoot", None)
    scene.collection.objects.link(root)
    for o in imported:
        if o.parent is None:
            o.parent = root

    # Measure mesh world bounding box to auto-ground to Z=0 and normalize height
    bpy.context.view_layer.update()
    min_x = min_y = min_z = 1e9
    max_x = max_y = max_z = -1e9
    for o in imported:
        if o.type != "MESH":
            continue
        for corner in o.bound_box:
            wc = o.matrix_world @ mathutils.Vector(corner)
            min_x = min(min_x, wc.x)
            min_y = min(min_y, wc.y)
            min_z = min(min_z, wc.z)
            max_x = max(max_x, wc.x)
            max_y = max(max_y, wc.y)
            max_z = max(max_z, wc.z)

    height = max_z - min_z
    if height > 1e-4 and target_height > 0.0:
        scale = target_height / height
        cx = 0.5 * (min_x + max_x)
        cy = 0.5 * (min_y + max_y)
        for o in imported:
            if o.parent == root:
                o.location = ((o.location.x - cx) * scale, (o.location.y - cy) * scale, (o.location.z - min_z) * scale)
                o.scale = (o.scale.x * scale, o.scale.y * scale, o.scale.z * scale)

    # Parse explicit --action-map or auto-match bpy.data.actions by substring
    explicit = {}
    if action_map_str:
        for pair in action_map_str.split(","):
            if "=" in pair:
                k, v = pair.split("=", 1)
                explicit[k.strip().lower()] = v.strip()

    all_actions = list(bpy.data.actions)
    actions = {}
    synonyms = {
        "idle": ["idle", "stand", "breath"],
        "walk": ["walk", "run", "march", "move"],
        "attack1": ["attack", "slash", "swing", "strike", "melee"],
        "cast": ["cast", "spell", "magic"],
        "death": ["death", "die", "fall"],
    }
    for logical, hints in synonyms.items():
        chosen = None
        if logical in explicit:
            chosen = bpy.data.actions.get(explicit[logical])
        if chosen is None:
            for act in all_actions:
                low = act.name.lower()
                if any(h in low for h in hints):
                    chosen = act
                    break
        if chosen is not None:
            start, end = chosen.frame_range
            actions[logical] = {
                "action": chosen,
                "start": float(start),
                "end": float(max(end, start + 1.0)),
                "loop": logical in ("idle", "walk"),
            }
    if not actions and all_actions:
        act = all_actions[0]
        start, end = act.frame_range
        actions["idle"] = {"action": act, "start": float(start), "end": float(max(end, start + 1.0)), "loop": True}

    return root, armature, actions


def assign_action(armature, act_info):
    if armature is None:
        return
    if armature.animation_data is None:
        armature.animation_data_create()
    action = act_info["action"]
    armature.animation_data.action = action
    # Blender 4.4+/5.x slotted actions: ensure the first compatible slot is bound
    if hasattr(armature.animation_data, "action_slot") and hasattr(action, "slots"):
        for slot in action.slots:
            if slot.target_id_type in ("OBJECT", "UNSPECIFIED"):
                armature.animation_data.action_slot = slot
                break


def load_png_rgba_top_down(path: str, w: int, h: int) -> np.ndarray:
    img = bpy.data.images.load(path, check_existing=False)
    try:
        arr = np.empty(w * h * 4, dtype=np.float32)
        img.pixels.foreach_get(arr)
        arr = arr.reshape((h, w, 4))
        # Flip vertically so row 0 is top of image
        return arr[::-1, :, :].copy()
    finally:
        bpy.data.images.remove(img)


def save_sheet_png(path: str, rgba_top_down: np.ndarray):
    h, w, _ = rgba_top_down.shape
    # Flip back to Blender bottom-up layout
    bottom_up = np.ascontiguousarray(rgba_top_down[::-1, :, :], dtype=np.float32)
    img = bpy.data.images.new("_astonia_sheet_out", width=w, height=h, alpha=True, float_buffer=False)
    try:
        img.colorspace_settings.name = "sRGB"
        img.pixels.foreach_set(bottom_up.ravel())
        img.filepath_raw = path
        img.file_format = "PNG"
        img.save()
    finally:
        bpy.data.images.remove(img)


def bake_action_sheet(
    scene,
    root,
    armature,
    act_name: str,
    act_info: dict,
    dirs: int,
    frames: int,
    size: int,
    out_png: str,
    tmp_frame_png: str,
):
    assign_action(armature, act_info)
    f_start = float(act_info["start"])
    f_end = float(act_info["end"])
    is_loop = bool(act_info.get("loop", act_name in ("idle", "walk")))

    sheet = np.zeros((dirs * size, frames * size, 4), dtype=np.float32)
    scene.render.filepath = tmp_frame_png

    for d in range(dirs):
        root.rotation_euler = (0.0, 0.0, zdir_to_rot_z(d, dirs))
        for f in range(frames):
            if frames <= 1:
                t = 0.0
            elif is_loop:
                t = f / float(frames)
            else:
                t = f / float(frames - 1)
            frame_val = f_start + t * (f_end - f_start)
            whole = int(math.floor(frame_val))
            sub = frame_val - whole
            scene.frame_set(whole, subframe=sub)
            bpy.context.view_layer.update()
            bpy.ops.render.render(write_still=True)

            cell = load_png_rgba_top_down(tmp_frame_png, size, size)
            y0 = d * size
            x0 = f * size
            sheet[y0 : y0 + size, x0 : x0 + size, :] = cell

    save_sheet_png(out_png, sheet)
    print(f"[bake] {act_name}: saved {out_png} ({frames * size}x{dirs * size}, {dirs} dirs x {frames} frames)")


def render_hero_preview(scene, root, armature, act_info, preview_path: str, samples: int):
    assign_action(armature, act_info)
    scene.frame_set(int(act_info["start"]))
    root.rotation_euler = (0.0, 0.0, math.radians(28.0))
    old_x, old_y = scene.render.resolution_x, scene.render.resolution_y
    scene.render.resolution_x = 512
    scene.render.resolution_y = 512
    if hasattr(scene.eevee, "taa_render_samples"):
        scene.eevee.taa_render_samples = max(samples, 32)
    scene.render.filepath = preview_path
    bpy.context.view_layer.update()
    bpy.ops.render.render(write_still=True)
    scene.render.resolution_x = old_x
    scene.render.resolution_y = old_y
    if hasattr(scene.eevee, "taa_render_samples"):
        scene.eevee.taa_render_samples = samples
    print(f"[bake] hero preview saved to {preview_path}")


def write_manifest(
    out_dir: str,
    archetype: int,
    name: str,
    size: int,
    display_size: float,
    foot_y: float,
    baked_specs: list,
    idle_fps: float,
):
    lines = [
        "# Generated by tools/blender/bake_char_sprites.py",
        f"archetype = {archetype}",
        f'name = "{name}"',
        f"frame_w = {size}",
        f"frame_h = {size}",
        f"display_w = {display_size:.1f}",
        f"display_h = {display_size:.1f}",
        "foot_x = 0.50",
        f"foot_y = {foot_y:.4f}",
        "",
    ]
    for anim_name, filename, dirs, frames, is_loop in baked_specs:
        lines.append(f"[anim.{anim_name}]")
        lines.append(f'file = "{filename}"')
        lines.append(f"dirs = {dirs}")
        lines.append(f"frames = {frames}")
        if anim_name == "idle":
            lines.append(f"fps = {idle_fps:.1f}")
        lines.append(f"loop = {'true' if is_loop else 'false'}")
        lines.append("")

    manifest_path = os.path.join(out_dir, "manifest.toml")
    with open(manifest_path, "w", encoding="utf-8", newline="\n") as f:
        f.write("\n".join(lines))
    print(f"[bake] wrote {manifest_path}")


def main():
    args = parse_args()
    out_dir = os.path.abspath(args.out_dir or os.path.join("assets", "gfx_hd", "chars", str(args.archetype)))
    os.makedirs(out_dir, exist_ok=True)
    char_name = args.name or f"Archetype {args.archetype}"

    clear_scene()
    scene = bpy.context.scene
    setup_render_engine(scene, args.size, args.samples)
    setup_isometric_camera_and_lights(scene, args.ortho_scale, args.target_z)

    if args.builder:
        root, armature, actions = load_builder_character(args.builder, scene)
    else:
        root, armature, actions = import_external_character(
            args.input, scene, args.target_height, args.action_map
        )

    requested = [a.strip() for a in args.actions.split(",") if a.strip()]
    foot_y = 0.5 + (args.target_z * math.cos(math.radians(30.0))) / args.ortho_scale

    if args.preview and "idle" in actions:
        os.makedirs(os.path.dirname(os.path.abspath(args.preview)), exist_ok=True)
        render_hero_preview(scene, root, armature, actions["idle"], args.preview, args.samples)

    baked_specs = []
    with tempfile.TemporaryDirectory(prefix="astonia_bake_") as tmp_dir:
        tmp_frame_png = os.path.join(tmp_dir, "frame.png")
        for act_name in requested:
            if act_name not in actions:
                print(f"[bake] skipping '{act_name}' (not defined by character)")
                continue
            act_info = actions[act_name]
            n_frames = (args.idle_frames if (act_name == "idle" and args.idle_frames > 0) else args.frames)
            filename = f"{act_name}.png"
            out_png = os.path.join(out_dir, filename)
            bake_action_sheet(
                scene,
                root,
                armature,
                act_name,
                act_info,
                args.dirs,
                n_frames,
                args.size,
                out_png,
                tmp_frame_png,
            )
            is_loop = bool(act_info.get("loop", act_name in ("idle", "walk")))
            baked_specs.append((act_name, filename, args.dirs, n_frames, is_loop))

    if not baked_specs:
        raise RuntimeError("No actions were baked!")

    write_manifest(
        out_dir,
        args.archetype,
        char_name,
        args.size,
        args.display_size,
        foot_y,
        baked_specs,
        args.idle_fps,
    )
    print(f"[bake] DONE -> {out_dir}")


if __name__ == "__main__":
    main()
