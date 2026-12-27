"""
Dark-Fantasy Monsters, Demons, Golems, Goblins, Harpies, Floating Eyes, and Dragon of Death
3D Rig Builders for Astonia 3.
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


def build_monster_biped(scene, spec: dict):
    """
    Build muscular/hunched/compact monsters:
    Ice Demon (39), Fire Demon (27), Earth Daemon (29), Silver Golem (33), Ice Golem (42),
    Stone Sentinel (41), Swamp Beast (24), Werewolf (37), Grolm (7), Knoger (31),
    Greenling/Goblin (30), Gnome (35), Imp (46), Gnalb (22), Hrus (36), Harpy (11).
    """
    s = spec.get("scale", 1.0)
    bulky = spec.get("bulky", 1.15)
    wings = spec.get("wings", False)
    horns = spec.get("horns", False)
    spikes = spec.get("spikes", False)
    snout = spec.get("snout", False)
    pointed_ears = spec.get("pointed_ears", False)
    tail = spec.get("tail", False)
    core_glow = spec.get("core_glow", False)
    weapon = spec.get("weapon", "claws")  # claws | axe | club | sword | spear | hammer

    c_body = spec.get("body", (0.28, 0.34, 0.42))
    c_armor = spec.get("armor", (0.18, 0.20, 0.24))
    c_eye = spec.get("eye", (0.30, 0.90, 1.0))
    metallic = spec.get("metallic", 0.0)
    roughness = spec.get("roughness", 0.65)

    m_body = make_mat("Mat_MBody", c_body, metallic=metallic, roughness=roughness)
    m_armor = make_mat("Mat_MArmor", c_armor, metallic=0.65 if metallic < 0.5 else metallic, roughness=0.45)
    m_steel = make_mat("Mat_MSteel", (0.62, 0.66, 0.72), metallic=0.88, roughness=0.30)
    m_wood = make_mat("Mat_MWood", (0.28, 0.16, 0.08), roughness=0.80)
    m_eye = make_mat("Mat_MEye", c_eye, c_eye, emission_color=c_eye, emission_strength=5.2)

    arm_data = bpy.data.armatures.new("MonsterRig")
    arm_obj = bpy.data.objects.new("MonsterRig", arm_data)
    scene.collection.objects.link(arm_obj)
    bpy.context.view_layer.objects.active = arm_obj
    bpy.ops.object.mode_set(mode="EDIT")
    eb = arm_data.edit_bones

    def bone(name, h, t, parent=None, conn=False):
        b = eb.new(name)
        b.head = Vector((h[0] * s, h[1] * s, h[2] * s))
        b.tail = Vector((t[0] * s, t[1] * s, t[2] * s))
        if parent:
            b.parent = eb[parent]
            b.use_connect = conn
        return b

    bone("pelvis", (0.0, 0.0, 0.90), (0.0, 0.0, 1.06))
    bone("spine", (0.0, 0.0, 1.06), (0.0, -0.04, 1.50), "pelvis", True)
    bone("head", (0.0, -0.05, 1.52), (0.0, -0.06, 1.84), "spine")

    sh_x = 0.25 * bulky
    bone("arm.R", (-sh_x, -0.02, 1.44), (-sh_x - 0.18, -0.14, 0.88), "spine")
    bone("arm.L", (sh_x, -0.02, 1.44), (sh_x + 0.18, -0.14, 0.88), "spine")

    if wings:
        bone("wing.R", (-0.14, 0.14, 1.42), (-0.72, 0.36, 1.66), "spine")
        bone("wing.L", (0.14, 0.14, 1.42), (0.72, 0.36, 1.66), "spine")

    hip_x = 0.13 * bulky
    bone("thigh.R", (-hip_x, 0.0, 0.88), (-hip_x - 0.02, -0.03, 0.46), "pelvis")
    bone("shin.R", (-hip_x - 0.02, -0.03, 0.46), (-hip_x - 0.03, 0.0, 0.05), "thigh.R", True)
    bone("thigh.L", (hip_x, 0.0, 0.88), (hip_x + 0.02, -0.03, 0.46), "pelvis")
    bone("shin.L", (hip_x + 0.02, -0.03, 0.46), (hip_x + 0.03, 0.0, 0.05), "thigh.L", True)

    bpy.ops.object.mode_set(mode="OBJECT")
    for pb in arm_obj.pose.bones:
        pb.rotation_mode = "XYZ"

    # Pelvis & Loin Harness
    bm_p = bmesh.new()
    add_ellipsoid(bm_p, Vector((0.0, 0.0, 0.92 * s)), (0.19 * bulky * s, 0.14 * s, 0.13 * s))
    if tail:
        add_limb(bm_p, Vector((0.0, 0.12 * s, 0.88 * s)), Vector((0.0, 0.56 * s, 0.62 * s)), 0.05 * s, 0.015 * s, segs=7)
    new_mesh_part(scene, "Mon_Pelvis", bm_p, m_body, "pelvis", arm_obj)

    bm_belt = bmesh.new()
    add_cone(bm_belt, Vector((0.0, 0.0, 0.96 * s)), 0.21 * bulky * s, 0.18 * bulky * s, 0.10 * s, segs=12)
    add_box(bm_belt, Vector((0.0, -0.16 * s, 0.72 * s)), (0.18 * s, 0.03 * s, 0.36 * s), (0.10, 0.0, 0.0))
    new_mesh_part(scene, "Mon_Harness", bm_belt, m_armor, "pelvis", arm_obj)

    # Torso & Shoulder Plates / Spikes / Core
    bm_t = bmesh.new()
    add_cone(bm_t, Vector((0.0, -0.02 * s, 1.28 * s)), 0.17 * bulky * s, 0.25 * bulky * s, 0.48 * s, segs=12)
    add_ellipsoid(bm_t, Vector((0.0, -0.03 * s, 1.42 * s)), (0.26 * bulky * s, 0.17 * s, 0.15 * s))
    new_mesh_part(scene, "Mon_Torso", bm_t, m_body, "spine", arm_obj)

    if spikes or bulky >= 1.15:
        bm_sp = bmesh.new()
        for sx in (-1.0, 1.0):
            add_ellipsoid(bm_sp, Vector((sx * sh_x * s, -0.01 * s, 1.48 * s)), (0.14 * s, 0.15 * s, 0.11 * s))
            if spikes:
                add_cone(bm_sp, Vector((sx * (sh_x + 0.08) * s, 0.02 * s, 1.66 * s)), 0.055 * s, 0.005 * s, 0.28 * s, segs=6, rot_euler=(d(-10.0), sx * d(36.0), 0.0))
        new_mesh_part(scene, "Mon_Shoulders", bm_sp, m_armor, "spine", arm_obj)

    if core_glow:
        bm_co = bmesh.new()
        add_ellipsoid(bm_co, Vector((0.0, -0.17 * s, 1.32 * s)), (0.085 * s, 0.055 * s, 0.105 * s), segs=10, rings=7)
        new_mesh_part(scene, "Mon_Core", bm_co, m_eye, "spine", arm_obj)

    # Head, Horns, Snout, Ears, Glowing Eyes
    hc = Vector((0.0, -0.06 * s, 1.69 * s))
    bm_h = bmesh.new()
    add_ellipsoid(bm_h, hc, (0.135 * s, 0.148 * s, 0.145 * s), segs=12, rings=8)
    if snout:
        add_cone(bm_h, hc + Vector((0.0, -0.18 * s, -0.04 * s)), 0.085 * s, 0.042 * s, 0.22 * s, segs=8, rot_euler=(d(95.0), 0.0, 0.0))
    if pointed_ears:
        for sx in (-1.0, 1.0):
            add_cone(bm_h, hc + Vector((sx * 0.18 * s, 0.02 * s, 0.05 * s)), 0.042 * s, 0.005 * s, 0.22 * s, segs=6, rot_euler=(0.0, sx * d(78.0), 0.0))
    new_mesh_part(scene, "Mon_Head", bm_h, m_body, "head", arm_obj)

    if horns:
        bm_hn = bmesh.new()
        for sx in (-1.0, 1.0):
            add_cone(bm_hn, hc + Vector((sx * 0.16 * s, 0.02 * s, 0.18 * s)), 0.045 * s, 0.006 * s, 0.30 * s, segs=8, rot_euler=(d(-24.0), sx * d(40.0), 0.0))
        new_mesh_part(scene, "Mon_Horns", bm_hn, m_armor, "head", arm_obj)

    bm_e = bmesh.new()
    for sx in (-1.0, 1.0):
        add_ellipsoid(bm_e, hc + Vector((sx * 0.052 * s, -0.138 * s, 0.02 * s)), (0.020 * s, 0.016 * s, 0.016 * s), segs=8, rings=6)
    new_mesh_part(scene, "Mon_Eyes", bm_e, m_eye, "head", arm_obj)

    # Wings (Demons, Imps, Harpies)
    if wings:
        for tag, sx in [("R", -1.0), ("L", 1.0)]:
            bm_w = bmesh.new()
            p0 = Vector((sx * 0.14 * s, 0.14 * s, 1.42 * s))
            p1 = Vector((sx * 0.56 * s, 0.32 * s, 1.72 * s))
            p2 = Vector((sx * 0.82 * s, 0.38 * s, 1.24 * s))
            add_limb(bm_w, p0, p1, 0.036 * s, 0.026 * s, segs=6)
            add_limb(bm_w, p1, p2, 0.026 * s, 0.014 * s, segs=6)
            add_box(bm_w, (p0 + p1 + p2) / 3.0, (0.58 * s, 0.024 * s, 0.44 * s), (d(12.0), sx * d(-18.0), sx * d(-22.0)))
            new_mesh_part(scene, f"Mon_Wing_{tag}", bm_w, m_armor, f"wing.{tag}", arm_obj)

    # Arms, Fists/Claws, and Optional Heavy Weapon
    for tag, sx in [("R", -1.0), ("L", 1.0)]:
        p0 = Vector((sx * sh_x * s, -0.02 * s, 1.44 * s))
        p1 = Vector((sx * (sh_x + 0.14) * s, -0.08 * s, 1.12 * s))
        p2 = Vector((sx * (sh_x + 0.18) * s, -0.18 * s, 0.86 * s))
        bm_a = bmesh.new()
        add_limb(bm_a, p0, p1, 0.075 * bulky * s, 0.062 * bulky * s, segs=8)
        add_limb(bm_a, p1, p2, 0.065 * bulky * s, 0.055 * bulky * s, segs=8)
        add_ellipsoid(bm_a, p2, (0.075 * s, 0.082 * s, 0.075 * s), segs=8, rings=6)
        new_mesh_part(scene, f"Mon_Arm_{tag}", bm_a, m_body, f"arm.{tag}", arm_obj)

    if weapon != "claws":
        hr = Vector((-(sh_x + 0.18) * s, -0.18 * s, 0.86 * s))
        bm_w = bmesh.new()
        if weapon == "axe":
            add_cone(bm_w, hr + Vector((0.0, -0.14 * s, 0.26 * s)), 0.032 * s, 0.036 * s, 1.15 * s, segs=8, rot_euler=(d(45.0), 0.0, 0.0))
            add_box(bm_w, hr + Vector((0.0, -0.46 * s, 0.56 * s)), (0.036 * s, 0.34 * s, 0.36 * s), (d(45.0), 0.0, 0.0))
            new_mesh_part(scene, "Mon_Weapon", bm_w, m_steel, "arm.R", arm_obj, smooth=False)
        elif weapon == "club":
            add_cone(bm_w, hr + Vector((0.0, -0.26 * s, 0.32 * s)), 0.032 * s, 0.11 * s, 1.05 * s, segs=8, rot_euler=(d(52.0), 0.0, 0.0))
            new_mesh_part(scene, "Mon_Weapon", bm_w, m_wood, "arm.R", arm_obj)
        elif weapon == "hammer":
            add_cone(bm_w, hr + Vector((0.0, -0.18 * s, 0.24 * s)), 0.032 * s, 0.034 * s, 1.05 * s, segs=8, rot_euler=(d(48.0), 0.0, 0.0))
            add_box(bm_w, hr + Vector((0.0, -0.44 * s, 0.50 * s)), (0.24 * s, 0.34 * s, 0.24 * s), (d(48.0), 0.0, 0.0))
            new_mesh_part(scene, "Mon_Weapon", bm_w, m_armor, "arm.R", arm_obj, smooth=False)
        else:
            add_box(bm_w, hr + Vector((0.0, -0.34 * s, 0.38 * s)), (0.08 * s, 0.025 * s, 1.10 * s), (d(52.0), 0.0, 0.0))
            new_mesh_part(scene, "Mon_Weapon", bm_w, m_steel, "arm.R", arm_obj, smooth=False)

    # Legs
    for tag, sx in [("R", -1.0), ("L", 1.0)]:
        hip = Vector((sx * hip_x * s, 0.0, 0.88 * s))
        knee = Vector((sx * (hip_x + 0.02) * s, -0.03 * s, 0.46 * s))
        foot = Vector((sx * (hip_x + 0.03) * s, 0.0, 0.05 * s))
        bm_th = bmesh.new()
        add_limb(bm_th, hip, knee, 0.095 * bulky * s, 0.075 * bulky * s, segs=8)
        new_mesh_part(scene, f"Mon_Thigh_{tag}", bm_th, m_body, f"thigh.{tag}", arm_obj)
        bm_sh = bmesh.new()
        add_limb(bm_sh, knee, foot, 0.075 * bulky * s, 0.062 * bulky * s, segs=8)
        add_ellipsoid(bm_sh, foot + Vector((0.0, -0.06 * s, 0.02 * s)), (0.08 * s, 0.13 * s, 0.055 * s), segs=8, rings=6)
        new_mesh_part(scene, f"Mon_Shin_{tag}", bm_sh, m_armor, f"shin.{tag}", arm_obj)

    def pose_idle(bones, t):
        w = math.sin(t * math.tau)
        w2 = math.cos(t * math.tau)
        bones["pelvis"].location = (0.0, 0.0, 0.0)
        bones["spine"].rotation_euler = (d(6.0 + 3.5 * w), 0.0, d(3.0 * w2))
        bones["head"].rotation_euler = (d(-4.0 - 2.0 * w), 0.0, d(8.0 * w2))
        bones["arm.R"].rotation_euler = (d(-12.0 + 5.0 * w), d(8.0), 0.0)
        bones["arm.L"].rotation_euler = (d(-12.0 - 5.0 * w), d(-8.0), 0.0)
        if wings:
            bones["wing.R"].rotation_euler = (0.0, d(10.0 * w), d(12.0 * w))
            bones["wing.L"].rotation_euler = (0.0, d(-10.0 * w), d(-12.0 * w))

    def pose_walk(bones, t):
        ph = t * math.tau
        sw = math.sin(ph)
        bones["pelvis"].location = (0.0, 0.0, -0.045 * abs(sw) * s)
        bones["spine"].rotation_euler = (d(10.0), d(-4.0 * sw), d(-10.0 * sw))
        bones["thigh.R"].rotation_euler = (d(-30.0 * sw), 0.0, 0.0)
        bones["shin.R"].rotation_euler = (d(max(0.0, 42.0 * math.sin(ph - 0.6)) + 6.0), 0.0, 0.0)
        bones["thigh.L"].rotation_euler = (d(30.0 * sw), 0.0, 0.0)
        bones["shin.L"].rotation_euler = (d(max(0.0, 42.0 * math.sin(ph + math.pi - 0.6)) + 6.0), 0.0, 0.0)
        bones["arm.R"].rotation_euler = (d(-10.0 + 26.0 * sw), d(10.0), 0.0)
        bones["arm.L"].rotation_euler = (d(-10.0 - 26.0 * sw), d(-10.0), 0.0)
        if wings:
            bones["wing.R"].rotation_euler = (0.0, d(16.0 * sw), d(18.0 * sw))
            bones["wing.L"].rotation_euler = (0.0, d(-16.0 * sw), d(-18.0 * sw))

    def pose_attack(bones, t):
        if t < 0.35:
            e = (t / 0.35) ** 2
            ax, sp = -110.0 * e, -14.0 * e
        elif t < 0.65:
            e = (t - 0.35) / 0.30
            ax, sp = -110.0 + 130.0 * e, -14.0 + 36.0 * e
        else:
            e = (t - 0.65) / 0.35
            ax, sp = 20.0 * (1.0 - e) - 12.0 * e, 22.0 * (1.0 - e) + 6.0 * e
        bones["pelvis"].location = (0.0, -0.05 * math.sin(t * math.pi) * s, -0.04 * math.sin(t * math.pi) * s)
        bones["spine"].rotation_euler = (d(sp), 0.0, d(30.0 * math.sin(t * math.tau)))
        bones["arm.R"].rotation_euler = (d(ax), d(12.0), 0.0)
        bones["arm.L"].rotation_euler = (d(ax * 0.6), d(-12.0), 0.0)

    def pose_death(bones, t):
        bones["pelvis"].location = (0.0, 0.35 * t * s, -0.82 * t * s)
        bones["pelvis"].rotation_euler = (d(-86.0 * t), d(12.0 * t), d(16.0 * t))
        bones["arm.R"].rotation_euler = (d(-35.0 * t), d(38.0 * t), 0.0)
        bones["arm.L"].rotation_euler = (d(-35.0 * t), d(-38.0 * t), 0.0)

    actions = {
        "idle": create_action(arm_obj, "idle", 56, pose_idle, root_bone="pelvis", loop=True),
        "walk": create_action(arm_obj, "walk", 24, pose_walk, root_bone="pelvis", loop=True),
        "attack1": create_action(arm_obj, "attack1", 24, pose_attack, root_bone="pelvis", loop=False),
        "cast": create_action(arm_obj, "cast", 24, pose_attack, root_bone="pelvis", loop=False),
        "death": create_action(arm_obj, "death", 24, pose_death, root_bone="pelvis", loop=False),
    }
    return arm_obj, actions


def build_floating_orb(scene, spec: dict):
    """Build levitating eldritch Ice Eye / Seeker (44) or Ruby Spirit (45)."""
    c_shell = spec.get("shell", (0.36, 0.68, 0.92))
    c_core = spec.get("core", (0.45, 0.92, 1.0))

    m_shell = make_mat("Mat_OrbShell", c_shell, metallic=0.65, roughness=0.22)
    m_core = make_mat("Mat_OrbCore", c_core, c_core, emission_color=c_core, emission_strength=5.5)

    arm_data = bpy.data.armatures.new("OrbRig")
    arm_obj = bpy.data.objects.new("OrbRig", arm_data)
    scene.collection.objects.link(arm_obj)
    bpy.context.view_layer.objects.active = arm_obj
    bpy.ops.object.mode_set(mode="EDIT")
    eb = arm_data.edit_bones
    b_root = eb.new("root")
    b_root.head, b_root.tail = Vector((0.0, 0.0, 1.05)), Vector((0.0, 0.0, 1.45))
    b_ring = eb.new("ring")
    b_ring.head, b_ring.tail = Vector((0.0, 0.0, 1.05)), Vector((0.0, 0.0, 1.35))
    b_ring.parent = b_root
    bpy.ops.object.mode_set(mode="OBJECT")
    for pb in arm_obj.pose.bones:
        pb.rotation_mode = "XYZ"

    bm_s = bmesh.new()
    add_ellipsoid(bm_s, Vector((0.0, 0.0, 1.10)), (0.28, 0.28, 0.30), segs=14, rings=10)
    new_mesh_part(scene, "Orb_Body", bm_s, m_shell, "root", arm_obj)

    bm_c = bmesh.new()
    add_ellipsoid(bm_c, Vector((0.0, -0.25, 1.10)), (0.14, 0.08, 0.14), segs=10, rings=8)
    new_mesh_part(scene, "Orb_Iris", bm_c, m_core, "root", arm_obj)

    bm_r = bmesh.new()
    for i in range(4):
        ang = i * (math.pi * 0.5)
        px, py = math.cos(ang) * 0.44, math.sin(ang) * 0.44
        add_cone(bm_r, Vector((px, py, 1.10)), 0.065, 0.005, 0.26, segs=4)
    new_mesh_part(scene, "Orb_Shards", bm_r, m_core, "ring", arm_obj, smooth=False)

    def pose_idle(bones, t):
        bones["root"].location = (0.0, 0.0, 0.07 * math.sin(t * math.tau))
        bones["ring"].rotation_euler = (d(15.0 * math.sin(t * math.tau)), 0.0, t * math.tau)

    def pose_attack(bones, t):
        l = math.sin(t * math.pi)
        bones["root"].location = (0.0, -0.22 * l, 0.05 * l)
        bones["ring"].rotation_euler = (0.0, 0.0, t * math.tau * 2.0)

    def pose_death(bones, t):
        bones["root"].location = (0.0, 0.0, -0.88 * t)
        bones["ring"].rotation_euler = (d(90.0 * t), 0.0, t * math.tau)

    actions = {
        "idle": create_action(arm_obj, "idle", 48, pose_idle, root_bone="root", loop=True),
        "walk": create_action(arm_obj, "walk", 24, pose_idle, root_bone="root", loop=True),
        "attack1": create_action(arm_obj, "attack1", 20, pose_attack, root_bone="root", loop=False),
        "cast": create_action(arm_obj, "cast", 20, pose_attack, root_bone="root", loop=False),
        "death": create_action(arm_obj, "death", 22, pose_death, root_bone="root", loop=False),
    }
    return arm_obj, actions


def build_dragon(scene):
    """Build the iconic Dragon of Death (32) with spread bat wings, horned neck & glowing HDR eyes."""
    m_scale = make_mat("Mat_DragScale", (0.16, 0.14, 0.20), (0.05, 0.04, 0.07), metallic=0.35, roughness=0.42)
    m_wing = make_mat("Mat_DragWing", (0.30, 0.08, 0.14), (0.10, 0.03, 0.05), roughness=0.72)
    m_bone = make_mat("Mat_DragBone", (0.72, 0.66, 0.54), roughness=0.55)
    m_eye = make_mat("Mat_DragEye", (1.0, 0.22, 0.45), (1.0, 0.22, 0.45), emission_color=(1.0, 0.22, 0.45), emission_strength=6.0)

    arm_data = bpy.data.armatures.new("DragonRig")
    arm_obj = bpy.data.objects.new("DragonRig", arm_data)
    scene.collection.objects.link(arm_obj)
    bpy.context.view_layer.objects.active = arm_obj
    bpy.ops.object.mode_set(mode="EDIT")
    eb = arm_data.edit_bones

    def bone(name, h, t, parent=None):
        b = eb.new(name)
        b.head, b.tail = Vector(h), Vector(t)
        if parent:
            b.parent = eb[parent]
        return b

    bone("root", (0.0, 0.0, 1.05), (0.0, -0.40, 1.15))
    bone("neck", (0.0, -0.45, 1.25), (0.0, -0.82, 1.95), "root")
    bone("head", (0.0, -0.82, 1.95), (0.0, -1.25, 1.95), "neck")
    bone("tail", (0.0, 0.55, 1.02), (0.0, 1.55, 0.72), "root")
    bone("wing.R", (-0.28, -0.10, 1.38), (-1.45, 0.35, 2.05), "root")
    bone("wing.L", (0.28, -0.10, 1.38), (1.45, 0.35, 2.05), "root")
    for tag, sx in [("R", -1.0), ("L", 1.0)]:
        bone(f"leg_f.{tag}", (sx * 0.34, -0.35, 0.92), (sx * 0.36, -0.38, 0.04), "root")
        bone(f"leg_b.{tag}", (sx * 0.36, 0.42, 0.92), (sx * 0.38, 0.42, 0.04), "root")

    bpy.ops.object.mode_set(mode="OBJECT")
    for pb in arm_obj.pose.bones:
        pb.rotation_mode = "XYZ"

    # Body + Dorsal Bone Spines
    bm_b = bmesh.new()
    add_ellipsoid(bm_b, Vector((0.0, 0.0, 1.10)), (0.38, 0.68, 0.36), segs=14, rings=10)
    new_mesh_part(scene, "Drag_Body", bm_b, m_scale, "root", arm_obj)

    bm_sp = bmesh.new()
    for i in range(5):
        add_cone(bm_sp, Vector((0.0, -0.35 + i * 0.20, 1.48)), 0.05, 0.006, 0.22, segs=5)
    new_mesh_part(scene, "Drag_Spines", bm_sp, m_bone, "root", arm_obj)

    # Neck & Horned Dragon Skull
    bm_n = bmesh.new()
    add_limb(bm_n, Vector((0.0, -0.45, 1.25)), Vector((0.0, -0.82, 1.95)), 0.20, 0.14, segs=10)
    new_mesh_part(scene, "Drag_Neck", bm_n, m_scale, "neck", arm_obj)

    hc = Vector((0.0, -0.92, 1.98))
    bm_h = bmesh.new()
    add_ellipsoid(bm_h, hc, (0.20, 0.26, 0.18), segs=12, rings=8)
    add_cone(bm_h, hc + Vector((0.0, -0.34, -0.04)), 0.14, 0.06, 0.42, segs=8, rot_euler=(d(92.0), 0.0, 0.0))
    new_mesh_part(scene, "Drag_Head", bm_h, m_scale, "head", arm_obj)

    bm_hn = bmesh.new()
    for sx in (-1.0, 1.0):
        add_cone(bm_hn, hc + Vector((sx * 0.20, 0.16, 0.20)), 0.055, 0.008, 0.44, segs=6, rot_euler=(d(-42.0), sx * d(28.0), 0.0))
    new_mesh_part(scene, "Drag_Horns", bm_hn, m_bone, "head", arm_obj)

    bm_e = bmesh.new()
    for sx in (-1.0, 1.0):
        add_ellipsoid(bm_e, hc + Vector((sx * 0.11, -0.20, 0.05)), (0.032, 0.024, 0.024), segs=8, rings=6)
    new_mesh_part(scene, "Drag_Eyes", bm_e, m_eye, "head", arm_obj)

    # Spiked Tail
    bm_tl = bmesh.new()
    add_limb(bm_tl, Vector((0.0, 0.55, 1.02)), Vector((0.0, 1.55, 0.65)), 0.16, 0.04, segs=8)
    new_mesh_part(scene, "Drag_Tail", bm_tl, m_scale, "tail", arm_obj)

    # Massive Bat Wings
    for tag, sx in [("R", -1.0), ("L", 1.0)]:
        bm_wf = bmesh.new()
        p0, p1, p2 = Vector((sx * 0.28, -0.10, 1.38)), Vector((sx * 0.96, 0.18, 2.08)), Vector((sx * 1.48, 0.42, 1.35))
        add_limb(bm_wf, p0, p1, 0.055, 0.040, segs=7)
        add_limb(bm_wf, p1, p2, 0.040, 0.020, segs=6)
        new_mesh_part(scene, f"Drag_WingFrame_{tag}", bm_wf, m_scale, f"wing.{tag}", arm_obj)
        bm_wm = bmesh.new()
        add_box(bm_wm, (p0 + p1 + p2) / 3.0, (1.15, 0.03, 0.78), (d(14.0), sx * d(-16.0), sx * d(-18.0)))
        new_mesh_part(scene, f"Drag_WingMem_{tag}", bm_wm, m_wing, f"wing.{tag}", arm_obj)

    # 4 Legs
    for tag, sx in [("R", -1.0), ("L", 1.0)]:
        for fb, py, bname in [("F", -0.35, f"leg_f.{tag}"), ("B", 0.42, f"leg_b.{tag}")]:
            bm_l = bmesh.new()
            add_limb(bm_l, Vector((sx * 0.35, py, 0.92)), Vector((sx * 0.37, py, 0.06)), 0.13, 0.09, segs=8)
            add_ellipsoid(bm_l, Vector((sx * 0.37, py - 0.08, 0.06)), (0.12, 0.17, 0.065), segs=8, rings=6)
            new_mesh_part(scene, f"Drag_Leg_{fb}_{tag}", bm_l, m_scale, bname, arm_obj)

    def pose_idle(bones, t):
        w = math.sin(t * math.tau)
        bones["root"].location = (0.0, 0.0, 0.0)
        bones["neck"].rotation_euler = (d(5.0 * w), 0.0, d(6.0 * math.cos(t * math.tau)))
        bones["wing.R"].rotation_euler = (0.0, d(12.0 * w), d(10.0 * w))
        bones["wing.L"].rotation_euler = (0.0, d(-12.0 * w), d(-10.0 * w))
        bones["tail"].rotation_euler = (0.0, 0.0, d(14.0 * math.cos(t * math.tau)))

    def pose_walk(bones, t):
        sw = math.sin(t * math.tau)
        bones["root"].location = (0.0, 0.0, -0.04 * abs(sw))
        bones["leg_f.R"].rotation_euler = (d(26.0 * sw), 0.0, 0.0)
        bones["leg_b.L"].rotation_euler = (d(24.0 * sw), 0.0, 0.0)
        bones["leg_f.L"].rotation_euler = (d(-26.0 * sw), 0.0, 0.0)
        bones["leg_b.R"].rotation_euler = (d(-24.0 * sw), 0.0, 0.0)
        bones["wing.R"].rotation_euler = (0.0, d(18.0 * sw), 0.0)
        bones["wing.L"].rotation_euler = (0.0, d(-18.0 * sw), 0.0)

    def pose_attack(bones, t):
        l = math.sin(t * math.pi)
        bones["neck"].rotation_euler = (d(28.0 * l), 0.0, 0.0)
        bones["head"].rotation_euler = (d(-15.0 * l), 0.0, 0.0)
        bones["wing.R"].rotation_euler = (0.0, d(28.0 * l), d(-20.0 * l))
        bones["wing.L"].rotation_euler = (0.0, d(-28.0 * l), d(20.0 * l))

    def pose_death(bones, t):
        bones["root"].location = (0.0, 0.0, -0.85 * t)
        bones["root"].rotation_euler = (0.0, d(82.0 * t), 0.0)

    actions = {
        "idle": create_action(arm_obj, "idle", 56, pose_idle, root_bone="root", loop=True),
        "walk": create_action(arm_obj, "walk", 24, pose_walk, root_bone="root", loop=True),
        "attack1": create_action(arm_obj, "attack1", 24, pose_attack, root_bone="root", loop=False),
        "cast": create_action(arm_obj, "cast", 24, pose_attack, root_bone="root", loop=False),
        "death": create_action(arm_obj, "death", 24, pose_death, root_bone="root", loop=False),
    }
    return arm_obj, actions
