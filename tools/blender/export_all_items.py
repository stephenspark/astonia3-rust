#!/usr/bin/env python3
"""
Standalone Modular 3D Equipment Prop Exporter for Astonia 3.

Exports rigid hand-socketed 3D weapons, staves, shields, arcane orbs, and lit/unlit
handheld torches into:
  assets/models/items/<equip_id>/model.glb

IDs match `astonia_proto::EQUIP_*`:
  1  = Dagger
  2  = Sword
  3  = Two-Handed Greatsword
  4  = Battle Axe
  5  = Arcane Mage Staff (classic Astonia triangular head)
  6  = Unlit Wooden Torch
  7  = Lit Warm Torch (HDR glowing flame!)
  8  = Knight Shield
  9  = Arcane Focus Orb
  10 = Lit Emerald Magical Torch
  11 = Lit Sapphire Magical Torch

Coordinate convention:
  Authored in local hand-socket space with grip centered at `(0, 0, 0)` and the
  weapon/shaft extending along `+Z` (which Blender's glTF exporter maps to `+Y`,
  aligning directly with the `weapon.R` / `weapon.L` bone's head->tail axis!).
"""

import math
import os
import sys
import time

import bpy
import bmesh
from mathutils import Euler, Matrix, Vector

MODELS_DIR = os.path.join(os.path.dirname(os.path.abspath(__file__)), "models")
if MODELS_DIR not in sys.path:
    sys.path.insert(0, MODELS_DIR)

from kit_common import add_box, add_cone, add_ellipsoid, add_limb, bake_vertex_patina, d, make_mat, set_smooth


def _part(scene, name, bm, mat, smooth=True):
    mesh = bpy.data.meshes.new(name)
    bm.to_mesh(mesh)
    bm.free()
    obj = bpy.data.objects.new(name, mesh)
    scene.collection.objects.link(obj)
    obj.data.materials.append(mat)
    if smooth:
        set_smooth(obj)
    bake_vertex_patina(obj)
    return obj


def _export_rigid_glb(scene, parts, out_path: str) -> float:
    os.makedirs(os.path.dirname(os.path.abspath(out_path)), exist_ok=True)
    if len(parts) > 1:
        bpy.ops.object.select_all(action="DESELECT")
        for o in parts:
            o.select_set(True)
        bpy.context.view_layer.objects.active = parts[0]
        bpy.ops.object.join()
    bpy.ops.export_scene.gltf(
        filepath=out_path,
        export_format="GLB",
        export_apply=True,
        export_texcoords=True,
        export_normals=True,
        export_materials="EXPORT",
        export_animations=False,
        export_skins=False,
    )
    return os.path.getsize(out_path) / 1024.0


def _common_mats(glow_col=(1.0, 0.56, 0.14)):
    return {
        "steel": make_mat("Item_Steel", (0.76, 0.80, 0.86), (0.30, 0.32, 0.38), metallic=0.92, roughness=0.22),
        "iron": make_mat("Item_Iron", (0.34, 0.36, 0.40), (0.14, 0.15, 0.18), metallic=0.84, roughness=0.40),
        "gold": make_mat("Item_Gold", (0.86, 0.68, 0.24), (0.38, 0.26, 0.08), metallic=0.86, roughness=0.28),
        "leather": make_mat("Item_Leather", (0.28, 0.16, 0.08), (0.10, 0.05, 0.03), metallic=0.0, roughness=0.72),
        "wood": make_mat("Item_Wood", (0.32, 0.20, 0.10), (0.12, 0.07, 0.03), metallic=0.0, roughness=0.78),
        "char": make_mat("Item_Char", (0.14, 0.11, 0.09), (0.05, 0.04, 0.03), metallic=0.0, roughness=0.92),
        "crest": make_mat("Item_Crest", (0.18, 0.28, 0.52), (0.08, 0.12, 0.24), metallic=0.1, roughness=0.62),
        "glow": make_mat("Item_Glow", glow_col, glow_col, emission_color=glow_col, emission_strength=6.2),
    }


def build_blade(scene, blen: float, bw: float, gw: float, tilt_deg: float = -18.0):
    m = _common_mats()
    rot = Euler((d(tilt_deg), 0.0, 0.0), "XYZ").to_matrix().to_4x4()
    parts = []

    bm_g = bmesh.new()
    bmesh.ops.create_cone(bm_g, cap_ends=True, segments=8, radius1=0.020, radius2=0.022, depth=0.20, matrix=rot)
    parts.append(_part(scene, "Grip", bm_g, m["leather"]))

    bm_h = bmesh.new()
    bmesh.ops.create_cube(bm_h, size=1.0, matrix=rot @ Matrix.Translation((0.0, 0.0, 0.10)) @ Matrix.Diagonal((gw, 0.036, 0.036, 1.0)))
    bmesh.ops.create_uvsphere(bm_h, u_segments=8, v_segments=6, radius=0.034, matrix=rot @ Matrix.Translation((0.0, 0.0, -0.12)))
    parts.append(_part(scene, "Hilt", bm_h, m["gold"]))

    bm_b = bmesh.new()
    bmesh.ops.create_cube(bm_b, size=1.0, matrix=rot @ Matrix.Translation((0.0, 0.0, 0.12 + blen * 0.5)) @ Matrix.Diagonal((bw, 0.018, blen, 1.0)))
    bmesh.ops.create_cone(
        bm_b, cap_ends=True, segments=4, radius1=bw * 0.72, radius2=0.002, depth=0.18,
        matrix=rot @ Matrix.Translation((0.0, 0.0, 0.12 + blen + 0.08)) @ Matrix.Diagonal((1.0, 0.30, 1.0, 1.0)),
    )
    parts.append(_part(scene, "Blade", bm_b, m["steel"], smooth=False))
    return parts


def build_axe(scene):
    m = _common_mats()
    rot = Euler((d(-18.0), 0.0, 0.0), "XYZ").to_matrix().to_4x4()
    parts = []
    bm_p = bmesh.new()
    bmesh.ops.create_cone(bm_p, cap_ends=True, segments=8, radius1=0.024, radius2=0.028, depth=0.92, matrix=rot @ Matrix.Translation((0.0, 0.0, 0.36)))
    parts.append(_part(scene, "Haft", bm_p, m["wood"]))
    bm_hd = bmesh.new()
    top = rot @ Matrix.Translation((0.0, 0.0, 0.76))
    bmesh.ops.create_cube(bm_hd, size=1.0, matrix=top @ Matrix.Translation((0.0, -0.09, 0.0)) @ Matrix.Diagonal((0.028, 0.26, 0.28, 1.0)))
    bmesh.ops.create_cube(bm_hd, size=1.0, matrix=top @ Matrix.Translation((0.0, 0.06, 0.0)) @ Matrix.Diagonal((0.055, 0.10, 0.12, 1.0)))
    parts.append(_part(scene, "Head", bm_hd, m["steel"], smooth=False))
    return parts


def build_staff(scene):
    m = _common_mats((0.30, 0.80, 1.0))
    # Tilt upright (+42 deg X) so the staff stands proudly vertical above shoulder height!
    rot = Euler((d(42.0), 0.0, 0.0), "XYZ").to_matrix().to_4x4()
    parts = []
    slen = 1.72
    bm_s = bmesh.new()
    bmesh.ops.create_cone(bm_s, cap_ends=True, segments=10, radius1=0.022, radius2=0.028, depth=slen, matrix=rot @ Matrix.Translation((0.0, 0.0, 0.34)))
    parts.append(_part(scene, "Shaft", bm_s, m["wood"]))

    top = rot @ Matrix.Translation((0.0, 0.0, 0.34 + slen * 0.5))
    bm_tr = bmesh.new()
    p_bot = Vector((0.0, 0.0, 0.0))
    p_l = Vector((-0.14, 0.0, 0.24))
    p_r = Vector((0.14, 0.0, 0.24))
    for a, b in ((p_bot, p_l), (p_bot, p_r), (p_l, p_r)):
        add_limb(bm_tr, top @ a, top @ b, 0.022, 0.022, segs=8)
    parts.append(_part(scene, "TriHead", bm_tr, m["gold"]))

    bm_orb = bmesh.new()
    bmesh.ops.create_uvsphere(bm_orb, u_segments=10, v_segments=8, radius=0.062, matrix=top @ Matrix.Translation((0.0, 0.0, 0.14)))
    parts.append(_part(scene, "Orb", bm_orb, m["glow"]))
    return parts


def build_torch(scene, lit: bool, flame_col=(1.0, 0.56, 0.14)):
    m = _common_mats(flame_col)
    # Tilt upright (+46 deg X) so the character holds the flaming torch proudly aloft!
    rot = Euler((d(46.0), 0.0, 0.0), "XYZ").to_matrix().to_4x4()
    parts = []
    bm_h = bmesh.new()
    bmesh.ops.create_cone(bm_h, cap_ends=True, segments=8, radius1=0.022, radius2=0.036, depth=0.58, matrix=rot @ Matrix.Translation((0.0, 0.0, 0.22)))
    parts.append(_part(scene, "TorchWood", bm_h, m["wood"]))

    bm_c = bmesh.new()
    bmesh.ops.create_cone(bm_c, cap_ends=True, segments=10, radius1=0.044, radius2=0.056, depth=0.09, matrix=rot @ Matrix.Translation((0.0, 0.0, 0.48)))
    parts.append(_part(scene, "TorchCollar", bm_c, m["iron"]))

    bm_t = bmesh.new()
    bmesh.ops.create_uvsphere(bm_t, u_segments=8, v_segments=6, radius=0.048, matrix=rot @ Matrix.Translation((0.0, 0.0, 0.54)))
    parts.append(_part(scene, "TorchPitch", bm_t, m["char"]))

    if lit:
        bm_fl = bmesh.new()
        bmesh.ops.create_cone(bm_fl, cap_ends=True, segments=10, radius1=0.072, radius2=0.010, depth=0.25, matrix=rot @ Matrix.Translation((0.0, 0.0, 0.66)))
        bmesh.ops.create_uvsphere(bm_fl, u_segments=8, v_segments=6, radius=0.064, matrix=rot @ Matrix.Translation((0.0, 0.0, 0.57)))
        parts.append(_part(scene, "TorchFlame", bm_fl, m["glow"]))
    return parts


def build_shield(scene):
    m = _common_mats()
    # Mounted cleanly on the outer side of the left hand/forearm
    mat = Matrix.Translation((0.08, -0.02, 0.02)) @ Euler((0.0, d(82.0), 0.0), "XYZ").to_matrix().to_4x4()
    parts = []
    bm_body = bmesh.new()
    bmesh.ops.create_cube(bm_body, size=1.0, matrix=mat @ Matrix.Diagonal((0.44, 0.40, 0.036, 1.0)))
    bmesh.ops.create_cone(
        bm_body, cap_ends=True, segments=4, radius1=0.26, radius2=0.02, depth=0.28,
        matrix=mat @ Matrix.Translation((-0.32, 0.0, 0.0)) @ Euler((0.0, d(90.0), 0.0), "XYZ").to_matrix().to_4x4() @ Matrix.Diagonal((0.16, 1.0, 1.0, 1.0)),
    )
    parts.append(_part(scene, "ShieldFace", bm_body, m["crest"], smooth=False))
    bm_rim = bmesh.new()
    bmesh.ops.create_uvsphere(bm_rim, u_segments=10, v_segments=8, radius=0.075, matrix=mat @ Matrix.Translation((0.02, 0.0, 0.024)) @ Matrix.Diagonal((1.0, 1.0, 0.5, 1.0)))
    parts.append(_part(scene, "ShieldBoss", bm_rim, m["gold"]))
    return parts


def build_orb(scene):
    m = _common_mats((0.35, 0.84, 1.0))
    bm = bmesh.new()
    bmesh.ops.create_uvsphere(bm, u_segments=12, v_segments=8, radius=0.082, matrix=Matrix.Translation((0.0, -0.06, 0.08)))
    return [_part(scene, "ArcaneOrb", bm, m["glow"])]


ITEM_ROSTER = {
    1: ("Dagger", lambda sc: build_blade(sc, 0.44, 0.046, 0.14)),
    2: ("Sword", lambda sc: build_blade(sc, 0.88, 0.068, 0.22)),
    3: ("Two-Handed Sword", lambda sc: build_blade(sc, 1.24, 0.088, 0.30)),
    4: ("Battle Axe", lambda sc: build_axe(sc)),
    5: ("Arcane Staff", lambda sc: build_staff(sc)),
    6: ("Unlit Torch", lambda sc: build_torch(sc, lit=False)),
    7: ("Lit Warm Torch", lambda sc: build_torch(sc, lit=True, flame_col=(1.0, 0.58, 0.14))),
    8: ("Knight Shield", lambda sc: build_shield(sc)),
    9: ("Arcane Orb", lambda sc: build_orb(sc)),
    10: ("Emerald Torch", lambda sc: build_torch(sc, lit=True, flame_col=(0.24, 0.98, 0.40))),
    11: ("Sapphire Torch", lambda sc: build_torch(sc, lit=True, flame_col=(0.30, 0.68, 1.0))),
}


def main():
    t0 = time.time()
    total_kb = 0.0
    for idx, (eid, (name, fn)) in enumerate(ITEM_ROSTER.items(), 1):
        bpy.ops.wm.read_factory_settings(use_empty=True)
        scene = bpy.context.scene
        parts = fn(scene)
        out_path = os.path.join("assets", "models", "items", str(eid), "model.glb")
        kb = _export_rigid_glb(scene, parts, out_path)
        total_kb += kb
        print(f"[{idx:02d}/{len(ITEM_ROSTER):02d}] item={eid:2d} ({name:20s}) -> {kb:5.1f} KiB")
    print(f"[export_items] Exported {len(ITEM_ROSTER)} modular 3D props ({total_kb:.1f} KiB) in {time.time()-t0:.1f}s")


if __name__ == "__main__":
    main()
