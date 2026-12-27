"""
Quadruped, Arachnid, Insectoid, and Winged Beast 3D Rig Builders for Astonia 3:
  - Wolf / Dire Wolf (19)
  - Forest Bear / Mama Bear (12) & Baby Bear (20)
  - Giant Spider / Spider Queen (21)
  - Crustacean / Fire & Ice Creeper (16)
  - Praying Mantis (40)
  - Winged Harpy (11)
"""

import math
import bpy
import bmesh
from mathutils import Vector

from kit_common import (
    add_box,
    add_cone,
    add_ellipsoid,
    add_limb,
    create_action,
    d,
    make_mat,
    new_mesh_part,
)


def build_quadruped(scene, spec: dict):
    """Build a 4-legged dark-fantasy wolf or bear with grounded paws & dynamic trot/lunge."""
    s = spec.get("scale", 1.0)
    is_bear = spec.get("kind", "wolf") == "bear"
    c_fur = spec.get("fur", (0.28, 0.29, 0.33))
    c_ruff = spec.get("ruff", (0.45, 0.46, 0.50))
    c_eye = spec.get("eye", (1.0, 0.68, 0.14))

    m_fur = make_mat("Mat_Fur", c_fur, roughness=0.86)
    m_ruff = make_mat("Mat_Ruff", c_ruff, roughness=0.82)
    m_dark = make_mat("Mat_NoseClaw", (0.08, 0.07, 0.07), roughness=0.55)
    m_eye = make_mat("Mat_Eye", c_eye, c_eye, emission_color=c_eye, emission_strength=4.5)

    arm_data = bpy.data.armatures.new("QuadRig")
    arm_obj = bpy.data.objects.new("QuadRig", arm_data)
    scene.collection.objects.link(arm_obj)
    bpy.context.view_layer.objects.active = arm_obj
    bpy.ops.object.mode_set(mode="EDIT")
    eb = arm_data.edit_bones

    body_z = (0.76 if is_bear else 0.66) * s
    body_l = (0.58 if is_bear else 0.54) * s
    leg_x = (0.24 if is_bear else 0.17) * s

    def bone(name, h, t, parent=None):
        b = eb.new(name)
        b.head = Vector(h)
        b.tail = Vector(t)
        if parent:
            b.parent = eb[parent]
        return b

    bone("root", (0.0, 0.0, body_z), (0.0, -0.20 * s, body_z))
    bone("chest", (0.0, -0.18 * s, body_z), (0.0, -body_l, body_z + 0.06 * s), "root")
    bone("head", (0.0, -body_l, body_z + 0.08 * s), (0.0, -body_l - 0.36 * s, body_z + 0.18 * s), "chest")
    bone("tail", (0.0, body_l * 0.85, body_z), (0.0, body_l * 1.45, body_z - 0.10 * s), "root")

    for tag, sx in [("R", -1.0), ("L", 1.0)]:
        bone(f"leg_f.{tag}", (sx * leg_x, -body_l * 0.62, body_z - 0.04 * s), (sx * leg_x, -body_l * 0.62, 0.04 * s), "chest")
        bone(f"leg_b.{tag}", (sx * leg_x, body_l * 0.62, body_z - 0.04 * s), (sx * leg_x, body_l * 0.62, 0.04 * s), "root")

    bpy.ops.object.mode_set(mode="OBJECT")
    for pb in arm_obj.pose.bones:
        pb.rotation_mode = "XYZ"

    # Torso & Haunches
    bm_b = bmesh.new()
    add_ellipsoid(bm_b, Vector((0.0, 0.12 * s, body_z)), ((0.27 if is_bear else 0.19) * s, 0.44 * s, (0.26 if is_bear else 0.20) * s))
    new_mesh_part(scene, "Quad_Back", bm_b, m_fur, "root", arm_obj)

    bm_c = bmesh.new()
    add_ellipsoid(bm_c, Vector((0.0, -0.32 * s, body_z + 0.06 * s)), ((0.31 if is_bear else 0.22) * s, 0.34 * s, (0.30 if is_bear else 0.23) * s))
    new_mesh_part(scene, "Quad_Chest", bm_c, m_ruff, "chest", arm_obj)

    # Head, Snout, Ears, Glowing Eyes
    hc = Vector((0.0, -body_l - 0.14 * s, body_z + 0.16 * s))
    bm_h = bmesh.new()
    add_ellipsoid(bm_h, hc, ((0.20 if is_bear else 0.15) * s, 0.18 * s, (0.18 if is_bear else 0.14) * s))
    add_cone(bm_h, hc + Vector((0.0, -0.20 * s, -0.04 * s)), (0.11 if is_bear else 0.09) * s, 0.045 * s, 0.24 * s, segs=10, rot_euler=(d(92.0), 0.0, 0.0))
    for sx in (-1.0, 1.0):
        if is_bear:
            add_ellipsoid(bm_h, hc + Vector((sx * 0.14 * s, 0.02 * s, 0.14 * s)), (0.055 * s, 0.045 * s, 0.055 * s), segs=8, rings=6)
        else:
            add_cone(bm_h, hc + Vector((sx * 0.10 * s, 0.03 * s, 0.16 * s)), 0.048 * s, 0.008 * s, 0.16 * s, segs=6, rot_euler=(d(-10.0), sx * d(14.0), 0.0))
    new_mesh_part(scene, "Quad_Head", bm_h, m_fur, "head", arm_obj)

    bm_n = bmesh.new()
    add_ellipsoid(bm_n, hc + Vector((0.0, -0.31 * s, -0.03 * s)), (0.045 * s, 0.038 * s, 0.034 * s), segs=8, rings=6)
    new_mesh_part(scene, "Quad_Nose", bm_n, m_dark, "head", arm_obj)

    bm_e = bmesh.new()
    for sx in (-1.0, 1.0):
        add_ellipsoid(bm_e, hc + Vector((sx * 0.075 * s, -0.14 * s, 0.04 * s)), (0.022 * s, 0.018 * s, 0.018 * s), segs=8, rings=6)
    new_mesh_part(scene, "Quad_Eyes", bm_e, m_eye, "head", arm_obj)

    # Tail
    bm_t = bmesh.new()
    if is_bear:
        add_ellipsoid(bm_t, Vector((0.0, body_l * 0.95, body_z - 0.02 * s)), (0.08 * s, 0.09 * s, 0.08 * s), segs=8, rings=6)
    else:
        add_limb(bm_t, Vector((0.0, body_l * 0.80, body_z)), Vector((0.0, body_l * 1.48, body_z - 0.14 * s)), 0.075 * s, 0.045 * s, segs=8)
    new_mesh_part(scene, "Quad_Tail", bm_t, m_ruff, "tail", arm_obj)

    # 4 Legs + Paws
    r_leg = (0.105 if is_bear else 0.068) * s
    for tag, sx in [("R", -1.0), ("L", 1.0)]:
        for fb, py, bname in [("F", -body_l * 0.62, f"leg_f.{tag}"), ("B", body_l * 0.62, f"leg_b.{tag}")]:
            bm_l = bmesh.new()
            add_limb(bm_l, Vector((sx * leg_x, py, body_z - 0.04 * s)), Vector((sx * leg_x, py, 0.07 * s)), r_leg, r_leg * 0.72, segs=8)
            add_ellipsoid(bm_l, Vector((sx * leg_x, py - 0.05 * s, 0.05 * s)), (r_leg * 0.95, r_leg * 1.25, 0.055 * s), segs=8, rings=6)
            new_mesh_part(scene, f"Quad_Leg_{fb}_{tag}", bm_l, m_fur, bname, arm_obj)

    def pose_idle(bones, t):
        w = math.sin(t * math.tau)
        w2 = math.cos(t * math.tau)
        bones["root"].location = (0.0, 0.0, 0.0)
        bones["chest"].rotation_euler = (d(2.0 * w), 0.0, 0.0)
        bones["head"].rotation_euler = (d(-4.0 * w), 0.0, d(12.0 * w2))
        bones["tail"].rotation_euler = (d(6.0 * w), 0.0, d(18.0 * w2))

    def pose_walk(bones, t):
        ph = t * math.tau
        sw = math.sin(ph)
        bones["root"].location = (0.0, 0.0, -0.03 * abs(sw) * s)
        bones["chest"].rotation_euler = (d(4.0 * math.cos(ph)), 0.0, d(6.0 * sw))
        bones["head"].rotation_euler = (d(-5.0 * math.cos(ph)), 0.0, d(-4.0 * sw))
        bones["tail"].rotation_euler = (0.0, 0.0, d(14.0 * sw))
        bones["leg_f.R"].rotation_euler = (d(32.0 * sw), 0.0, 0.0)
        bones["leg_b.L"].rotation_euler = (d(30.0 * sw), 0.0, 0.0)
        bones["leg_f.L"].rotation_euler = (d(-32.0 * sw), 0.0, 0.0)
        bones["leg_b.R"].rotation_euler = (d(-30.0 * sw), 0.0, 0.0)

    def pose_attack(bones, t):
        lunge = math.sin(t * math.pi)
        bones["root"].location = (0.0, -0.18 * lunge * s, 0.04 * lunge * s)
        bones["chest"].rotation_euler = (d(-26.0 * lunge), 0.0, 0.0)
        bones["head"].rotation_euler = (d(18.0 * lunge), 0.0, 0.0)
        bones["leg_f.R"].rotation_euler = (d(-52.0 * lunge), 0.0, 0.0)
        bones["leg_f.L"].rotation_euler = (d(-42.0 * lunge), 0.0, 0.0)

    def pose_death(bones, t):
        bones["root"].location = (0.0, 0.0, -body_z * 0.65 * t)
        bones["root"].rotation_euler = (0.0, d(84.0 * t), d(15.0 * t))
        bones["head"].rotation_euler = (d(20.0 * t), 0.0, 0.0)

    actions = {
        "idle": create_action(arm_obj, "idle", 52, pose_idle, root_bone="root", loop=True),
        "walk": create_action(arm_obj, "walk", 20, pose_walk, root_bone="root", loop=True),
        "attack1": create_action(arm_obj, "attack1", 20, pose_attack, root_bone="root", loop=False),
        "cast": create_action(arm_obj, "cast", 20, pose_attack, root_bone="root", loop=False),
        "death": create_action(arm_obj, "death", 22, pose_death, root_bone="root", loop=False),
    }
    return arm_obj, actions


def build_arachnid(scene, spec: dict):
    """Build Giant Spider (21), Crustacean/Creeper (16), or Praying Mantis (40)."""
    kind = spec.get("kind", "spider")
    s = spec.get("scale", 1.0)
    c_shell = spec.get("shell", (0.10, 0.09, 0.12))
    c_accent = spec.get("accent", (0.62, 0.10, 0.10))
    c_eye = spec.get("eye", (1.0, 0.15, 0.10))

    m_shell = make_mat("Mat_Shell", c_shell, metallic=0.22, roughness=0.36)
    m_acc = make_mat("Mat_Acc", c_accent, metallic=0.15, roughness=0.45)
    m_eye = make_mat("Mat_Eye", c_eye, c_eye, emission_color=c_eye, emission_strength=4.5)

    arm_data = bpy.data.armatures.new("ArachRig")
    arm_obj = bpy.data.objects.new("ArachRig", arm_data)
    scene.collection.objects.link(arm_obj)
    bpy.context.view_layer.objects.active = arm_obj
    bpy.ops.object.mode_set(mode="EDIT")
    eb = arm_data.edit_bones

    body_z = (0.72 if kind == "mantis" else 0.44) * s

    def bone(name, h, t, parent=None):
        b = eb.new(name)
        b.head = Vector(h)
        b.tail = Vector(t)
        if parent:
            b.parent = eb[parent]
        return b

    bone("root", (0.0, 0.0, body_z), (0.0, -0.25 * s, body_z))
    bone("legs_a", (0.0, 0.0, body_z), (0.0, -0.1 * s, body_z - 0.1 * s), "root")
    bone("legs_b", (0.0, 0.0, body_z), (0.0, 0.1 * s, body_z - 0.1 * s), "root")
    bone("claws", (0.0, -0.25 * s, body_z), (0.0, -0.60 * s, body_z), "root")

    bpy.ops.object.mode_set(mode="OBJECT")
    for pb in arm_obj.pose.bones:
        pb.rotation_mode = "XYZ"

    # Carapace & Abdomen
    bm_body = bmesh.new()
    if kind == "mantis":
        add_ellipsoid(bm_body, Vector((0.0, 0.25 * s, body_z)), (0.18 * s, 0.42 * s, 0.18 * s))
        add_limb(bm_body, Vector((0.0, -0.05 * s, body_z + 0.04 * s)), Vector((0.0, -0.28 * s, body_z + 0.52 * s)), 0.10 * s, 0.08 * s, segs=10)
        add_ellipsoid(bm_body, Vector((0.0, -0.34 * s, body_z + 0.62 * s)), (0.14 * s, 0.11 * s, 0.11 * s))
    elif kind == "crab":
        add_ellipsoid(bm_body, Vector((0.0, 0.05 * s, body_z)), (0.48 * s, 0.36 * s, 0.22 * s))
    else:
        add_ellipsoid(bm_body, Vector((0.0, -0.18 * s, body_z)), (0.24 * s, 0.26 * s, 0.18 * s))
        add_ellipsoid(bm_body, Vector((0.0, 0.38 * s, body_z + 0.10 * s)), (0.36 * s, 0.44 * s, 0.30 * s))
    new_mesh_part(scene, "Arach_Body", bm_body, m_shell, "root", arm_obj)

    bm_mark = bmesh.new()
    if kind == "spider":
        add_ellipsoid(bm_mark, Vector((0.0, 0.40 * s, body_z + 0.38 * s)), (0.12 * s, 0.16 * s, 0.05 * s), segs=8, rings=6)
    elif kind == "crab":
        add_ellipsoid(bm_mark, Vector((0.0, 0.05 * s, body_z + 0.18 * s)), (0.30 * s, 0.22 * s, 0.08 * s), segs=10, rings=6)
    else:
        add_box(bm_mark, Vector((0.0, 0.28 * s, body_z + 0.14 * s)), (0.26 * s, 0.56 * s, 0.04 * s))
    new_mesh_part(scene, "Arach_Accent", bm_mark, m_acc, "root", arm_obj)

    # Eyes
    bm_e = bmesh.new()
    ez = (body_z + 0.64 * s) if kind == "mantis" else (body_z + 0.08 * s)
    ey = (-0.42 * s) if kind == "mantis" else (-0.40 * s if kind == "spider" else -0.32 * s)
    for sx in (-1.0, 1.0):
        add_ellipsoid(bm_e, Vector((sx * 0.08 * s, ey, ez)), (0.032 * s, 0.025 * s, 0.028 * s), segs=8, rings=6)
        if kind == "spider":
            add_ellipsoid(bm_e, Vector((sx * 0.14 * s, ey + 0.05 * s, ez - 0.02 * s)), (0.022 * s, 0.020 * s, 0.020 * s), segs=6, rings=5)
    new_mesh_part(scene, "Arach_Eyes", bm_e, m_eye, "root", arm_obj)

    # Mandibles / Pincers / Scythes
    bm_cl = bmesh.new()
    for sx in (-1.0, 1.0):
        if kind == "crab":
            p0 = Vector((sx * 0.34 * s, -0.24 * s, body_z))
            p1 = Vector((sx * 0.52 * s, -0.58 * s, body_z + 0.08 * s))
            add_limb(bm_cl, p0, p1, 0.075 * s, 0.095 * s, segs=8)
            add_ellipsoid(bm_cl, p1 + Vector((-sx * 0.06 * s, -0.14 * s, 0.02 * s)), (0.12 * s, 0.18 * s, 0.09 * s))
        elif kind == "mantis":
            p0 = Vector((sx * 0.14 * s, -0.24 * s, body_z + 0.42 * s))
            p1 = Vector((sx * 0.26 * s, -0.58 * s, body_z + 0.14 * s))
            p2 = Vector((sx * 0.16 * s, -0.78 * s, body_z - 0.10 * s))
            add_limb(bm_cl, p0, p1, 0.045 * s, 0.038 * s, segs=8)
            add_limb(bm_cl, p1, p2, 0.045 * s, 0.014 * s, segs=6)
        else:
            p0 = Vector((sx * 0.11 * s, -0.36 * s, body_z - 0.02 * s))
            p1 = Vector((sx * 0.16 * s, -0.56 * s, body_z - 0.14 * s))
            add_limb(bm_cl, p0, p1, 0.048 * s, 0.015 * s, segs=6)
    new_mesh_part(scene, "Arach_Claws", bm_cl, m_acc, "claws", arm_obj)

    # Alternating articulated leg groups (A and B) for scuttling walk!
    n_pairs = 3 if kind == "mantis" else 4
    bm_la, bm_lb = bmesh.new(), bmesh.new()
    for i in range(n_pairs):
        y_off = (-0.20 + i * (0.48 / max(n_pairs - 1, 1))) * s
        span_x = (0.72 if kind == "spider" else 0.62) * s
        knee_z = body_z + 0.24 * s
        for sx in (-1.0, 1.0):
            target = bm_la if (i % 2 == 0) else bm_lb
            p0 = Vector((sx * 0.18 * s, y_off, body_z))
            p1 = Vector((sx * span_x * 0.68, y_off * 1.35, knee_z))
            p2 = Vector((sx * span_x, y_off * 1.65, 0.02 * s))
            add_limb(target, p0, p1, 0.038 * s, 0.028 * s, segs=6)
            add_limb(target, p1, p2, 0.028 * s, 0.014 * s, segs=6)
    new_mesh_part(scene, "Arach_LegsA", bm_la, m_shell, "legs_a", arm_obj)
    new_mesh_part(scene, "Arach_LegsB", bm_lb, m_shell, "legs_b", arm_obj)

    def pose_idle(bones, t):
        w = math.sin(t * math.tau)
        bones["root"].location = (0.0, 0.0, 0.0)
        bones["claws"].rotation_euler = (d(8.0 * w), 0.0, 0.0)

    def pose_walk(bones, t):
        sw = math.sin(t * math.tau)
        bones["root"].location = (0.0, 0.0, -0.02 * abs(sw) * s)
        bones["legs_a"].rotation_euler = (d(12.0 * sw), 0.0, d(10.0 * sw))
        bones["legs_b"].rotation_euler = (d(-12.0 * sw), 0.0, d(-10.0 * sw))
        bones["claws"].rotation_euler = (d(6.0 * sw), 0.0, 0.0)

    def pose_attack(bones, t):
        l = math.sin(t * math.pi)
        bones["root"].location = (0.0, -0.15 * l * s, 0.0)
        bones["claws"].rotation_euler = (d(-42.0 * l), 0.0, 0.0)

    def pose_death(bones, t):
        bones["root"].location = (0.0, 0.0, -body_z * 0.6 * t)
        bones["root"].rotation_euler = (d(180.0 * t), 0.0, 0.0)

    actions = {
        "idle": create_action(arm_obj, "idle", 48, pose_idle, root_bone="root", loop=True),
        "walk": create_action(arm_obj, "walk", 18, pose_walk, root_bone="root", loop=True),
        "attack1": create_action(arm_obj, "attack1", 20, pose_attack, root_bone="root", loop=False),
        "cast": create_action(arm_obj, "cast", 20, pose_attack, root_bone="root", loop=False),
        "death": create_action(arm_obj, "death", 22, pose_death, root_bone="root", loop=False),
    }
    return arm_obj, actions
