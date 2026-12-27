"""
Bespoke Dark-Fantasy Humanoid 3D Character Studio for Astonia 3.

Generates rigged, animated, PBR-shaded dark-fantasy RPG characters faithfully honoring
Astonia 3's classic .pak silhouettes, postures, clothing cuts, hairstyles/beards,
accessories (merchant quill behind left ear, triangular mage staff, aprons, coin pouches,
smith hammers, alchemy vials, ledgers), and live `c1`/`c2`/`c3` dye channels (`_dye1`/`_dye2`/`_dye3`).

All animations keep boots firmly grounded (zero floating/foot-skating) with ~2.3s breathing idle.
"""

import math
import bpy
import bmesh
from mathutils import Euler, Matrix, Vector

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


def _build_humanoid_rig(scene, scale: float = 1.0, slim: float = 1.0, hunched: float = 0.0):
    arm_data = bpy.data.armatures.new("HumanoidRig")
    arm_obj = bpy.data.objects.new("HumanoidRig", arm_data)
    scene.collection.objects.link(arm_obj)

    bpy.context.view_layer.objects.active = arm_obj
    bpy.ops.object.mode_set(mode="EDIT")
    eb = arm_data.edit_bones

    s = scale
    w = slim
    h_fwd = -0.10 * hunched

    def bone(name, head, tail, parent=None, conn=False):
        b = eb.new(name)
        b.head = Vector((head[0] * s, head[1] * s, head[2] * s))
        b.tail = Vector((tail[0] * s, tail[1] * s, tail[2] * s))
        if parent:
            b.parent = eb[parent]
            b.use_connect = conn
        return b

    bone("pelvis", (0.0, 0.0, 0.94), (0.0, 0.0, 1.08))
    bone("spine", (0.0, 0.0, 1.08), (0.0, h_fwd, 1.48), "pelvis", True)
    bone("head", (0.0, h_fwd - 0.01, 1.50), (0.0, h_fwd - 0.01, 1.84), "spine", False)

    sh_x = 0.22 * w
    bone("upper_arm.R", (-sh_x, h_fwd, 1.44), (-sh_x - 0.12, h_fwd - 0.02, 1.15), "spine", False)
    bone("forearm.R", (-sh_x - 0.12, h_fwd - 0.02, 1.15), (-sh_x - 0.17, h_fwd - 0.15, 0.92), "upper_arm.R", True)
    bone("weapon.R", (-sh_x - 0.17, h_fwd - 0.15, 0.92), (-sh_x - 0.20, h_fwd - 0.34, 1.00), "forearm.R", True)

    bone("upper_arm.L", (sh_x, h_fwd, 1.44), (sh_x + 0.12, h_fwd - 0.02, 1.15), "spine", False)
    bone("forearm.L", (sh_x + 0.12, h_fwd - 0.02, 1.15), (sh_x + 0.15, h_fwd - 0.17, 0.95), "upper_arm.L", True)
    bone("weapon.L", (sh_x + 0.15, h_fwd - 0.17, 0.95), (sh_x + 0.18, h_fwd - 0.34, 1.02), "forearm.L", True)

    hip_x = 0.115 * min(w, 1.12)
    bone("thigh.R", (-hip_x, 0.0, 0.92), (-hip_x - 0.02, -0.03, 0.49), "pelvis", False)
    bone("shin.R", (-hip_x - 0.02, -0.03, 0.49), (-hip_x - 0.03, 0.01, 0.07), "thigh.R", True)
    bone("foot.R", (-hip_x - 0.03, 0.01, 0.07), (-hip_x - 0.04, -0.15, 0.02), "shin.R", True)

    bone("thigh.L", (hip_x, 0.0, 0.92), (hip_x + 0.02, -0.03, 0.49), "pelvis", False)
    bone("shin.L", (hip_x + 0.02, -0.03, 0.49), (hip_x + 0.03, 0.01, 0.07), "thigh.L", True)
    bone("foot.L", (hip_x + 0.03, 0.01, 0.07), (hip_x + 0.04, -0.15, 0.02), "shin.L", True)

    bpy.ops.object.mode_set(mode="OBJECT")
    for pb in arm_obj.pose.bones:
        pb.rotation_mode = "XYZ"
    return arm_obj


def _add_weapon(scene, arm_obj, kind: str, bone_name: str, hand_pos: Vector, mats: dict, scale: float = 1.0, side: float = -1.0):
    if kind == "none":
        return
    s = scale
    rot = Euler((d(54.0), d(side * 16.0), d(-side * 12.0)), "XYZ").to_matrix().to_4x4()
    base = Matrix.Translation(hand_pos) @ rot

    if kind in ("sword", "greatsword", "runeblade", "scimitar", "rapier", "dagger", "hip_dagger"):
        if kind == "greatsword":
            blen, bw = 1.18 * s, 0.085 * s
        elif kind in ("dagger", "hip_dagger"):
            blen, bw = 0.42 * s, 0.044 * s
        elif kind == "rapier":
            blen, bw = 0.96 * s, 0.030 * s
        else:
            blen, bw = 0.86 * s, 0.068 * s

        w_base = base
        if kind == "hip_dagger":
            # Slender downward-pointed side blade matching Lydia/Guiwynn/Kelly legacy sprites
            w_base = Matrix.Translation(hand_pos) @ Euler((d(152.0), d(side * 8.0), 0.0), "XYZ").to_matrix().to_4x4()

        blade_mat = mats["glow"] if kind == "runeblade" else mats["steel"]
        bm_b = bmesh.new()
        bmesh.ops.create_cube(
            bm_b,
            size=1.0,
            matrix=w_base @ Matrix.Translation((0.0, 0.0, 0.12 * s + blen * 0.5)) @ Matrix.Diagonal((bw, 0.018 * s, blen, 1.0)),
        )
        bmesh.ops.create_cone(
            bm_b,
            cap_ends=True,
            segments=4,
            radius1=bw * 0.72,
            radius2=0.002,
            depth=0.18 * s,
            matrix=w_base @ Matrix.Translation((0.0, 0.0, 0.12 * s + blen + 0.08 * s)) @ Matrix.Diagonal((1.0, 0.30, 1.0, 1.0)),
        )
        new_mesh_part(scene, f"Wpn_Blade_{bone_name}", bm_b, blade_mat, bone_name, arm_obj, smooth=False)

        bm_h = bmesh.new()
        gw = (0.30 if kind == "greatsword" else 0.22 if kind not in ("dagger", "hip_dagger") else 0.13) * s
        bmesh.ops.create_cube(
            bm_h,
            size=1.0,
            matrix=w_base @ Matrix.Translation((0.0, 0.0, 0.10 * s)) @ Matrix.Diagonal((gw, 0.034 * s, 0.034 * s, 1.0)),
        )
        bmesh.ops.create_uvsphere(
            bm_h, u_segments=8, v_segments=6, radius=0.034 * s, matrix=w_base @ Matrix.Translation((0.0, 0.0, -0.12 * s))
        )
        new_mesh_part(scene, f"Wpn_Hilt_{bone_name}", bm_h, mats["accent"], bone_name, arm_obj)

        bm_g = bmesh.new()
        bmesh.ops.create_cone(
            bm_g, cap_ends=True, segments=8, radius1=0.020 * s, radius2=0.022 * s, depth=0.20 * s, matrix=w_base
        )
        new_mesh_part(scene, f"Wpn_Grip_{bone_name}", bm_g, mats["leather"], bone_name, arm_obj)

    elif kind in ("staff", "tri_staff", "scepter", "cane"):
        slen = (1.72 if kind in ("staff", "tri_staff") else 1.18 if kind == "cane" else 1.05) * s
        st_rot = Euler((d(14.0 if kind == "cane" else 18.0), d(side * 8.0), 0.0), "XYZ").to_matrix().to_4x4()
        st_base = Matrix.Translation(hand_pos) @ st_rot
        bm_s = bmesh.new()
        z_shift = -slen * 0.22 if kind == "cane" else slen * 0.20
        bmesh.ops.create_cone(
            bm_s,
            cap_ends=True,
            segments=10,
            radius1=0.022 * s,
            radius2=0.028 * s,
            depth=slen,
            matrix=st_base @ Matrix.Translation((0.0, 0.0, z_shift)),
        )
        new_mesh_part(scene, f"Wpn_Staff_{bone_name}", bm_s, mats["wood"], bone_name, arm_obj)

        if kind == "cane":
            # Brass handle knob on top of walking cane
            bm_kn = bmesh.new()
            bmesh.ops.create_uvsphere(
                bm_kn, u_segments=10, v_segments=7, radius=0.042 * s,
                matrix=st_base @ Matrix.Translation((0.0, 0.0, z_shift + slen * 0.5 + 0.02 * s))
            )
            new_mesh_part(scene, f"Wpn_CaneKnob_{bone_name}", bm_kn, mats["accent"], bone_name, arm_obj)
        elif kind == "tri_staff":
            # Iconic Astonia 3 triangular golden-framed wooden mage staff (matches legacy 51 & 77!)
            top = st_base @ Matrix.Translation((0.0, 0.0, z_shift + slen * 0.5))
            bm_tr = bmesh.new()
            p_bot = Vector((0.0, 0.0, 0.0))
            p_l = Vector((-0.14 * s, 0.0, 0.24 * s))
            p_r = Vector((0.14 * s, 0.0, 0.24 * s))
            for a, b in ((p_bot, p_l), (p_bot, p_r), (p_l, p_r)):
                va = top @ a
                vb = top @ b
                add_limb(bm_tr, va, vb, 0.022 * s, 0.022 * s, segs=8)
            new_mesh_part(scene, f"Wpn_TriHead_{bone_name}", bm_tr, mats["accent"], bone_name, arm_obj)
            bm_orb = bmesh.new()
            bmesh.ops.create_uvsphere(
                bm_orb, u_segments=10, v_segments=8, radius=0.058 * s,
                matrix=top @ Matrix.Translation((0.0, 0.0, 0.14 * s))
            )
            new_mesh_part(scene, f"Wpn_TriCore_{bone_name}", bm_orb, mats["glow"], bone_name, arm_obj)
        elif kind in ("staff", "scepter"):
            top = st_base @ Matrix.Translation((0.0, 0.0, z_shift + slen * 0.5 + 0.06 * s))
            bm_cr = bmesh.new()
            bmesh.ops.create_cone(
                bm_cr, cap_ends=True, segments=8, radius1=0.070 * s, radius2=0.042 * s, depth=0.09 * s,
                matrix=top @ Matrix.Translation((0.0, 0.0, -0.05 * s))
            )
            new_mesh_part(scene, f"Wpn_StaffCollar_{bone_name}", bm_cr, mats["accent"], bone_name, arm_obj)
            bm_orb = bmesh.new()
            bmesh.ops.create_uvsphere(
                bm_orb, u_segments=12, v_segments=8, radius=0.080 * s,
                matrix=top @ Matrix.Translation((0.0, 0.0, 0.05 * s))
            )
            new_mesh_part(scene, f"Wpn_Orb_{bone_name}", bm_orb, mats["glow"], bone_name, arm_obj)

    elif kind == "torch":
        # Lit handheld torch (matches legacy 88 Warrior/Seyan w/ torch!)
        t_base = Matrix.Translation(hand_pos) @ Euler((d(22.0), d(side * 10.0), 0.0), "XYZ").to_matrix().to_4x4()
        bm_t = bmesh.new()
        bmesh.ops.create_cone(bm_t, cap_ends=True, segments=8, radius1=0.022 * s, radius2=0.036 * s, depth=0.58 * s, matrix=t_base @ Matrix.Translation((0.0, 0.0, 0.22 * s)))
        new_mesh_part(scene, f"Wpn_TorchHaft_{bone_name}", bm_t, mats["wood"], bone_name, arm_obj)
        bm_fl = bmesh.new()
        bmesh.ops.create_cone(bm_fl, cap_ends=True, segments=10, radius1=0.068 * s, radius2=0.012 * s, depth=0.22 * s, matrix=t_base @ Matrix.Translation((0.0, 0.0, 0.58 * s)))
        new_mesh_part(scene, f"Wpn_TorchFlame_{bone_name}", bm_fl, mats["glow"], bone_name, arm_obj)

    elif kind in ("halberd", "spear"):
        slen = 1.95 * s
        st_rot = Euler((d(14.0), d(side * 8.0), 0.0), "XYZ").to_matrix().to_4x4()
        st_base = Matrix.Translation(hand_pos) @ st_rot
        bm_p = bmesh.new()
        bmesh.ops.create_cone(
            bm_p, cap_ends=True, segments=8, radius1=0.022 * s, radius2=0.024 * s, depth=slen, matrix=st_base @ Matrix.Translation((0.0, 0.0, slen * 0.22))
        )
        new_mesh_part(scene, f"Wpn_Pole_{bone_name}", bm_p, mats["wood"], bone_name, arm_obj)
        bm_hd = bmesh.new()
        tip = st_base @ Matrix.Translation((0.0, 0.0, slen * 0.74))
        bmesh.ops.create_cone(bm_hd, cap_ends=True, segments=4, radius1=0.062 * s, radius2=0.002, depth=0.34 * s, matrix=tip @ Matrix.Diagonal((1.0, 0.35, 1.0, 1.0)))
        if kind == "halberd":
            bmesh.ops.create_cube(bm_hd, size=1.0, matrix=tip @ Matrix.Translation((-0.09 * s, 0.0, -0.08 * s)) @ Matrix.Diagonal((0.18 * s, 0.020 * s, 0.26 * s, 1.0)))
        new_mesh_part(scene, f"Wpn_PoleHead_{bone_name}", bm_hd, mats["steel"], bone_name, arm_obj, smooth=False)

    elif kind in ("axe", "hammer"):
        slen = 0.92 * s
        bm_p = bmesh.new()
        bmesh.ops.create_cone(
            bm_p, cap_ends=True, segments=8, radius1=0.026 * s, radius2=0.030 * s, depth=slen, matrix=base @ Matrix.Translation((0.0, 0.0, slen * 0.42))
        )
        new_mesh_part(scene, f"Wpn_Haft_{bone_name}", bm_p, mats["wood"], bone_name, arm_obj)
        bm_hd = bmesh.new()
        top = base @ Matrix.Translation((0.0, 0.0, slen * 0.82))
        if kind == "axe":
            bmesh.ops.create_cube(bm_hd, size=1.0, matrix=top @ Matrix.Translation((0.0, -0.08 * s, 0.0)) @ Matrix.Diagonal((0.028 * s, 0.24 * s, 0.26 * s, 1.0)))
        else:
            bmesh.ops.create_cube(bm_hd, size=1.0, matrix=top @ Matrix.Diagonal((0.16 * s, 0.26 * s, 0.16 * s, 1.0)))
        new_mesh_part(scene, f"Wpn_Head_{bone_name}", bm_hd, mats["steel"], bone_name, arm_obj, smooth=False)


def _add_shield(scene, arm_obj, kind: str, forearm_pos: Vector, mats: dict, scale: float = 1.0):
    if kind == "none":
        return
    s = scale
    c = forearm_pos + Vector((0.08 * s, -0.02 * s, 0.09 * s))
    rot = Euler((0.0, d(82.0), d(-20.0)), "XYZ").to_matrix().to_4x4()
    m = Matrix.Translation(c) @ rot

    if kind == "orb":
        bm = bmesh.new()
        bmesh.ops.create_uvsphere(bm, u_segments=10, v_segments=8, radius=0.072 * s, matrix=Matrix.Translation(forearm_pos + Vector((0.0, -0.05 * s, 0.02 * s))))
        new_mesh_part(scene, "Offhand_Orb", bm, mats["glow"], "forearm.L", arm_obj)
        return

    if kind == "kite":
        bm_body = bmesh.new()
        bmesh.ops.create_cube(bm_body, size=1.0, matrix=m @ Matrix.Diagonal((0.46 * s, 0.42 * s, 0.036 * s, 1.0)))
        bmesh.ops.create_cone(
            bm_body,
            cap_ends=True,
            segments=4,
            radius1=0.28 * s,
            radius2=0.02 * s,
            depth=0.30 * s,
            matrix=m @ Matrix.Translation((-0.34 * s, 0.0, 0.0)) @ Euler((0.0, d(90.0), 0.0), "XYZ").to_matrix().to_4x4() @ Matrix.Diagonal((0.16, 1.0, 1.0, 1.0)),
        )
        new_mesh_part(scene, "Shield_Body", bm_body, mats["primary"], "forearm.L", arm_obj, smooth=False)
        bm_rim = bmesh.new()
        bmesh.ops.create_uvsphere(bm_rim, u_segments=10, v_segments=8, radius=0.08 * s, matrix=m @ Matrix.Translation((0.02 * s, 0.0, 0.025 * s)) @ Matrix.Diagonal((1.0, 1.0, 0.5, 1.0)))
        new_mesh_part(scene, "Shield_Emblem", bm_rim, mats["accent"], "forearm.L", arm_obj)
    else:
        bm_w = bmesh.new()
        bmesh.ops.create_cone(bm_w, cap_ends=True, segments=16, radius1=0.28 * s, radius2=0.28 * s, depth=0.032 * s, matrix=m)
        new_mesh_part(scene, "Shield_Face", bm_w, mats["wood"], "forearm.L", arm_obj)
        bm_r = bmesh.new()
        bmesh.ops.create_cone(bm_r, cap_ends=True, segments=16, radius1=0.308 * s, radius2=0.308 * s, depth=0.026 * s, matrix=m @ Matrix.Translation((0.0, 0.0, -0.004 * s)))
        bmesh.ops.create_uvsphere(bm_r, u_segments=10, v_segments=8, radius=0.085 * s, matrix=m @ Matrix.Translation((0.0, 0.0, 0.022 * s)) @ Matrix.Diagonal((1.0, 1.0, 0.55, 1.0)))
        new_mesh_part(scene, "Shield_Rim", bm_r, mats["metal"], "forearm.L", arm_obj)


def _add_accessories(scene, arm_obj, accessories, hc: Vector, h_fwd: float, slim: float, s: float, mats: dict):
    """Add bespoke Astonia NPC storytelling props (quill behind left ear, coin pouch, potion, etc.)."""
    for acc in accessories:
        if acc == "quill_left_ear":
            # Iconic Astonia elderly clerk/merchant white feather quill tucked behind the LEFT ear (+X)!
            q_base = hc + Vector((0.118 * s, -0.005 * s, 0.035 * s))
            q_rot = Euler((d(-38.0), d(22.0), d(10.0)), "XYZ")
            bm_q = bmesh.new()
            add_cone(bm_q, q_base + Vector((0.015 * s, 0.045 * s, 0.085 * s)), 0.010 * s, 0.026 * s, 0.16 * s, segs=6, rot_euler=(q_rot.x, q_rot.y, q_rot.z))
            add_cone(bm_q, q_base + Vector((0.028 * s, 0.088 * s, 0.165 * s)), 0.024 * s, 0.003 * s, 0.08 * s, segs=6, rot_euler=(q_rot.x, q_rot.y, q_rot.z))
            new_mesh_part(scene, "Acc_QuillFeather", bm_q, mats["white"], "head", arm_obj)
            bm_nib = bmesh.new()
            add_cone(bm_nib, q_base + Vector((0.002 * s, -0.012 * s, -0.005 * s)), 0.007 * s, 0.003 * s, 0.055 * s, segs=6, rot_euler=(q_rot.x, q_rot.y, q_rot.z))
            new_mesh_part(scene, "Acc_QuillShaft", bm_nib, mats["eye_dark"], "head", arm_obj)

        elif acc == "coin_pouch":
            # Plump leather coin purse at right hip
            bm_p = bmesh.new()
            add_ellipsoid(bm_p, Vector((-0.185 * slim * s, -0.04 * s, 0.91 * s)), (0.062 * s, 0.054 * s, 0.072 * s), segs=10, rings=7)
            new_mesh_part(scene, "Acc_CoinPouch", bm_p, mats["leather"], "pelvis", arm_obj)
            bm_cl = bmesh.new()
            add_cone(bm_cl, Vector((-0.185 * slim * s, -0.04 * s, 0.975 * s)), 0.036 * s, 0.026 * s, 0.03 * s, segs=8)
            new_mesh_part(scene, "Acc_CoinTie", bm_cl, mats["accent"], "pelvis", arm_obj)

        elif acc == "smith_hammer_belt":
            # Forging hammer tucked into blacksmith/armorer Egbert's belt
            bm_h = bmesh.new()
            add_cone(bm_h, Vector((0.185 * slim * s, -0.05 * s, 0.87 * s)), 0.015 * s, 0.017 * s, 0.30 * s, segs=8, rot_euler=(d(10.0), d(-14.0), 0.0))
            new_mesh_part(scene, "Acc_BeltHammerHaft", bm_h, mats["wood"], "pelvis", arm_obj)
            bm_hd = bmesh.new()
            add_box(bm_hd, Vector((0.195 * slim * s, -0.05 * s, 1.00 * s)), (0.065 * s, 0.13 * s, 0.065 * s), (d(10.0), d(-14.0), 0.0))
            new_mesh_part(scene, "Acc_BeltHammerHead", bm_hd, mats["steel"], "pelvis", arm_obj, smooth=False)

        elif acc == "potion_belt":
            # Glowing emerald alchemy vial at alchemist/barkeep Fred's belt
            bm_v = bmesh.new()
            add_ellipsoid(bm_v, Vector((0.18 * slim * s, -0.06 * s, 0.92 * s)), (0.042 * s, 0.042 * s, 0.055 * s), segs=10, rings=7)
            new_mesh_part(scene, "Acc_PotionVial", bm_v, mats["glow"], "pelvis", arm_obj)
            bm_c = bmesh.new()
            add_cone(bm_c, Vector((0.18 * slim * s, -0.06 * s, 0.985 * s)), 0.018 * s, 0.022 * s, 0.035 * s, segs=8)
            new_mesh_part(scene, "Acc_PotionCork", bm_c, mats["wood"], "pelvis", arm_obj)

        elif acc == "ledger_book":
            # Leather-bound ledger / scroll case slung at hip (James, Talaman, Clerks)
            bm_bk = bmesh.new()
            add_box(bm_bk, Vector((0.195 * slim * s, -0.03 * s, 0.90 * s)), (0.045 * s, 0.14 * s, 0.18 * s), (d(6.0), d(-12.0), 0.0))
            new_mesh_part(scene, "Acc_LedgerCover", bm_bk, mats["leather"], "pelvis", arm_obj, smooth=False)
            bm_pg = bmesh.new()
            add_box(bm_pg, Vector((0.195 * slim * s, -0.03 * s, 0.90 * s)), (0.034 * s, 0.148 * s, 0.166 * s), (d(6.0), d(-12.0), 0.0))
            new_mesh_part(scene, "Acc_LedgerPages", bm_pg, mats["white"], "pelvis", arm_obj, smooth=False)

        elif acc == "shoulder_sash":
            # Gold-trimmed sash across chest (Seyan'Du, Governor, Officials)
            bm_sa = bmesh.new()
            add_box(bm_sa, Vector((0.0, h_fwd - 0.125 * s, 1.24 * s)), (0.075 * s, 0.024 * s, 0.44 * s), (0.0, d(36.0), 0.0))
            new_mesh_part(scene, "Acc_Sash", bm_sa, mats["accent"], "spine", arm_obj)


def _pose_grounded_idle(bones, t: float, style: str = "martial"):
    w = math.sin(t * math.tau)
    w2 = math.cos(t * math.tau)
    bones["pelvis"].location = (0.0, 0.0, 0.0)
    bones["pelvis"].rotation_euler = (d(1.5), 0.0, d(-6.0 if style != "civilian" else 0.0))
    bones["spine"].rotation_euler = (d(4.0 + 2.8 * w), d(1.2 * w2), d((6.0 if style != "civilian" else 0.0) + 2.0 * w2))
    bones["head"].rotation_euler = (d(-2.5 - 1.8 * w), d(-0.8 * w2), d(2.0 + 7.5 * w2))

    if style == "civilian":
        bones["upper_arm.R"].rotation_euler = (d(4.0 + 2.0 * w), d(8.0), d(-4.0))
        bones["forearm.R"].rotation_euler = (d(-14.0 - 2.0 * w), 0.0, 0.0)
        bones["upper_arm.L"].rotation_euler = (d(4.0 - 2.0 * w), d(-8.0), d(4.0))
        bones["forearm.L"].rotation_euler = (d(-14.0 + 2.0 * w), 0.0, 0.0)
    elif style == "caster":
        bones["upper_arm.R"].rotation_euler = (d(-14.0 + 2.5 * w), d(10.0), d(-6.0))
        bones["forearm.R"].rotation_euler = (d(-26.0 - 3.0 * w), d(-5.0), 0.0)
        bones["upper_arm.L"].rotation_euler = (d(-16.0 - 3.0 * w), d(-10.0), d(6.0))
        bones["forearm.L"].rotation_euler = (d(-32.0 + 4.0 * w), d(6.0), 0.0)
    elif style == "zombie":
        bones["spine"].rotation_euler = (d(18.0 + 4.0 * w), d(5.0 * w2), d(6.0 * w))
        bones["head"].rotation_euler = (d(-8.0), d(14.0), d(10.0 * w2))
        bones["upper_arm.R"].rotation_euler = (d(-58.0 + 7.0 * w), d(6.0), d(-4.0))
        bones["forearm.R"].rotation_euler = (d(-22.0 + 6.0 * w2), 0.0, 0.0)
        bones["upper_arm.L"].rotation_euler = (d(-52.0 - 7.0 * w), d(-6.0), d(4.0))
        bones["forearm.L"].rotation_euler = (d(-26.0 - 6.0 * w2), 0.0, 0.0)
    else:
        bones["upper_arm.R"].rotation_euler = (d(-14.0 + 3.2 * w), d(14.0 + 1.2 * w2), d(-12.0))
        bones["forearm.R"].rotation_euler = (d(-26.0 - 3.5 * w), d(-8.0), 0.0)
        bones["weapon.R"].rotation_euler = (d(-14.0 + 2.5 * w2), d(-6.0), 0.0)
        bones["upper_arm.L"].rotation_euler = (d(-20.0 - 2.5 * w), d(-10.0), d(10.0))
        bones["forearm.L"].rotation_euler = (d(-30.0 + 3.0 * w), d(10.0), d(10.0))

    bones["thigh.R"].rotation_euler = (d(-6.0), d(-4.0), 0.0)
    bones["shin.R"].rotation_euler = (d(10.0), 0.0, 0.0)
    bones["foot.R"].rotation_euler = (d(-4.0), 0.0, 0.0)
    bones["thigh.L"].rotation_euler = (d(5.0), d(4.0), 0.0)
    bones["shin.L"].rotation_euler = (d(7.0), 0.0, 0.0)
    bones["foot.L"].rotation_euler = (d(-12.0), 0.0, 0.0)


def _pose_grounded_walk(bones, t: float, style: str = "martial"):
    ph = t * math.tau
    s = math.sin(ph)
    c = math.cos(ph)
    bob = -0.040 * abs(s)

    bones["pelvis"].location = (0.0, 0.0, bob)
    bones["pelvis"].rotation_euler = (d(4.0), d(2.5 * s), d(9.0 * s))
    bones["spine"].rotation_euler = (d((16.0 if style == "zombie" else 8.0) + 2.0 * abs(c)), d(-2.5 * s), d(-12.0 * s))
    bones["head"].rotation_euler = (d(-6.0), 0.0, d(5.0 * s))

    stride = 26.0 if style == "zombie" else 32.0
    r_hip = -stride * s
    r_knee = max(0.0, 48.0 * math.sin(ph - 0.65)) + 6.0
    bones["thigh.R"].rotation_euler = (d(r_hip), 0.0, 0.0)
    bones["shin.R"].rotation_euler = (d(r_knee), 0.0, 0.0)
    bones["foot.R"].rotation_euler = (d(-0.35 * r_hip - 0.25 * r_knee), 0.0, 0.0)

    l_hip = stride * s
    l_knee = max(0.0, 48.0 * math.sin(ph + math.pi - 0.65)) + 6.0
    bones["thigh.L"].rotation_euler = (d(l_hip), 0.0, 0.0)
    bones["shin.L"].rotation_euler = (d(l_knee), 0.0, 0.0)
    bones["foot.L"].rotation_euler = (d(-0.35 * l_hip - 0.25 * l_knee), 0.0, 0.0)

    if style == "zombie":
        bones["upper_arm.R"].rotation_euler = (d(-62.0 + 12.0 * s), d(8.0), 0.0)
        bones["forearm.R"].rotation_euler = (d(-18.0), 0.0, 0.0)
        bones["upper_arm.L"].rotation_euler = (d(-58.0 - 12.0 * s), d(-8.0), 0.0)
        bones["forearm.L"].rotation_euler = (d(-22.0), 0.0, 0.0)
    else:
        bones["upper_arm.R"].rotation_euler = (d(-8.0 + 22.0 * s), d(12.0), d(-8.0))
        bones["forearm.R"].rotation_euler = (d(-24.0 + 9.0 * c), d(-5.0), 0.0)
        bones["weapon.R"].rotation_euler = (d(-10.0 + 5.0 * s), 0.0, 0.0)
        bones["upper_arm.L"].rotation_euler = (d(-16.0 - 20.0 * s), d(-8.0), d(8.0))
        bones["forearm.L"].rotation_euler = (d(-28.0 - 8.0 * c), d(8.0), d(8.0))


def _pose_attack(bones, t: float):
    if t < 0.34:
        u = t / 0.34
        e = u * u * (3.0 - 2.0 * u)
        twist, lean, arm_x, arm_y, fore_x, wpn_x, sh_x, step_l = (
            -44.0 * e, -10.0 * e, -18.0 - 115.0 * e, 12.0 - 28.0 * e, -30.0 - 22.0 * e, -10.0 - 24.0 * e, -22.0 + 16.0 * e, -12.0 * e
        )
    elif t < 0.62:
        u = (t - 0.34) / 0.28
        e = 1.0 - (1.0 - u) ** 3
        twist, lean, arm_x, arm_y, fore_x, wpn_x, sh_x, step_l = (
            -44.0 + 92.0 * e, -10.0 + 30.0 * e, -133.0 + 142.0 * e, -16.0 + 50.0 * e, -52.0 + 40.0 * e, -34.0 + 70.0 * e, -6.0 - 38.0 * e, -12.0 + 32.0 * e
        )
    else:
        u = (t - 0.62) / 0.38
        e = u * u * (3.0 - 2.0 * u)
        twist = 48.0 * (1.0 - e)
        lean = 20.0 * (1.0 - e) + 4.0 * e
        arm_x = 9.0 * (1.0 - e) - 14.0 * e
        arm_y = 34.0 * (1.0 - e) + 14.0 * e
        fore_x = -12.0 * (1.0 - e) - 26.0 * e
        wpn_x = 36.0 * (1.0 - e) - 14.0 * e
        sh_x = -44.0 * (1.0 - e) - 20.0 * e
        step_l = 20.0 * (1.0 - e)

    bones["pelvis"].location = (0.0, -0.04 * math.sin(t * math.pi), -0.04 * math.sin(t * math.pi))
    bones["pelvis"].rotation_euler = (d(3.0 + lean * 0.2), 0.0, d(twist * 0.35))
    bones["spine"].rotation_euler = (d(lean), 0.0, d(twist * 0.65))
    bones["head"].rotation_euler = (d(-lean * 0.4), 0.0, d(-twist * 0.45))

    bones["upper_arm.R"].rotation_euler = (d(arm_x), d(arm_y), d(-10.0))
    bones["forearm.R"].rotation_euler = (d(fore_x), 0.0, 0.0)
    bones["weapon.R"].rotation_euler = (d(wpn_x), 0.0, 0.0)
    bones["upper_arm.L"].rotation_euler = (d(sh_x), d(-12.0), d(12.0))
    bones["forearm.L"].rotation_euler = (d(-38.0), d(12.0), d(14.0))

    bones["thigh.L"].rotation_euler = (d(-step_l), d(4.0), 0.0)
    bones["shin.L"].rotation_euler = (d(max(6.0, step_l * 1.4)), 0.0, 0.0)
    bones["thigh.R"].rotation_euler = (d(step_l * 0.6), d(-4.0), 0.0)
    bones["shin.R"].rotation_euler = (d(12.0), 0.0, 0.0)


def _pose_cast(bones, t: float):
    if t < 0.50:
        u = t / 0.50
        e = u * u * (3.0 - 2.0 * u)
        lean, arm_x, sh_x, spread = -14.0 * e, -20.0 - 94.0 * e, -24.0 - 82.0 * e, 24.0 * e
    elif t < 0.75:
        u = (t - 0.50) / 0.25
        e = 1.0 - (1.0 - u) ** 3
        lean, arm_x, sh_x, spread = -14.0 + 32.0 * e, -114.0 + 48.0 * e, -106.0 + 38.0 * e, 24.0 * (1.0 - e)
    else:
        u = (t - 0.75) / 0.25
        e = u * u * (3.0 - 2.0 * u)
        lean, arm_x, sh_x, spread = 18.0 * (1.0 - e) + 4.0 * e, -66.0 * (1.0 - e) - 16.0 * e, -68.0 * (1.0 - e) - 20.0 * e, 0.0

    bones["pelvis"].location = (0.0, 0.0, -0.015 * math.sin(t * math.pi))
    bones["spine"].rotation_euler = (d(lean), 0.0, 0.0)
    bones["head"].rotation_euler = (d(lean * 0.5), 0.0, 0.0)
    bones["upper_arm.R"].rotation_euler = (d(arm_x), d(12.0 + spread), d(-10.0))
    bones["forearm.R"].rotation_euler = (d(-22.0), 0.0, 0.0)
    bones["upper_arm.L"].rotation_euler = (d(sh_x), d(-12.0 - spread), d(10.0))
    bones["forearm.L"].rotation_euler = (d(-24.0), d(8.0), d(8.0))
    bones["thigh.R"].rotation_euler = (d(-8.0), d(-4.0), 0.0)
    bones["shin.R"].rotation_euler = (d(12.0), 0.0, 0.0)
    bones["thigh.L"].rotation_euler = (d(6.0), d(4.0), 0.0)
    bones["shin.L"].rotation_euler = (d(8.0), 0.0, 0.0)


def _pose_death(bones, t: float):
    if t < 0.35:
        u = t / 0.35
        e = u * u * (3.0 - 2.0 * u)
        drop_z, pelvis_x, spine_x, knee = -0.22 * e, -22.0 * e, -18.0 * e, 10.0 + 55.0 * e
        arm_r, arm_l = -18.0 - 45.0 * e, -22.0 - 40.0 * e
    else:
        u = min(1.0, (t - 0.35) / 0.55)
        e = 1.0 - (1.0 - u) ** 2
        drop_z, pelvis_x, spine_x, knee = -0.22 - 0.62 * e, -22.0 - 66.0 * e, -18.0 + 14.0 * e, 65.0 * (1.0 - 0.72 * e)
        arm_r, arm_l = -63.0 + 45.0 * e, -62.0 + 50.0 * e

    bones["pelvis"].location = (0.0, 0.36 * t, drop_z)
    bones["pelvis"].rotation_euler = (d(pelvis_x), d(12.0 * t), d(18.0 * t))
    bones["spine"].rotation_euler = (d(spine_x), d(-8.0 * t), 0.0)
    bones["head"].rotation_euler = (d(-18.0 * t), d(20.0 * t), d(-14.0 * t))
    bones["upper_arm.R"].rotation_euler = (d(arm_r), d(32.0 * t), d(-20.0 * t))
    bones["forearm.R"].rotation_euler = (d(-18.0), 0.0, 0.0)
    bones["upper_arm.L"].rotation_euler = (d(arm_l), d(-36.0 * t), d(20.0 * t))
    bones["forearm.L"].rotation_euler = (d(-20.0), d(10.0), d(12.0))
    bones["thigh.R"].rotation_euler = (d(-16.0 * t), d(-8.0 * t), 0.0)
    bones["shin.R"].rotation_euler = (d(knee), 0.0, 0.0)
    bones["thigh.L"].rotation_euler = (d(-8.0 * t), d(12.0 * t), 0.0)
    bones["shin.L"].rotation_euler = (d(knee * 0.85), 0.0, 0.0)


def build_humanoid(scene, spec: dict):
    """
    Build a complete rigged dark-fantasy medieval RPG humanoid from a declarative `spec` dict.

    Supports bespoke Astonia 3 outfits:
      - `warrior_armor`: Silver breastplate + pauldrons over `_dye1` tunic, `_dye2` trousers, `_dye3` hair
      - `mage_robe`: Flowing `_dye2` wizard robe & wide sleeves, `_dye1` V-neck chest vest, `_dye3` hair
      - `open_elder_robe`: Open-front flowing wizard robe (`_dye3`, crimson default) over white inner robe & white beard
      - `yoakin_bulky`: Huge broad-shouldered white bulky chest armor over leather kilt & dark trousers
      - `seymour_tunic`: Crisp white short-sleeve tunic + tan waist wrap/apron + brown trousers
      - `merchant_vest`: Stout barrel-chested open vest (`_dye1`) over shirt (`_dye2`), white sleeves, breeches, `_dye1` cuffs
      - `apron_keeper`: Full-length shopkeeper apron (`_dye2`) over long-sleeve shirt (`_dye1`)
      - `clerk_waistcoat`: Lean tailored waistcoat (`_dye1`), fitted sleeves (`_dye3`), knee breeches (`_dye2`), white stockings
      - `statesman_doublet`: Formal buttoned doublet (`_dye1`), puffed sleeves (`_dye2`), grey trousers
      - `guild_surcoat`: Fitted shoulder jacket (`_dye1`), belted knee surcoat (`_dye2`), grey tights
      - `townsman_tunic`: Long belted medieval tunic (`_dye1`), trousers (`_dye3`), walking cane
      - `fitted_lady`: Slender fitted high-collared bodice (`_dye1`), trousers (`_dye3`), flowing hair (`_dye2`)
      - `ballgown`: Wide bell-shaped Renaissance ballgown with lace hem
      - `archmage_staff`: Sweeping `_dye1` mage robe, `_dye2` vest, `_dye3` headband, triangular staff
      - `plate`, `brigandine`, `robe`, `gown`, `leather`, `tunic`, `ghost`: Classic modular kits

    Supports bespoke headgear:
      - `hair`, `long_hair`, `bald_fringe`, `bald_lean`, `white_cap`, `bob_hair`, `maid_cap`,
        `knight_helm`, `open_helm`, `kettle_helm`, `horned_helm`, `winged_helm`, `hood`, `hat`, `crown`, `turban`
    """
    s = spec.get("scale", 1.0)
    female = spec.get("female", False)
    body_build = spec.get("build", "normal")  # normal | stout | huge | lean | feminine
    if female and body_build == "normal":
        body_build = "feminine"
    slim = spec.get("slim", {
        "feminine": 0.86,
        "lean": 0.90,
        "normal": 1.0,
        "stout": 1.15,
        "huge": 1.28,
    }.get(body_build, 1.0))
    belly = 1.24 if body_build == "stout" else (1.16 if body_build == "huge" else 1.0)

    hunched = spec.get("hunched", 0.0)
    outfit = spec.get("outfit", "tunic")
    headgear = spec.get("headgear", "hair")
    cape = spec.get("cape", False)
    weapon_r = spec.get("weapon_r", "none")
    weapon_l = spec.get("weapon_l", "none")
    shield = spec.get("shield", "none")
    style = spec.get("style", "martial")
    glow_eyes = spec.get("glow_eyes", False)
    beard = spec.get("beard", False)  # False | True | "long_white" | "trimmed_white"
    high_collar = spec.get("high_collar", False)
    accessories = spec.get("accessories", ())
    dye_map = spec.get("dye_map", {})

    c_skin = spec.get("skin", (0.76, 0.58, 0.46))
    c_pri = spec.get("primary", (0.28, 0.34, 0.44))
    c_sec = spec.get("secondary", (0.18, 0.14, 0.12))
    c_ter = spec.get("tertiary", (0.34, 0.34, 0.38))
    c_metal = spec.get("metal", (0.58, 0.62, 0.68))
    c_accent = spec.get("accent", (0.76, 0.58, 0.22))
    c_hair = spec.get("hair", (0.22, 0.14, 0.09))
    c_cloak = spec.get("cloak", (0.38, 0.10, 0.10))
    c_glow = spec.get("glow", (0.25, 0.72, 1.0))

    is_ghost = outfit == "ghost"
    alpha = 0.72 if is_ghost else 1.0
    is_plate_pri = outfit in ("plate",)

    mats = {
        "skin": make_mat("Mat_Skin", c_skin, metallic=0.0, roughness=0.68, alpha=alpha),
        "primary": make_mat(
            "Mat_Primary", c_pri,
            metallic=0.72 if is_plate_pri else 0.0,
            roughness=0.36 if is_plate_pri else 0.80,
            alpha=alpha,
            dye_channel=dye_map.get("primary", 0),
            tex_name="steel_light.png" if is_plate_pri else "cloth_weave_light.png",
        ),
        "secondary": make_mat(
            "Mat_Secondary", c_sec,
            metallic=0.0, roughness=0.82, alpha=alpha,
            dye_channel=dye_map.get("secondary", 0),
            tex_name="cloth_weave_light.png",
        ),
        "tertiary": make_mat(
            "Mat_Tertiary", c_ter,
            metallic=0.0, roughness=0.80, alpha=alpha,
            dye_channel=dye_map.get("tertiary", 0),
            tex_name="cloth_weave_light.png",
        ),
        "metal": make_mat(
            "Mat_Metal", c_metal, metallic=0.88, roughness=0.32, alpha=alpha,
            tex_name="steel_light.png",
        ),
        "steel": make_mat(
            "Mat_Steel", (0.72, 0.76, 0.82), (0.28, 0.30, 0.35), metallic=0.92, roughness=0.24,
            tex_name="steel_light.png",
        ),
        "accent": make_mat("Mat_Accent", c_accent, metallic=0.80, roughness=0.34, alpha=alpha),
        "hair": make_mat(
            "Mat_Hair", c_hair,
            metallic=0.0, roughness=0.74,
            dye_channel=dye_map.get("hair", 0),
        ),
        "cloak": make_mat(
            "Mat_Cloak", c_cloak,
            metallic=0.0, roughness=0.84, alpha=alpha,
            dye_channel=dye_map.get("cloak", 0),
            tex_name="cloth_weave_light.png",
        ),
        "white": make_mat(
            "Mat_WhiteCloth", (0.86, 0.85, 0.82), (0.44, 0.44, 0.42), metallic=0.0, roughness=0.80,
            tex_name="cloth_weave_light.png",
        ),
        "stocking": make_mat("Mat_Stocking", (0.64, 0.64, 0.68), (0.30, 0.30, 0.34), metallic=0.0, roughness=0.80),
        "leather": make_mat(
            "Mat_Leather", (0.88, 0.82, 0.76), (0.50, 0.44, 0.38), metallic=0.0, roughness=0.72,
            tex_name="saddle_leather.png",
        ),
        "wood": make_mat(
            "Mat_Wood", (0.88, 0.84, 0.78), (0.50, 0.46, 0.42), metallic=0.0, roughness=0.78,
            tex_name="aged_oak.png",
        ),
        "glow": make_mat("Mat_Glow", c_glow, c_glow, emission_color=c_glow, emission_strength=4.8),
        "eye_dark": make_mat("Mat_EyeDark", (0.04, 0.03, 0.03), (0.01, 0.01, 0.01), roughness=0.9),
    }

    arm_obj = _build_humanoid_rig(scene, scale=s, slim=slim, hunched=hunched)
    h_fwd = -0.10 * hunched * s

    # =========================================================================
    # 1. Pelvis / Lower Garment / Skirt / Apron / Kilt / Belt
    # =========================================================================
    bm_pel = bmesh.new()
    add_ellipsoid(bm_pel, Vector((0.0, 0.0, 0.96 * s)), (0.175 * slim * s, 0.13 * belly * s, 0.115 * s))

    if outfit == "ballgown":
        # Wide Renaissance bell-shaped ballgown skirt + white lace hem
        add_cone(bm_pel, Vector((0.0, 0.0, 0.48 * s)), 0.44 * s, 0.16 * slim * s, 0.88 * s, segs=18)
        new_mesh_part(scene, "Body_Ballgown", bm_pel, mats["primary"], "pelvis", arm_obj)
        bm_lace = bmesh.new()
        add_cone(bm_lace, Vector((0.0, 0.0, 0.08 * s)), 0.455 * s, 0.43 * s, 0.10 * s, segs=18)
        new_mesh_part(scene, "Body_GownHem", bm_lace, mats["white"], "pelvis", arm_obj)
    elif outfit == "open_elder_robe":
        # White flowing inner robe visible down the front + grand colored open outer wizard robe!
        bm_in = bmesh.new()
        add_cone(bm_in, Vector((0.0, -0.015 * s, 0.49 * s)), 0.23 * s, 0.145 * slim * s, 0.88 * s, segs=14)
        new_mesh_part(scene, "Body_InnerWhiteRobe", bm_in, mats["white"], "pelvis", arm_obj)
        # Outer open-front crimson/_dye3 robe sweeping around sides & back
        add_cone(bm_pel, Vector((0.0, 0.025 * s, 0.49 * s)), 0.29 * s, 0.175 * slim * s, 0.87 * s, segs=16)
        for sx in (-1.0, 1.0):
            add_box(bm_pel, Vector((sx * 0.135 * s, -0.135 * s, 0.50 * s)), (0.125 * s, 0.045 * s, 0.84 * s), (0.04, 0.0, sx * -0.22))
        new_mesh_part(scene, "Body_OuterRobeSkirt", bm_pel, mats["primary"], "pelvis", arm_obj)
    elif outfit == "mage_robe":
        # Classic Astonia player mage: flowing `_dye2` (secondary) outer robe
        add_cone(bm_pel, Vector((0.0, 0.0, 0.49 * s)), 0.29 * s, 0.168 * slim * s, 0.88 * s, segs=16)
        new_mesh_part(scene, "Body_MageSkirt", bm_pel, mats["secondary"], "pelvis", arm_obj)
    elif outfit in ("robe", "gown", "ghost", "archmage_staff"):
        add_cone(bm_pel, Vector((0.0, 0.0, 0.50 * s)), 0.28 * s, 0.165 * slim * s, 0.86 * s, segs=14)
        new_mesh_part(scene, "Body_RobeSkirt", bm_pel, mats["primary"], "pelvis", arm_obj)
    elif outfit == "apron_keeper":
        # Pelvis trousers + unmistakable full-length shopkeeper apron (`secondary` / `_dye2`) down to shins!
        new_mesh_part(scene, "Body_Pelvis", bm_pel, mats["leather"], "pelvis", arm_obj)
        bm_ap = bmesh.new()
        add_box(bm_ap, Vector((0.0, -0.155 * belly * s, 0.62 * s)), (0.29 * slim * s, 0.036 * s, 0.72 * s), (0.05, 0.0, 0.0))
        add_cone(bm_ap, Vector((0.0, -0.02 * s, 0.62 * s)), 0.21 * slim * s, 0.185 * slim * s, 0.66 * s, segs=12)
        new_mesh_part(scene, "Body_ApronSkirt", bm_ap, mats["secondary"], "pelvis", arm_obj)
    elif outfit == "guild_surcoat":
        # Belted knee-length surcoat (`secondary` / `_dye2`) matching Asturin & Reskin
        add_cone(bm_pel, Vector((0.0, 0.0, 0.74 * s)), 0.22 * slim * s, 0.165 * slim * s, 0.44 * s, segs=14)
        new_mesh_part(scene, "Body_SurcoatSkirt", bm_pel, mats["secondary"], "pelvis", arm_obj)
    elif outfit == "townsman_tunic":
        # Long belted medieval tunic skirt (`primary` / `_dye1`) with white/silver hem trim
        add_cone(bm_pel, Vector((0.0, 0.0, 0.75 * s)), 0.225 * slim * s, 0.17 * slim * s, 0.44 * s, segs=14)
        new_mesh_part(scene, "Body_TunicSkirt", bm_pel, mats["primary"], "pelvis", arm_obj)
        bm_hm = bmesh.new()
        add_cone(bm_hm, Vector((0.0, 0.0, 0.54 * s)), 0.232 * slim * s, 0.226 * slim * s, 0.045 * s, segs=14)
        new_mesh_part(scene, "Body_TunicTrim", bm_hm, mats["white"], "pelvis", arm_obj)
    elif outfit in ("yoakin_bulky", "seymour_tunic"):
        # Leather waist wrap / kilt over dark trousers
        new_mesh_part(scene, "Body_Pelvis", bm_pel, mats["secondary"], "pelvis", arm_obj)
        bm_kl = bmesh.new()
        add_cone(bm_kl, Vector((0.0, 0.0, 0.81 * s)), 0.205 * slim * s, 0.18 * slim * s, 0.30 * s, segs=14)
        new_mesh_part(scene, "Body_WaistKilt", bm_kl, mats["leather"] if outfit == "yoakin_bulky" else mats["tertiary"], "pelvis", arm_obj)
    elif outfit == "warrior_armor":
        # Trousers pelvis + armored tassets
        new_mesh_part(scene, "Body_Pelvis", bm_pel, mats["secondary"], "pelvis", arm_obj)
        bm_ts = bmesh.new()
        for sx in (-1.0, 1.0):
            add_box(bm_ts, Vector((sx * 0.15 * slim * s, -0.06 * s, 0.80 * s)), (0.11 * s, 0.15 * s, 0.26 * s), (0.04, sx * 0.16, 0.0))
        new_mesh_part(scene, "Body_Tassets", bm_ts, mats["metal"], "pelvis", arm_obj)
    else:
        pel_mat = mats["tertiary"] if outfit == "fitted_lady" else mats["secondary"]
        new_mesh_part(scene, "Body_Pelvis", bm_pel, pel_mat, "pelvis", arm_obj)
        if outfit in ("plate", "brigandine", "tunic"):
            bm_tab = bmesh.new()
            add_box(bm_tab, Vector((0.0, -0.145 * s, 0.72 * s)), (0.17 * slim * s, 0.025 * s, 0.40 * s), (0.12, 0.0, 0.0))
            add_box(bm_tab, Vector((0.0, 0.140 * s, 0.74 * s)), (0.19 * slim * s, 0.025 * s, 0.36 * s), (-0.12, 0.0, 0.0))
            new_mesh_part(scene, "Body_Tabard", bm_tab, mats["cloak"] if outfit == "plate" else mats["primary"], "pelvis", arm_obj)

    # Belt & Buckle
    bm_belt = bmesh.new()
    add_cone(bm_belt, Vector((0.0, 0.0, 1.00 * s)), 0.18 * slim * s, 0.165 * slim * s, 0.072 * s, segs=14)
    belt_mat = mats["white"] if outfit == "townsman_tunic" else (mats["stocking"] if outfit == "open_elder_robe" else mats["leather"])
    new_mesh_part(scene, "Body_Belt", bm_belt, belt_mat, "pelvis", arm_obj)
    bm_bck = bmesh.new()
    add_box(bm_bck, Vector((0.0, -0.172 * belly * s, 1.00 * s)), (0.075 * s, 0.03 * s, 0.070 * s))
    new_mesh_part(scene, "Body_Buckle", bm_bck, mats["accent"], "pelvis", arm_obj, smooth=False)

    # =========================================================================
    # 2. Torso / Cuirass / Vest / Apron Bib / Robe Chest / Pauldrons / Cape
    # =========================================================================
    chest_w = (0.172 if female else 0.215) * slim * s
    bm_tor = bmesh.new()

    if outfit == "warrior_armor":
        # Inner `_dye1` tunic torso + polished silver breastplate & heavy layered pauldrons!
        add_cone(bm_tor, Vector((0.0, h_fwd * 0.5, 1.26 * s)), 0.155 * slim * s, chest_w * 0.96, 0.44 * s, segs=14)
        new_mesh_part(scene, "Body_InnerTunic", bm_tor, mats["primary"], "spine", arm_obj)

        bm_cu = bmesh.new()
        add_cone(bm_cu, Vector((0.0, h_fwd * 0.5 - 0.008 * s, 1.29 * s)), 0.162 * slim * s, chest_w * 1.04, 0.36 * s, segs=14)
        add_ellipsoid(bm_cu, Vector((0.0, h_fwd - 0.015 * s, 1.40 * s)), (chest_w * 1.05, 0.148 * s, 0.115 * s))
        sh_x = 0.23 * slim * s
        for sx in (-1.0, 1.0):
            add_ellipsoid(bm_cu, Vector((sx * sh_x, h_fwd, 1.46 * s)), (0.12 * s, 0.13 * s, 0.095 * s), rot_euler=(0.0, sx * 0.28, 0.0))
            add_ellipsoid(bm_cu, Vector((sx * (sh_x + 0.03 * s), h_fwd, 1.38 * s)), (0.098 * s, 0.108 * s, 0.058 * s), rot_euler=(0.0, sx * 0.42, 0.0))
        new_mesh_part(scene, "Body_Breastplate", bm_cu, mats["metal"], "spine", arm_obj)

    elif outfit == "mage_robe":
        # Outer `_dye2` robe shoulders/back + distinct `_dye1` V-neck inner chest vest
        add_cone(bm_tor, Vector((0.0, h_fwd * 0.5, 1.27 * s)), 0.16 * slim * s, chest_w, 0.44 * s, segs=14)
        add_ellipsoid(bm_tor, Vector((0.0, h_fwd - 0.01 * s, 1.41 * s)), (chest_w * 1.04, 0.14 * s, 0.115 * s))
        new_mesh_part(scene, "Body_MageRobeTorso", bm_tor, mats["secondary"], "spine", arm_obj)

        bm_v = bmesh.new()
        add_box(bm_v, Vector((0.0, h_fwd - 0.125 * s, 1.27 * s)), (0.16 * slim * s, 0.045 * s, 0.38 * s), (0.06, 0.0, 0.0))
        add_cone(bm_v, Vector((0.0, h_fwd - 0.02 * s, 1.47 * s)), 0.20 * slim * s, 0.125 * s, 0.095 * s, segs=14)
        new_mesh_part(scene, "Body_MageVest", bm_v, mats["primary"], "spine", arm_obj)

    elif outfit == "open_elder_robe":
        # White undershirt torso + wide crimson (`_dye3`) open-front robe lapels & draped shoulders
        add_cone(bm_tor, Vector((0.0, h_fwd * 0.5, 1.27 * s)), 0.152 * slim * s, chest_w * 0.94, 0.44 * s, segs=14)
        new_mesh_part(scene, "Body_WhiteUnderChest", bm_tor, mats["white"], "spine", arm_obj)

        bm_rb = bmesh.new()
        add_cone(bm_rb, Vector((0.0, h_fwd * 0.5 + 0.022 * s, 1.28 * s)), 0.168 * slim * s, chest_w * 1.06, 0.44 * s, segs=14)
        for sx in (-1.0, 1.0):
            add_box(bm_rb, Vector((sx * 0.118 * slim * s, h_fwd - 0.112 * s, 1.28 * s)), (0.095 * s, 0.055 * s, 0.42 * s), (0.04, 0.0, sx * -0.18))
            add_ellipsoid(bm_rb, Vector((sx * 0.20 * slim * s, h_fwd, 1.44 * s)), (0.105 * s, 0.12 * s, 0.095 * s))
        new_mesh_part(scene, "Body_OuterRobeChest", bm_rb, mats["primary"], "spine", arm_obj)

    elif outfit == "yoakin_bulky":
        # Massive white broad-shouldered bulky cuirass/vest with dark leather straps!
        add_cone(bm_tor, Vector((0.0, h_fwd * 0.5, 1.28 * s)), 0.185 * slim * s, chest_w * 1.12, 0.48 * s, segs=14)
        add_ellipsoid(bm_tor, Vector((0.0, h_fwd - 0.02 * s, 1.43 * s)), (chest_w * 1.18, 0.18 * s, 0.14 * s))
        for sx in (-1.0, 1.0):
            add_ellipsoid(bm_tor, Vector((sx * 0.25 * slim * s, h_fwd, 1.46 * s)), (0.135 * s, 0.145 * s, 0.105 * s), rot_euler=(0.0, sx * 0.25, 0.0))
        new_mesh_part(scene, "Body_WhiteBulkyArmor", bm_tor, mats["white"], "spine", arm_obj)
        bm_st = bmesh.new()
        for sx in (-1.0, 1.0):
            add_box(bm_st, Vector((sx * 0.12 * slim * s, h_fwd - 0.16 * s, 1.28 * s)), (0.04 * s, 0.03 * s, 0.44 * s))
        new_mesh_part(scene, "Body_ArmorStraps", bm_st, mats["leather"], "spine", arm_obj)

    elif outfit == "seymour_tunic":
        # Crisp bright white athletic tunic shirt
        add_cone(bm_tor, Vector((0.0, h_fwd * 0.5, 1.27 * s)), 0.16 * slim * s, chest_w * 1.04, 0.44 * s, segs=14)
        add_ellipsoid(bm_tor, Vector((0.0, h_fwd - 0.01 * s, 1.41 * s)), (chest_w * 1.05, 0.145 * s, 0.12 * s))
        new_mesh_part(scene, "Body_WhiteTunic", bm_tor, mats["white"], "spine", arm_obj)

    elif outfit == "merchant_vest":
        # Stout barrel-chested merchant: inner shirt (`secondary`/_dye2) + open short-sleeve vest (`primary`/_dye1)
        add_cone(bm_tor, Vector((0.0, h_fwd * 0.5 - 0.01 * s, 1.26 * s)), 0.175 * slim * s, chest_w * 0.98, 0.45 * s, segs=14)
        add_ellipsoid(bm_tor, Vector((0.0, h_fwd - 0.03 * s, 1.15 * s)), (0.195 * slim * s, 0.175 * belly * s, 0.16 * s))
        new_mesh_part(scene, "Body_MerchantShirt", bm_tor, mats["secondary"], "spine", arm_obj)

        bm_vs = bmesh.new()
        add_cone(bm_vs, Vector((0.0, h_fwd * 0.5 + 0.018 * s, 1.28 * s)), 0.185 * slim * s, chest_w * 1.06, 0.44 * s, segs=14)
        for sx in (-1.0, 1.0):
            add_box(bm_vs, Vector((sx * 0.125 * slim * s, h_fwd - 0.135 * belly * s, 1.26 * s)), (0.105 * slim * s, 0.055 * s, 0.42 * s), (0.04, 0.0, sx * -0.15))
            add_ellipsoid(bm_vs, Vector((sx * 0.21 * slim * s, h_fwd, 1.43 * s)), (0.095 * s, 0.11 * s, 0.09 * s))
        new_mesh_part(scene, "Body_MerchantVest", bm_vs, mats["primary"], "spine", arm_obj)

    elif outfit == "apron_keeper":
        # Shirt (`primary`/_dye1) + full apron bib (`secondary`/_dye2) with neck strap
        add_cone(bm_tor, Vector((0.0, h_fwd * 0.5, 1.27 * s)), 0.165 * slim * s, chest_w * 1.02, 0.44 * s, segs=14)
        add_ellipsoid(bm_tor, Vector((0.0, h_fwd - 0.01 * s, 1.41 * s)), (chest_w * 1.04, 0.15 * belly * s, 0.12 * s))
        new_mesh_part(scene, "Body_KeeperShirt", bm_tor, mats["primary"], "spine", arm_obj)

        bm_bib = bmesh.new()
        add_box(bm_bib, Vector((0.0, h_fwd - 0.145 * belly * s, 1.23 * s)), (0.24 * slim * s, 0.042 * s, 0.38 * s), (0.05, 0.0, 0.0))
        for sx in (-1.0, 1.0):
            add_box(bm_bib, Vector((sx * 0.09 * slim * s, h_fwd - 0.11 * s, 1.43 * s)), (0.032 * s, 0.032 * s, 0.12 * s))
        new_mesh_part(scene, "Body_ApronBib", bm_bib, mats["secondary"], "spine", arm_obj)

    elif outfit == "clerk_waistcoat":
        # Lean tailored V-neck waistcoat (`primary`/_dye1) over white collared shirt
        add_cone(bm_tor, Vector((0.0, h_fwd * 0.5, 1.27 * s)), 0.155 * slim * s, chest_w, 0.44 * s, segs=14)
        add_ellipsoid(bm_tor, Vector((0.0, h_fwd - 0.01 * s, 1.41 * s)), (chest_w * 1.02, 0.132 * s, 0.11 * s))
        new_mesh_part(scene, "Body_Waistcoat", bm_tor, mats["primary"], "spine", arm_obj)
        bm_cr = bmesh.new()
        add_cone(bm_cr, Vector((0.0, h_fwd - 0.03 * s, 1.44 * s)), 0.08 * s, 0.105 * s, 0.10 * s, segs=10)
        new_mesh_part(scene, "Body_ShirtCollar", bm_cr, mats["white"], "spine", arm_obj)

    elif outfit == "statesman_doublet":
        # Distinguished double-breasted doublet (`primary`/_dye1) with white collar & gold buttons
        add_cone(bm_tor, Vector((0.0, h_fwd * 0.5, 1.27 * s)), 0.165 * slim * s, chest_w * 1.04, 0.45 * s, segs=14)
        add_ellipsoid(bm_tor, Vector((0.0, h_fwd - 0.01 * s, 1.41 * s)), (chest_w * 1.05, 0.145 * s, 0.12 * s))
        new_mesh_part(scene, "Body_Doublet", bm_tor, mats["primary"], "spine", arm_obj)
        bm_bt = bmesh.new()
        for zi in (1.16, 1.26, 1.36):
            for sx in (-0.045, 0.045):
                add_ellipsoid(bm_bt, Vector((sx * s, h_fwd - 0.145 * s, zi * s)), (0.014 * s, 0.012 * s, 0.014 * s), segs=6, rings=5)
        new_mesh_part(scene, "Body_Buttons", bm_bt, mats["accent"], "spine", arm_obj)
        bm_wc = bmesh.new()
        add_cone(bm_wc, Vector((0.0, h_fwd - 0.01 * s, 1.48 * s)), 0.135 * s, 0.105 * s, 0.06 * s, segs=12)
        new_mesh_part(scene, "Body_WhiteCollar", bm_wc, mats["white"], "spine", arm_obj)

    elif outfit == "guild_surcoat":
        # Fitted jacket shoulders (`primary`/_dye1) over belted surcoat chest (`secondary`/_dye2)
        add_cone(bm_tor, Vector((0.0, h_fwd * 0.5, 1.24 * s)), 0.155 * slim * s, chest_w * 0.96, 0.40 * s, segs=14)
        new_mesh_part(scene, "Body_SurcoatChest", bm_tor, mats["secondary"], "spine", arm_obj)
        bm_jk = bmesh.new()
        add_ellipsoid(bm_jk, Vector((0.0, h_fwd - 0.005 * s, 1.41 * s)), (chest_w * 1.08, 0.145 * s, 0.12 * s))
        for sx in (-1.0, 1.0):
            add_ellipsoid(bm_jk, Vector((sx * 0.20 * slim * s, h_fwd, 1.43 * s)), (0.095 * s, 0.11 * s, 0.09 * s))
            add_box(bm_jk, Vector((sx * 0.11 * slim * s, h_fwd - 0.115 * s, 1.28 * s)), (0.08 * s, 0.04 * s, 0.34 * s))
        new_mesh_part(scene, "Body_GuildJacket", bm_jk, mats["primary"], "spine", arm_obj)

    elif outfit == "archmage_staff":
        # Grand robe (`primary`/_dye1) + contrasting chest vest (`secondary`/_dye2)
        add_cone(bm_tor, Vector((0.0, h_fwd * 0.5, 1.27 * s)), 0.16 * slim * s, chest_w, 0.44 * s, segs=14)
        new_mesh_part(scene, "Body_ArchChest", bm_tor, mats["secondary"], "spine", arm_obj)
        bm_mt = bmesh.new()
        add_cone(bm_mt, Vector((0.0, h_fwd, 1.46 * s)), 0.24 * slim * s, 0.13 * s, 0.11 * s, segs=14)
        new_mesh_part(scene, "Body_ArchMantle", bm_mt, mats["primary"], "spine", arm_obj)

    else:
        add_cone(bm_tor, Vector((0.0, h_fwd * 0.5, 1.27 * s)), 0.155 * slim * s, chest_w, 0.44 * s, segs=14)
        add_ellipsoid(bm_tor, Vector((0.0, h_fwd - 0.01 * s, 1.41 * s)), (chest_w * 1.04, 0.14 * s, 0.12 * s))
        if female:
            for sx in (-1.0, 1.0):
                add_ellipsoid(bm_tor, Vector((sx * 0.066 * s, h_fwd - 0.10 * s, 1.32 * s)), (0.066 * s, 0.066 * s, 0.060 * s), segs=10, rings=7)
        new_mesh_part(scene, "Body_Torso", bm_tor, mats["primary"], "spine", arm_obj)

    # High flared collar (Guiwynn, Lydia, Nobles, Vampire)
    if high_collar:
        bm_hc = bmesh.new()
        add_cone(bm_hc, Vector((0.0, h_fwd + 0.025 * s, 1.54 * s)), 0.12 * s, 0.21 * s, 0.14 * s, segs=12, rot_euler=(d(-16.0), 0.0, 0.0))
        new_mesh_part(scene, "Body_HighCollar", bm_hc, mats["cloak"] if outfit == "robe" else mats["primary"], "spine", arm_obj)

    # Armor shoulders / collar trim for classic outfits
    if outfit in ("plate", "brigandine", "leather"):
        bm_sh = bmesh.new()
        sh_x = 0.23 * slim * s
        for sx in (-1.0, 1.0):
            add_ellipsoid(bm_sh, Vector((sx * sh_x, h_fwd, 1.46 * s)), (0.115 * s, 0.125 * s, 0.092 * s), rot_euler=(0.0, sx * 0.28, 0.0))
            if outfit == "plate":
                add_ellipsoid(bm_sh, Vector((sx * (sh_x + 0.03 * s), h_fwd, 1.38 * s)), (0.095 * s, 0.105 * s, 0.055 * s), rot_euler=(0.0, sx * 0.42, 0.0))
        add_cone(bm_sh, Vector((0.0, h_fwd - 0.01 * s, 1.48 * s)), 0.145 * s, 0.11 * s, 0.06 * s, segs=14)
        new_mesh_part(scene, "Body_Pauldrons", bm_sh, mats["metal"] if outfit != "leather" else mats["leather"], "spine", arm_obj)
    elif outfit in ("robe", "gown", "ghost"):
        bm_col = bmesh.new()
        add_cone(bm_col, Vector((0.0, h_fwd, 1.48 * s)), 0.23 * slim * s, 0.13 * s, 0.10 * s, segs=14)
        new_mesh_part(scene, "Body_Mantle", bm_col, mats["accent"] if outfit == "robe" else mats["cloak"], "spine", arm_obj)

    if cape:
        bm_cp = bmesh.new()
        add_box(bm_cp, Vector((0.0, h_fwd + 0.15 * s, 1.18 * s)), (0.36 * slim * s, 0.026 * s, 0.58 * s), (-0.15, 0.0, 0.0))
        add_box(bm_cp, Vector((0.0, h_fwd + 0.21 * s, 0.72 * s)), (0.42 * slim * s, 0.022 * s, 0.48 * s), (-0.10, 0.0, 0.0))
        new_mesh_part(scene, "Body_Cape", bm_cp, mats["cloak"], "spine", arm_obj)

    # =========================================================================
    # 3. Head, Face, Eyes, Hair/Baldness/Beard, Headgear
    # =========================================================================
    hc = Vector((0.0, h_fwd - 0.01 * s, 1.69 * s))
    bm_hd = bmesh.new()
    add_limb(bm_hd, Vector((0.0, h_fwd, 1.48 * s)), Vector((0.0, h_fwd - 0.01 * s, 1.60 * s)), 0.055 * s, 0.050 * s, segs=8)
    add_ellipsoid(bm_hd, hc, (0.112 * s, 0.128 * s, 0.135 * s), segs=14, rings=10)
    add_box(bm_hd, hc + Vector((0.0, -0.128 * s, -0.01 * s)), (0.026 * s, 0.036 * s, 0.044 * s))
    new_mesh_part(scene, "Body_Head", bm_hd, mats["skin"], "head", arm_obj)

    bm_ey = bmesh.new()
    for sx in (-1.0, 1.0):
        add_ellipsoid(bm_ey, hc + Vector((sx * 0.042 * s, -0.122 * s, 0.018 * s)), (0.015 * s, 0.012 * s, 0.012 * s), segs=8, rings=6)
    new_mesh_part(scene, "Body_Eyes", bm_ey, mats["glow"] if glow_eyes else mats["eye_dark"], "head", arm_obj)

    if beard:
        bm_bd = bmesh.new()
        if beard == "long_white":
            # Flowing archmage wizard beard down to chest
            add_cone(bm_bd, hc + Vector((0.0, -0.105 * s, -0.18 * s)), 0.032 * s, 0.095 * s, 0.30 * s, segs=10, rot_euler=(d(-10.0), 0.0, 0.0))
            add_ellipsoid(bm_bd, hc + Vector((0.0, -0.115 * s, -0.055 * s)), (0.075 * s, 0.035 * s, 0.032 * s), segs=8, rings=6)
            bd_mat = mats["white"]
        elif beard == "trimmed_white":
            add_cone(bm_bd, hc + Vector((0.0, -0.095 * s, -0.11 * s)), 0.035 * s, 0.088 * s, 0.15 * s, segs=10, rot_euler=(d(-12.0), 0.0, 0.0))
            bd_mat = mats["white"]
        else:
            add_cone(bm_bd, hc + Vector((0.0, -0.095 * s, -0.12 * s)), 0.028 * s, 0.088 * s, 0.18 * s, segs=10, rot_euler=(d(-12.0), 0.0, 0.0))
            bd_mat = mats["hair"]
        new_mesh_part(scene, "Body_Beard", bm_bd, bd_mat, "head", arm_obj)

    if headgear in ("hair", "long_hair", "crown", "bob_hair"):
        bm_hr = bmesh.new()
        add_ellipsoid(bm_hr, hc + Vector((0.0, 0.02 * s, 0.048 * s)), (0.125 * s, 0.138 * s, 0.108 * s), segs=12, rings=8)
        if headgear == "long_hair" or female:
            # Flowing shoulder-length hair framing both cheeks & back (Lydia, Kelly, Guiwynn, Seymour, Mad Knight!)
            add_cone(bm_hr, hc + Vector((0.0, 0.095 * s, -0.11 * s)), 0.12 * s, 0.095 * s, 0.28 * s, segs=12, rot_euler=(d(-12.0), 0.0, 0.0))
            for sx in (-1.0, 1.0):
                add_ellipsoid(bm_hr, hc + Vector((sx * 0.108 * s, 0.005 * s, -0.08 * s)), (0.044 * s, 0.062 * s, 0.145 * s), segs=8, rings=6)
        elif headgear == "bob_hair":
            for sx in (-1.0, 1.0):
                add_ellipsoid(bm_hr, hc + Vector((sx * 0.112 * s, 0.015 * s, -0.03 * s)), (0.046 * s, 0.072 * s, 0.095 * s), segs=8, rings=6)
        new_mesh_part(scene, "Head_Hair", bm_hr, mats["hair"], "head", arm_obj)
        if headgear == "crown":
            bm_cr = bmesh.new()
            add_cone(bm_cr, hc + Vector((0.0, 0.0, 0.115 * s)), 0.118 * s, 0.128 * s, 0.07 * s, segs=12)
            new_mesh_part(scene, "Head_Crown", bm_cr, mats["accent"], "head", arm_obj)

    elif headgear == "bald_fringe":
        # Bald shining pate with classic elderly white/grey hair fringe around sides & back (Dolf, Egbert, Gwendylon!)
        bm_fr = bmesh.new()
        for sx in (-1.0, 1.0):
            add_ellipsoid(bm_fr, hc + Vector((sx * 0.106 * s, 0.02 * s, 0.015 * s)), (0.036 * s, 0.078 * s, 0.052 * s), segs=8, rings=6)
        add_ellipsoid(bm_fr, hc + Vector((0.0, 0.092 * s, 0.01 * s)), (0.108 * s, 0.052 * s, 0.062 * s), segs=10, rings=6)
        new_mesh_part(scene, "Head_HairFringe", bm_fr, mats["white"], "head", arm_obj)

    elif headgear == "bald_lean":
        # Completely bald / high-forehead shaved head (Yoakin, Nook, Clerks)
        if spec.get("side_tufts", False):
            bm_tf = bmesh.new()
            for sx in (-1.0, 1.0):
                add_ellipsoid(bm_tf, hc + Vector((sx * 0.104 * s, 0.025 * s, 0.01 * s)), (0.026 * s, 0.055 * s, 0.035 * s), segs=7, rings=5)
            new_mesh_part(scene, "Head_Tufts", bm_tf, mats["hair"], "head", arm_obj)

    elif headgear == "white_cap":
        # Full fluffy white shopkeeper hair/cap (Fred, Terion, Jeremy) or white hair (Talaman, Lugh)
        bm_wc = bmesh.new()
        add_ellipsoid(bm_wc, hc + Vector((0.0, 0.015 * s, 0.062 * s)), (0.132 * s, 0.145 * s, 0.105 * s), segs=12, rings=8)
        for sx in (-1.0, 1.0):
            add_ellipsoid(bm_wc, hc + Vector((sx * 0.108 * s, 0.01 * s, 0.005 * s)), (0.042 * s, 0.068 * s, 0.065 * s), segs=8, rings=6)
        new_mesh_part(scene, "Head_WhiteHair", bm_wc, mats["white"], "head", arm_obj)

    elif headgear == "maid_cap":
        # White lace maid headdress over hair (Maid 26)
        bm_hr = bmesh.new()
        add_ellipsoid(bm_hr, hc + Vector((0.0, 0.02 * s, 0.04 * s)), (0.122 * s, 0.132 * s, 0.10 * s), segs=12, rings=8)
        new_mesh_part(scene, "Head_Hair", bm_hr, mats["hair"], "head", arm_obj)
        bm_mc = bmesh.new()
        add_cone(bm_mc, hc + Vector((0.0, 0.02 * s, 0.135 * s)), 0.145 * s, 0.095 * s, 0.09 * s, segs=12)
        new_mesh_part(scene, "Head_MaidCap", bm_mc, mats["white"], "head", arm_obj)

    elif headgear == "hood":
        bm_ho = bmesh.new()
        add_ellipsoid(bm_ho, hc + Vector((0.0, 0.025 * s, 0.03 * s)), (0.145 * s, 0.168 * s, 0.155 * s), segs=12, rings=8)
        add_cone(bm_ho, hc + Vector((0.0, 0.15 * s, 0.05 * s)), 0.12 * s, 0.02 * s, 0.20 * s, segs=10, rot_euler=(d(65.0), 0.0, 0.0))
        new_mesh_part(scene, "Head_Hood", bm_ho, mats["cloak"], "head", arm_obj)

    elif headgear == "hat":
        bm_ht = bmesh.new()
        add_cone(bm_ht, hc + Vector((0.0, 0.0, 0.10 * s)), 0.22 * s, 0.22 * s, 0.024 * s, segs=14)
        add_cone(bm_ht, hc + Vector((0.0, 0.01 * s, 0.20 * s)), 0.12 * s, 0.05 * s, 0.19 * s, segs=12)
        new_mesh_part(scene, "Head_Hat", bm_ht, mats["cloak"], "head", arm_obj)

    elif headgear == "turban":
        bm_tb = bmesh.new()
        add_ellipsoid(bm_tb, hc + Vector((0.0, 0.01 * s, 0.08 * s)), (0.155 * s, 0.165 * s, 0.115 * s), segs=14, rings=9)
        new_mesh_part(scene, "Head_Turban", bm_tb, mats["cloak"], "head", arm_obj)

    elif headgear == "headband":
        # Mage/Archmage `51` colored headband/hair
        bm_hr = bmesh.new()
        add_ellipsoid(bm_hr, hc + Vector((0.0, 0.02 * s, 0.055 * s)), (0.126 * s, 0.138 * s, 0.095 * s), segs=12, rings=8)
        new_mesh_part(scene, "Head_Headband", bm_hr, mats["hair"], "head", arm_obj)

    elif headgear in ("knight_helm", "open_helm", "kettle_helm", "horned_helm", "winged_helm"):
        bm_hm = bmesh.new()
        add_ellipsoid(bm_hm, hc + Vector((0.0, 0.01 * s, 0.05 * s)), (0.134 * s, 0.148 * s, 0.125 * s), segs=14, rings=10)
        if headgear == "kettle_helm":
            add_cone(bm_hm, hc + Vector((0.0, 0.0, 0.07 * s)), 0.21 * s, 0.14 * s, 0.06 * s, segs=14)
        elif headgear == "open_helm":
            # Open-faced steel bascinet/sallet (Logain!) with cheek guards & crest
            for sx in (-1.0, 1.0):
                add_box(bm_hm, hc + Vector((sx * 0.115 * s, -0.02 * s, -0.03 * s)), (0.032 * s, 0.095 * s, 0.12 * s))
            add_box(bm_hm, hc + Vector((0.0, 0.01 * s, 0.165 * s)), (0.026 * s, 0.20 * s, 0.045 * s))
        else:
            # Closed visor / nasal guard (City Guard 5, Imperial Seyan 50)
            add_box(bm_hm, hc + Vector((0.0, -0.135 * s, -0.01 * s)), (0.026 * s, 0.028 * s, 0.115 * s))
            add_box(bm_hm, hc + Vector((0.0, 0.01 * s, 0.175 * s)), (0.026 * s, 0.22 * s, 0.055 * s))
        if headgear == "horned_helm":
            for sx in (-1.0, 1.0):
                add_cone(bm_hm, hc + Vector((sx * 0.18 * s, -0.02 * s, 0.15 * s)), 0.036 * s, 0.005 * s, 0.24 * s, segs=8, rot_euler=(d(-18.0), sx * d(42.0), 0.0))
        elif headgear == "winged_helm":
            for sx in (-1.0, 1.0):
                add_box(bm_hm, hc + Vector((sx * 0.16 * s, 0.03 * s, 0.14 * s)), (0.03 * s, 0.16 * s, 0.18 * s), (d(22.0), sx * d(25.0), 0.0))
        new_mesh_part(scene, "Head_Helm", bm_hm, mats["metal"], "head", arm_obj)

    # Bespoke accessories (quill behind left ear, coin pouch, hammer, potion, ledger, sash)
    _add_accessories(scene, arm_obj, accessories, hc, h_fwd, slim, s, mats)

    # =========================================================================
    # 4. Arms, Sleeves & Hands
    # =========================================================================
    sh_x = 0.22 * slim * s
    # Pick authentic upper/forearm sleeve materials per outfit!
    if outfit == "merchant_vest":
        ua_mat, fa_mat = mats["primary"], mats["white"]  # Green vest sleeves + rolled white shirtsleeves!
    elif outfit == "clerk_waistcoat":
        ua_mat, fa_mat = mats["tertiary"], mats["tertiary"]  # `_dye3` fitted sleeves (Nook, Clerks)
    elif outfit == "statesman_doublet":
        ua_mat, fa_mat = mats["secondary"], mats["secondary"]  # `_dye2` puffed formal sleeves (Talaman, Lugh)
    elif outfit == "mage_robe":
        ua_mat, fa_mat = mats["secondary"], mats["secondary"]  # `_dye2` wide mage sleeves
    elif outfit == "open_elder_robe":
        ua_mat, fa_mat = mats["primary"], mats["primary"]  # Flowing wizard sleeves
    elif outfit == "yoakin_bulky":
        ua_mat, fa_mat = mats["skin"], mats["metal"]  # Bare muscular upper arms + steel vambraces!
    elif outfit == "seymour_tunic":
        ua_mat, fa_mat = mats["white"], mats["skin"]  # Short-sleeve white tunic + bare forearms!
    elif outfit == "warrior_armor":
        ua_mat, fa_mat = mats["primary"], mats["metal"]  # `_dye1` sleeves + steel gauntlets/bracers!
    elif outfit == "townsman_tunic":
        ua_mat, fa_mat = mats["primary"], mats["white"]  # Tunic sleeves + rolled white cuffs!
    elif outfit == "fitted_lady":
        ua_mat, fa_mat = mats["primary"], mats["primary"]
    elif outfit == "guild_surcoat":
        ua_mat, fa_mat = mats["primary"], mats["metal"]
    elif outfit == "plate":
        ua_mat, fa_mat = mats["metal"], mats["metal"]
    else:
        ua_mat, fa_mat = mats["primary"], mats["secondary"]

    puffed = outfit in ("statesman_doublet", "ballgown", "mage_robe", "open_elder_robe")
    for tag, sx in [("R", -1.0), ("L", 1.0)]:
        p0 = Vector((sx * sh_x, h_fwd, 1.44 * s))
        p1 = Vector((sx * (sh_x + 0.12 * s), h_fwd - 0.02 * s, 1.15 * s))
        p2 = Vector((sx * (sh_x + (0.17 if tag == "R" else 0.15) * s), h_fwd - (0.15 if tag == "R" else 0.17) * s, (0.92 if tag == "R" else 0.95) * s))

        bm_ua = bmesh.new()
        r_top = (0.072 if puffed else 0.056) * min(slim, 1.15) * s
        r_elb = (0.062 if puffed else 0.048) * min(slim, 1.15) * s
        add_limb(bm_ua, p0, p1, r_top, r_elb, segs=10)
        new_mesh_part(scene, f"Arm_U_{tag}", bm_ua, ua_mat, f"upper_arm.{tag}", arm_obj)

        bm_fa = bmesh.new()
        r_wr = (0.060 if outfit in ("mage_robe", "open_elder_robe") else 0.038) * min(slim, 1.12) * s
        add_limb(bm_fa, p1, p2, r_elb * 0.92, r_wr, segs=10)
        new_mesh_part(scene, f"Arm_F_{tag}", bm_fa, fa_mat, f"forearm.{tag}", arm_obj)

        bm_hd_h = bmesh.new()
        add_ellipsoid(bm_hd_h, p2 + Vector((0.0, -0.02 * s, -0.02 * s)), (0.042 * s, 0.046 * s, 0.042 * s), segs=8, rings=6)
        hand_mat = mats["metal"] if outfit in ("plate", "warrior_armor") else mats["skin"]
        new_mesh_part(scene, f"Hand_{tag}", bm_hd_h, hand_mat, f"forearm.{tag}", arm_obj)

    # =========================================================================
    # 5. Weapons & Shield
    # =========================================================================
    hand_r = Vector((-(sh_x + 0.17 * s), h_fwd - 0.15 * s, 0.92 * s))
    hand_l = Vector(((sh_x + 0.15 * s), h_fwd - 0.17 * s, 0.95 * s))
    _add_weapon(scene, arm_obj, weapon_r, "weapon.R", hand_r, mats, scale=s, side=-1.0)
    _add_weapon(scene, arm_obj, weapon_l, "weapon.L", hand_l, mats, scale=s, side=1.0)
    _add_shield(scene, arm_obj, shield, hand_l, mats, scale=s)

    # =========================================================================
    # 6. Legs, Breeches, Stockings & Boots
    # =========================================================================
    hip_x = 0.115 * min(slim, 1.12) * s
    if outfit == "merchant_vest":
        th_mat, sh_mat, ft_mat = mats["leather"], mats["stocking"], mats["primary"]  # Brown breeches, grey stockings, dyed ankle cuffs!
    elif outfit == "clerk_waistcoat":
        th_mat, sh_mat, ft_mat = mats["secondary"], mats["white"], mats["leather"]  # `_dye2` breeches, white stockings, dark shoes!
    elif outfit in ("statesman_doublet", "guild_surcoat"):
        th_mat, sh_mat, ft_mat = mats["stocking"], mats["stocking"], mats["leather"]  # Grey trousers/tights + dark boots!
    elif outfit in ("townsman_tunic", "fitted_lady"):
        th_mat, sh_mat, ft_mat = mats["tertiary"], mats["tertiary"], mats["leather"]  # `_dye3` trousers + dark boots!
    elif outfit == "warrior_armor":
        th_mat, sh_mat, ft_mat = mats["secondary"], mats["leather"], mats["leather"]  # `_dye2` trousers + leather boots!
    elif outfit == "plate":
        th_mat, sh_mat, ft_mat = mats["metal"], mats["metal"], mats["metal"]
    else:
        th_mat, sh_mat, ft_mat = mats["secondary"], mats["leather"], mats["leather"]

    for tag, sx in [("R", -1.0), ("L", 1.0)]:
        hip = Vector((sx * hip_x, 0.0, 0.92 * s))
        knee = Vector((sx * (hip_x + 0.02 * s), -0.03 * s, 0.49 * s))
        ankle = Vector((sx * (hip_x + 0.03 * s), 0.01 * s, 0.07 * s))
        toe = Vector((sx * (hip_x + 0.04 * s), -0.15 * s, 0.025 * s))

        bm_th = bmesh.new()
        add_limb(bm_th, hip, knee, 0.076 * min(slim, 1.14) * s, 0.058 * min(slim, 1.12) * s, segs=10)
        new_mesh_part(scene, f"Leg_Thigh_{tag}", bm_th, th_mat, f"thigh.{tag}", arm_obj)

        bm_sh = bmesh.new()
        add_limb(bm_sh, knee, ankle, 0.058 * min(slim, 1.12) * s, 0.046 * s, segs=10)
        new_mesh_part(scene, f"Leg_Shin_{tag}", bm_sh, sh_mat, f"shin.{tag}", arm_obj)

        bm_ft = bmesh.new()
        add_ellipsoid(bm_ft, ankle + Vector((0.0, -0.04 * s, -0.025 * s)), (0.056 * s, 0.095 * s, 0.048 * s), segs=10, rings=7)
        add_ellipsoid(bm_ft, toe + Vector((0.0, 0.02 * s, 0.015 * s)), (0.046 * s, 0.070 * s, 0.036 * s), segs=10, rings=7)
        new_mesh_part(scene, f"Boot_{tag}", bm_ft, ft_mat, f"foot.{tag}", arm_obj)

    actions = {
        "idle": create_action(arm_obj, "idle", 56, lambda b, t: _pose_grounded_idle(b, t, style), loop=True),
        "walk": create_action(arm_obj, "walk", 24, lambda b, t: _pose_grounded_walk(b, t, style), loop=True),
        "attack1": create_action(arm_obj, "attack1", 24, _pose_attack, loop=False),
        "cast": create_action(arm_obj, "cast", 24, _pose_cast, loop=False),
        "death": create_action(arm_obj, "death", 24, _pose_death, loop=False),
    }
    return arm_obj, actions
