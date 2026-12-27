"""
Procedural Dark-Fantasy Skeleton Warrior (Archetype 8) for Astonia 3.

Covers Cameron's Skeletons (121/122/123/124) plus Fire & Ice Skeleton variants (173/174)
via Astonia's trans_charno() tinting & scaling table.

Exports:
  build_character(scene) -> { "root": Object, "armature": Object, "actions": dict }
"""

import math
import bpy
import bmesh
from mathutils import Euler, Matrix, Vector


def _set_smooth(obj):
    if obj.type != "MESH":
        return
    for poly in obj.data.polygons:
        poly.use_smooth = True


def _make_material(
    name: str,
    base_color,
    dark_color,
    metallic: float = 0.0,
    roughness: float = 0.65,
    noise_scale: float = 12.0,
    bump_strength: float = 0.12,
    emission_color=None,
    emission_strength: float = 0.0,
):
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    nt = mat.node_tree
    nt.nodes.clear()

    out = nt.nodes.new("ShaderNodeOutputMaterial")
    bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
    bsdf.inputs["Metallic"].default_value = metallic
    bsdf.inputs["Roughness"].default_value = roughness
    nt.links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])

    if emission_color is not None and emission_strength > 0.0:
        bsdf.inputs["Base Color"].default_value = (*base_color, 1.0)
        if "Emission Color" in bsdf.inputs:
            bsdf.inputs["Emission Color"].default_value = (*emission_color, 1.0)
            bsdf.inputs["Emission Strength"].default_value = emission_strength
        return mat

    tex_coord = nt.nodes.new("ShaderNodeTexCoord")
    noise = nt.nodes.new("ShaderNodeTexNoise")
    noise.inputs["Scale"].default_value = noise_scale
    noise.inputs["Detail"].default_value = 6.0
    noise.inputs["Roughness"].default_value = 0.6
    nt.links.new(tex_coord.outputs["Object"], noise.inputs["Vector"])

    ao = nt.nodes.new("ShaderNodeAmbientOcclusion")
    ao.samples = 8
    ao.inputs["Distance"].default_value = 0.28

    mix_patina = nt.nodes.new("ShaderNodeMix")
    mix_patina.data_type = "RGBA"
    mix_patina.inputs[6].default_value = (*dark_color, 1.0)
    mix_patina.inputs[7].default_value = (*base_color, 1.0)
    nt.links.new(noise.outputs["Fac"], mix_patina.inputs[0])

    # Multiply AO crevices into diffuse color so ribs, armor plates & rivets pop at isometric scale
    mix_ao = nt.nodes.new("ShaderNodeMix")
    mix_ao.data_type = "RGBA"
    mix_ao.blend_type = "MULTIPLY"
    mix_ao.inputs[0].default_value = 0.62
    nt.links.new(mix_patina.outputs[2], mix_ao.inputs[6])
    nt.links.new(ao.outputs["AO"], mix_ao.inputs[7])
    nt.links.new(mix_ao.outputs[2], bsdf.inputs["Base Color"])

    if bump_strength > 0.0:
        bump = nt.nodes.new("ShaderNodeBump")
        bump.inputs["Strength"].default_value = bump_strength
        bump.inputs["Distance"].default_value = 0.02
        nt.links.new(noise.outputs["Fac"], bump.inputs["Height"])
        nt.links.new(bump.outputs["Normal"], bsdf.inputs["Normal"])

    return mat


def _build_materials():
    return {
        "bone": _make_material(
            "Mat_AgedBone",
            base_color=(0.76, 0.70, 0.56),
            dark_color=(0.34, 0.28, 0.20),
            metallic=0.0,
            roughness=0.58,
            noise_scale=16.0,
            bump_strength=0.14,
        ),
        "bone_dark": _make_material(
            "Mat_SocketDark",
            base_color=(0.06, 0.04, 0.04),
            dark_color=(0.02, 0.01, 0.01),
            metallic=0.0,
            roughness=0.90,
            noise_scale=8.0,
            bump_strength=0.0,
        ),
        "eye_glow": _make_material(
            "Mat_UndeadEye",
            base_color=(1.0, 0.36, 0.08),
            dark_color=(0.9, 0.2, 0.05),
            emission_color=(1.0, 0.40, 0.08),
            emission_strength=5.5,
        ),
        "iron": _make_material(
            "Mat_ForgedIron",
            base_color=(0.30, 0.32, 0.36),
            dark_color=(0.11, 0.10, 0.10),
            metallic=0.82,
            roughness=0.44,
            noise_scale=18.0,
            bump_strength=0.18,
        ),
        "steel": _make_material(
            "Mat_BladeSteel",
            base_color=(0.62, 0.65, 0.70),
            dark_color=(0.24, 0.25, 0.28),
            metallic=0.92,
            roughness=0.28,
            noise_scale=22.0,
            bump_strength=0.10,
        ),
        "bronze": _make_material(
            "Mat_TarnishedBronze",
            base_color=(0.56, 0.38, 0.18),
            dark_color=(0.20, 0.14, 0.07),
            metallic=0.78,
            roughness=0.40,
            noise_scale=14.0,
            bump_strength=0.12,
        ),
        "cloth": _make_material(
            "Mat_TatteredCrimson",
            base_color=(0.34, 0.07, 0.07),
            dark_color=(0.11, 0.03, 0.03),
            metallic=0.0,
            roughness=0.86,
            noise_scale=14.0,
            bump_strength=0.22,
        ),
        "leather": _make_material(
            "Mat_WornLeather",
            base_color=(0.22, 0.13, 0.07),
            dark_color=(0.08, 0.05, 0.03),
            metallic=0.0,
            roughness=0.74,
            noise_scale=16.0,
            bump_strength=0.18,
        ),
        "wood": _make_material(
            "Mat_ShieldOak",
            base_color=(0.26, 0.16, 0.09),
            dark_color=(0.10, 0.06, 0.03),
            metallic=0.0,
            roughness=0.78,
            noise_scale=10.0,
            bump_strength=0.20,
        ),
    }


def _new_mesh_obj(scene, name: str, bm: bmesh.types.BMesh, mat, bone_name: str, armature, smooth=True):
    mesh = bpy.data.meshes.new(name)
    bm.to_mesh(mesh)
    bm.free()
    obj = bpy.data.objects.new(name, mesh)
    scene.collection.objects.link(obj)
    obj.data.materials.append(mat)
    if smooth:
        _set_smooth(obj)
    obj.parent = armature
    obj.parent_type = "BONE"
    obj.parent_bone = bone_name
    # Compensate Blender's bone-tail parenting offset so coordinates are in bone-local (head) space
    bone = armature.data.bones[bone_name]
    obj.matrix_parent_inverse = (armature.matrix_world @ bone.matrix_local @ Matrix.Translation((0.0, bone.length, 0.0))).inverted()
    return obj


def _add_ellipsoid(bm, center, radii, segs=14, rings=10, rot_euler=(0.0, 0.0, 0.0)):
    mat = Matrix.Translation(center) @ Euler(rot_euler, "XYZ").to_matrix().to_4x4() @ Matrix.Diagonal((*radii, 1.0))
    bmesh.ops.create_uvsphere(bm, u_segments=segs, v_segments=rings, radius=1.0, matrix=mat)


def _add_limb_bone(bm, p0: Vector, p1: Vector, r_mid: float, r_end: float, segs=10):
    vec = p1 - p0
    length = vec.length
    if length < 1e-4:
        return
    quat = Vector((0.0, 0.0, 1.0)).rotation_difference(vec.normalized())
    mid = (p0 + p1) * 0.5
    shaft_mat = Matrix.Translation(mid) @ quat.to_matrix().to_4x4()
    bmesh.ops.create_cone(
        bm,
        cap_ends=True,
        cap_tris=False,
        segments=segs,
        radius1=r_mid * 1.15,
        radius2=r_mid * 1.05,
        depth=length * 0.88,
        matrix=shaft_mat,
    )
    # Knobby anatomical bone condyles at both ends
    for end_pt in (p0, p1):
        for sx in (-1.0, 1.0):
            off = quat @ Vector((sx * r_end * 0.45, 0.0, 0.0))
            _add_ellipsoid(bm, end_pt + off, (r_end * 0.78, r_end * 0.85, r_end * 0.78), segs=10, rings=7)


def _add_box(bm, center, size, rot_euler=(0.0, 0.0, 0.0)):
    mat = Matrix.Translation(center) @ Euler(rot_euler, "XYZ").to_matrix().to_4x4() @ Matrix.Diagonal((*size, 1.0))
    bmesh.ops.create_cube(bm, size=1.0, matrix=mat)


def _build_armature(scene, root):
    arm_data = bpy.data.armatures.new("SkeletonRig")
    arm_obj = bpy.data.objects.new("SkeletonRig", arm_data)
    scene.collection.objects.link(arm_obj)
    arm_obj.parent = root

    bpy.context.view_layer.objects.active = arm_obj
    bpy.ops.object.mode_set(mode="EDIT")
    eb = arm_data.edit_bones

    def add_bone(name, head, tail, parent=None, connected=False):
        b = eb.new(name)
        b.head = Vector(head)
        b.tail = Vector(tail)
        if parent is not None:
            b.parent = eb[parent]
            b.use_connect = connected
        return b

    # Proportions for a 1.85m heroic dark-fantasy skeleton facing -Y
    add_bone("pelvis", (0.0, 0.0, 0.94), (0.0, 0.0, 1.08))
    add_bone("spine", (0.0, 0.0, 1.08), (0.0, 0.0, 1.48), "pelvis", True)
    add_bone("head", (0.0, -0.01, 1.50), (0.0, -0.01, 1.84), "spine", False)

    # Arms (character right is -X when facing -Y, character left is +X)
    # Wider athletic shoulder-to-hand silhouette so sword & shield never cross
    add_bone("upper_arm.R", (-0.23, 0.0, 1.44), (-0.36, -0.02, 1.15), "spine", False)
    add_bone("forearm.R", (-0.36, -0.02, 1.15), (-0.42, -0.15, 0.92), "upper_arm.R", True)
    add_bone("weapon.R", (-0.42, -0.15, 0.92), (-0.46, -0.35, 1.00), "forearm.R", True)

    add_bone("upper_arm.L", (0.23, 0.0, 1.44), (0.35, -0.02, 1.15), "spine", False)
    add_bone("forearm.L", (0.35, -0.02, 1.15), (0.38, -0.17, 0.96), "upper_arm.L", True)

    # Legs (wider grounded dark-fantasy stance)
    add_bone("thigh.R", (-0.12, 0.0, 0.92), (-0.15, -0.03, 0.49), "pelvis", False)
    add_bone("shin.R", (-0.15, -0.03, 0.49), (-0.16, 0.01, 0.07), "thigh.R", True)
    add_bone("foot.R", (-0.16, 0.01, 0.07), (-0.17, -0.15, 0.02), "shin.R", True)

    add_bone("thigh.L", (0.12, 0.0, 0.92), (0.15, -0.03, 0.49), "pelvis", False)
    add_bone("shin.L", (0.15, -0.03, 0.49), (0.16, 0.01, 0.07), "thigh.L", True)
    add_bone("foot.L", (0.16, 0.01, 0.07), (0.17, -0.15, 0.02), "shin.L", True)

    bpy.ops.object.mode_set(mode="OBJECT")
    for pb in arm_obj.pose.bones:
        pb.rotation_mode = "XYZ"
    return arm_obj


def _build_geometry(scene, arm_obj, mats):
    # 1. Pelvis + Leather Belt + Bronze Buckle + Tattered Crimson Loincloth
    bm_pelvis = bmesh.new()
    _add_ellipsoid(bm_pelvis, Vector((0.0, 0.0, 0.95)), (0.175, 0.105, 0.095), segs=14, rings=10)
    _add_ellipsoid(bm_pelvis, Vector((-0.11, 0.0, 0.97)), (0.075, 0.09, 0.085), segs=12, rings=8)
    _add_ellipsoid(bm_pelvis, Vector((0.11, 0.0, 0.97)), (0.075, 0.09, 0.085), segs=12, rings=8)
    _new_mesh_obj(scene, "Skel_Pelvis", bm_pelvis, mats["bone"], "pelvis", arm_obj)

    bm_belt = bmesh.new()
    bmesh.ops.create_cone(
        bm_belt,
        cap_ends=True,
        segments=18,
        radius1=0.172,
        radius2=0.146,
        depth=0.072,
        matrix=Matrix.Translation((0.0, 0.0, 1.00)),
    )
    _new_mesh_obj(scene, "Skel_Belt", bm_belt, mats["leather"], "pelvis", arm_obj)

    bm_buckle = bmesh.new()
    _add_box(bm_buckle, Vector((0.0, -0.185, 1.01)), (0.085, 0.032, 0.085))
    _new_mesh_obj(scene, "Skel_Buckle", bm_buckle, mats["bronze"], "pelvis", arm_obj, smooth=False)

    bm_cloth = bmesh.new()
    # Front and rear weathered tabards (slightly splayed so legs clear them cleanly)
    _add_box(bm_cloth, Vector((0.0, -0.155, 0.74)), (0.17, 0.025, 0.44), rot_euler=(0.14, 0.0, 0.0))
    _add_box(bm_cloth, Vector((-0.07, -0.14, 0.78)), (0.09, 0.024, 0.34), rot_euler=(0.12, 0.0, 0.16))
    _add_box(bm_cloth, Vector((0.07, -0.14, 0.78)), (0.09, 0.024, 0.34), rot_euler=(0.12, 0.0, -0.16))
    _add_box(bm_cloth, Vector((0.0, 0.145, 0.74)), (0.19, 0.025, 0.42), rot_euler=(-0.14, 0.0, 0.0))
    _new_mesh_obj(scene, "Skel_Loincloth", bm_cloth, mats["cloth"], "pelvis", arm_obj)

    # 2. Spine + Articulated Ribcage + Sternum + Clavicles + Rusted Iron Chest Harness
    bm_torso = bmesh.new()
    # Vertebral column
    for i in range(7):
        z = 1.05 + i * 0.072
        _add_ellipsoid(bm_torso, Vector((0.0, 0.055, z)), (0.044, 0.046, 0.034), segs=10, rings=7)
        # Dorsal spinous process
        _add_box(bm_torso, Vector((0.0, 0.095, z)), (0.022, 0.045, 0.022))

    # 6 curved rib pairs wrapping from spine to sternum
    for i in range(6):
        t = i / 5.0
        z = 1.15 + i * 0.056
        rx = 0.15 + 0.055 * math.sin(t * math.pi * 0.85)
        ry = 0.115 + 0.025 * math.sin(t * math.pi)
        for side in (-1.0, 1.0):
            pts = []
            for s in range(7):
                ang = -0.35 + (s / 6.0) * 2.55
                px = side * math.sin(ang) * rx
                py = math.cos(ang) * ry - 0.01
                pz = z - 0.025 * math.sin(ang * 0.5)
                pts.append(Vector((px, py, pz)))
            for a, b in zip(pts, pts[1:]):
                _add_limb_bone(bm_torso, a, b, 0.017, 0.015, segs=7)

    # Sternum plate + Clavicles
    _add_box(bm_torso, Vector((0.0, -0.115, 1.33)), (0.068, 0.028, 0.24), rot_euler=(0.08, 0.0, 0.0))
    _add_limb_bone(bm_torso, Vector((-0.03, -0.10, 1.46)), Vector((-0.24, -0.01, 1.45)), 0.020, 0.024, segs=8)
    _add_limb_bone(bm_torso, Vector((0.03, -0.10, 1.46)), Vector((0.24, -0.01, 1.45)), 0.020, 0.024, segs=8)
    _new_mesh_obj(scene, "Skel_Ribcage", bm_torso, mats["bone"], "spine", arm_obj)

    # Iron pauldrons (forged layered medieval shoulder guards) + tattered shoulder mantle
    bm_armor = bmesh.new()
    for side in (-1.0, 1.0):
        _add_ellipsoid(
            bm_armor,
            Vector((side * 0.255, 0.0, 1.47)),
            (0.115, 0.125, 0.095),
            segs=14,
            rings=10,
            rot_euler=(0.0, side * 0.32, 0.0),
        )
        _add_ellipsoid(
            bm_armor,
            Vector((side * 0.285, 0.0, 1.39)),
            (0.095, 0.110, 0.060),
            segs=12,
            rings=8,
            rot_euler=(0.0, side * 0.45, 0.0),
        )
        # Shoulder spike/ridge
        bmesh.ops.create_cone(
            bm_armor,
            cap_ends=True,
            segments=8,
            radius1=0.028,
            radius2=0.004,
            depth=0.095,
            matrix=Matrix.Translation((side * 0.28, 0.0, 1.56))
            @ Euler((0.0, side * 0.45, 0.0), "XYZ").to_matrix().to_4x4(),
        )
    # Iron gorget collar ring
    bmesh.ops.create_cone(
        bm_armor,
        cap_ends=True,
        segments=16,
        radius1=0.15,
        radius2=0.11,
        depth=0.065,
        matrix=Matrix.Translation((0.0, -0.01, 1.48)),
    )
    _new_mesh_obj(scene, "Skel_Pauldrons", bm_armor, mats["iron"], "spine", arm_obj)

    # Tattered crimson war-cape draped cleanly down the back of the shoulders
    bm_cape = bmesh.new()
    _add_box(bm_cape, Vector((0.0, 0.145, 1.24)), (0.34, 0.026, 0.48), rot_euler=(-0.16, 0.0, 0.0))
    _add_box(bm_cape, Vector((-0.09, 0.195, 0.92)), (0.16, 0.022, 0.34), rot_euler=(-0.10, 0.0, 0.08))
    _add_box(bm_cape, Vector((0.08, 0.195, 0.89)), (0.18, 0.022, 0.38), rot_euler=(-0.12, 0.0, -0.06))
    _new_mesh_obj(scene, "Skel_BackCape", bm_cape, mats["cloth"], "spine", arm_obj)

    # 3. Sculpted Fierce Dark-Fantasy Skull + Nasal Spangenhelm + Ember Eyes
    bm_skull = bmesh.new()
    # Cranium dome
    _add_ellipsoid(bm_skull, Vector((0.0, 0.01, 1.715)), (0.116, 0.138, 0.126), segs=18, rings=12)
    # Furrowed brow ridge & tight zygomatic cheekbones
    _add_ellipsoid(bm_skull, Vector((0.0, -0.105, 1.710)), (0.092, 0.036, 0.024), segs=12, rings=8)
    for side in (-1.0, 1.0):
        _add_ellipsoid(bm_skull, Vector((side * 0.068, -0.092, 1.648)), (0.036, 0.038, 0.030), segs=10, rings=8)
    # Tapered maxilla, teeth row & angular mandible
    _add_box(bm_skull, Vector((0.0, -0.098, 1.602)), (0.082, 0.058, 0.044))
    _add_box(bm_skull, Vector((0.0, -0.088, 1.548)), (0.072, 0.066, 0.036), rot_euler=(0.10, 0.0, 0.0))
    for tx in (-0.028, -0.014, 0.0, 0.014, 0.028):
        _add_box(bm_skull, Vector((tx, -0.126, 1.582)), (0.010, 0.014, 0.022))
    # Neck vertebrae
    _add_limb_bone(bm_skull, Vector((0.0, 0.02, 1.49)), Vector((0.0, 0.01, 1.61)), 0.030, 0.032, segs=8)
    _new_mesh_obj(scene, "Skel_Skull", bm_skull, mats["bone"], "head", arm_obj)

    bm_sockets = bmesh.new()
    for side in (-1.0, 1.0):
        _add_ellipsoid(bm_sockets, Vector((side * 0.042, -0.118, 1.676)), (0.030, 0.024, 0.027), segs=10, rings=8)
    _add_ellipsoid(bm_sockets, Vector((0.0, -0.128, 1.636)), (0.015, 0.020, 0.024), segs=8, rings=6)
    _new_mesh_obj(scene, "Skel_Sockets", bm_sockets, mats["bone_dark"], "head", arm_obj)

    bm_eyes = bmesh.new()
    for side in (-1.0, 1.0):
        _add_ellipsoid(bm_eyes, Vector((side * 0.042, -0.135, 1.676)), (0.013, 0.011, 0.011), segs=8, rings=6)
    _new_mesh_obj(scene, "Skel_Eyes", bm_eyes, mats["eye_glow"], "head", arm_obj)

    # Domed medieval iron spangenhelm cap with brow rim & nasal guard
    bm_helm = bmesh.new()
    _add_ellipsoid(bm_helm, Vector((0.0, 0.015, 1.765)), (0.128, 0.148, 0.092), segs=18, rings=10)
    bmesh.ops.create_cone(
        bm_helm,
        cap_ends=True,
        segments=18,
        radius1=0.136,
        radius2=0.130,
        depth=0.042,
        matrix=Matrix.Translation((0.0, 0.012, 1.742)),
    )
    _add_box(bm_helm, Vector((0.0, -0.132, 1.702)), (0.022, 0.024, 0.088))
    _add_box(bm_helm, Vector((0.0, 0.015, 1.845)), (0.022, 0.21, 0.036))
    _new_mesh_obj(scene, "Skel_HelmBand", bm_helm, mats["iron"], "head", arm_obj)

    # 4. Arms, Skeletal Hands, Iron Vambraces
    for side_tag, sx, ua_p0, ua_p1, fa_p1 in [
        ("R", -1.0, Vector((-0.23, 0.0, 1.44)), Vector((-0.36, -0.02, 1.15)), Vector((-0.42, -0.15, 0.92))),
        ("L", 1.0, Vector((0.23, 0.0, 1.44)), Vector((0.35, -0.02, 1.15)), Vector((0.38, -0.17, 0.96))),
    ]:
        bm_ua = bmesh.new()
        _add_limb_bone(bm_ua, ua_p0, ua_p1, 0.026, 0.035, segs=10)
        _new_mesh_obj(scene, f"Skel_UpperArm_{side_tag}", bm_ua, mats["bone"], f"upper_arm.{side_tag}", arm_obj)

        bm_fa = bmesh.new()
        _add_limb_bone(bm_fa, ua_p1, fa_p1, 0.022, 0.030, segs=10)
        _add_ellipsoid(bm_fa, fa_p1 + Vector((0.0, -0.02, -0.02)), (0.040, 0.045, 0.042), segs=10, rings=7)
        _new_mesh_obj(scene, f"Skel_Forearm_{side_tag}", bm_fa, mats["bone"], f"forearm.{side_tag}", arm_obj)

        bm_bracer = bmesh.new()
        mid_fa = ua_p1.lerp(fa_p1, 0.62)
        dir_fa = (fa_p1 - ua_p1).normalized()
        q_fa = Vector((0.0, 0.0, 1.0)).rotation_difference(dir_fa)
        bmesh.ops.create_cone(
            bm_bracer,
            cap_ends=True,
            segments=12,
            radius1=0.046,
            radius2=0.039,
            depth=0.13,
            matrix=Matrix.Translation(mid_fa) @ q_fa.to_matrix().to_4x4(),
        )
        _new_mesh_obj(scene, f"Skel_Bracer_{side_tag}", bm_bracer, mats["iron"], f"forearm.{side_tag}", arm_obj)

    # 5. Right-Hand Medieval Broadsword (angled outward-forward cleanly clear of shield)
    hand_r = Vector((-0.42, -0.15, 0.92))
    sword_rot = Euler((math.radians(52.0), math.radians(-18.0), math.radians(14.0)), "XYZ").to_matrix().to_4x4()
    sword_base = Matrix.Translation(hand_r) @ sword_rot

    bm_blade = bmesh.new()
    blade_mat = sword_base @ Matrix.Translation((0.0, 0.0, 0.54)) @ Matrix.Diagonal((0.072, 0.018, 0.84, 1.0))
    bmesh.ops.create_cube(bm_blade, size=1.0, matrix=blade_mat)
    tip_mat = sword_base @ Matrix.Translation((0.0, 0.0, 1.04)) @ Matrix.Diagonal((1.0, 0.28, 1.0, 1.0))
    bmesh.ops.create_cone(bm_blade, cap_ends=True, segments=4, radius1=0.050, radius2=0.002, depth=0.18, matrix=tip_mat)
    _new_mesh_obj(scene, "Skel_SwordBlade", bm_blade, mats["steel"], "weapon.R", arm_obj, smooth=False)

    bm_hilt = bmesh.new()
    guard_mat = sword_base @ Matrix.Translation((0.0, 0.0, 0.11)) @ Matrix.Diagonal((0.26, 0.036, 0.036, 1.0))
    bmesh.ops.create_cube(bm_hilt, size=1.0, matrix=guard_mat)
    pommel_mat = sword_base @ Matrix.Translation((0.0, 0.0, -0.14))
    bmesh.ops.create_uvsphere(bm_hilt, u_segments=10, v_segments=8, radius=0.038, matrix=pommel_mat)
    _new_mesh_obj(scene, "Skel_SwordHilt", bm_hilt, mats["bronze"], "weapon.R", arm_obj)

    bm_grip = bmesh.new()
    grip_mat = sword_base @ Matrix.Translation((0.0, 0.0, -0.015))
    bmesh.ops.create_cone(bm_grip, cap_ends=True, segments=10, radius1=0.022, radius2=0.024, depth=0.22, matrix=grip_mat)
    _new_mesh_obj(scene, "Skel_SwordGrip", bm_grip, mats["leather"], "weapon.R", arm_obj)

    # 6. Left-Forearm Battle-Scarred Round Wooden/Iron Buckler Shield (held cleanly on left flank)
    shield_center = Vector((0.46, -0.18, 1.05))
    shield_rot = Euler((0.0, math.radians(82.0), math.radians(-22.0)), "XYZ").to_matrix().to_4x4()
    shield_mat = Matrix.Translation(shield_center) @ shield_rot

    bm_sh_wood = bmesh.new()
    bmesh.ops.create_cone(
        bm_sh_wood,
        cap_ends=True,
        segments=20,
        radius1=0.285,
        radius2=0.285,
        depth=0.032,
        matrix=shield_mat,
    )
    _new_mesh_obj(scene, "Skel_ShieldWood", bm_sh_wood, mats["wood"], "forearm.L", arm_obj)

    bm_sh_rim = bmesh.new()
    bmesh.ops.create_cone(
        bm_sh_rim,
        cap_ends=True,
        segments=20,
        radius1=0.312,
        radius2=0.312,
        depth=0.026,
        matrix=shield_mat @ Matrix.Translation((0.0, 0.0, -0.004)),
    )
    bmesh.ops.create_uvsphere(
        bm_sh_rim,
        u_segments=14,
        v_segments=10,
        radius=0.092,
        matrix=shield_mat @ Matrix.Translation((0.0, 0.0, 0.022)) @ Matrix.Diagonal((1.0, 1.0, 0.55, 1.0)),
    )
    _new_mesh_obj(scene, "Skel_ShieldRim", bm_sh_rim, mats["iron"], "forearm.L", arm_obj)

    # 7. Legs, Kneecaps, Iron Greaves, Sculpted Armored Sabaton Boots
    for side_tag, sx in [("R", -1.0), ("L", 1.0)]:
        hip = Vector((sx * 0.12, 0.0, 0.92))
        knee = Vector((sx * 0.15, -0.03, 0.49))
        ankle = Vector((sx * 0.16, 0.01, 0.07))
        toe = Vector((sx * 0.17, -0.15, 0.025))

        bm_th = bmesh.new()
        _add_limb_bone(bm_th, hip, knee, 0.032, 0.044, segs=10)
        _new_mesh_obj(scene, f"Skel_Thigh_{side_tag}", bm_th, mats["bone"], f"thigh.{side_tag}", arm_obj)

        bm_sh = bmesh.new()
        _add_limb_bone(bm_sh, knee, ankle, 0.026, 0.036, segs=10)
        _new_mesh_obj(scene, f"Skel_Shin_{side_tag}", bm_sh, mats["bone"], f"shin.{side_tag}", arm_obj)

        bm_greave = bmesh.new()
        _add_ellipsoid(bm_greave, knee + Vector((0.0, -0.034, 0.0)), (0.058, 0.050, 0.060), segs=12, rings=8)
        bmesh.ops.create_cone(
            bm_greave,
            cap_ends=True,
            segments=12,
            radius1=0.048,
            radius2=0.060,
            depth=0.29,
            matrix=Matrix.Translation((sx * 0.155, -0.012, 0.27)),
        )
        _new_mesh_obj(scene, f"Skel_Greave_{side_tag}", bm_greave, mats["iron"], f"shin.{side_tag}", arm_obj)

        # Rounded medieval armored sabaton boot (no rectangular brick silhouette)
        bm_ft = bmesh.new()
        _add_ellipsoid(bm_ft, ankle + Vector((0.0, -0.04, -0.025)), (0.058, 0.095, 0.048), segs=12, rings=8)
        _add_ellipsoid(bm_ft, toe + Vector((0.0, 0.02, 0.015)), (0.048, 0.072, 0.036), segs=12, rings=8)
        _new_mesh_obj(scene, f"Skel_Boot_{side_tag}", bm_ft, mats["iron"], f"foot.{side_tag}", arm_obj)


def _create_action(arm_obj, name: str, frame_count: int, pose_fn, loop: bool = True):
    act = bpy.data.actions.new(name)
    if arm_obj.animation_data is None:
        arm_obj.animation_data_create()
    arm_obj.animation_data.action = act

    # Clear all pose transforms first
    for pb in arm_obj.pose.bones:
        pb.location = (0.0, 0.0, 0.0)
        pb.rotation_euler = (0.0, 0.0, 0.0)
        pb.scale = (1.0, 1.0, 1.0)

    n_keys = frame_count
    for i in range(n_keys + 1):
        t = i / float(n_keys)
        frame = 1 + i
        for pb in arm_obj.pose.bones:
            pb.location = (0.0, 0.0, 0.0)
            pb.rotation_euler = (0.0, 0.0, 0.0)
        pose_fn(arm_obj.pose.bones, t)
        for pb in arm_obj.pose.bones:
            pb.keyframe_insert(data_path="rotation_euler", frame=frame)
            if pb.name == "pelvis":
                pb.keyframe_insert(data_path="location", frame=frame)

    return {"action": act, "start": 1.0, "end": float(1 + n_keys), "loop": loop}


def _d(deg: float) -> float:
    return math.radians(deg)


def _pose_idle(bones, t: float):
    w = math.sin(t * math.tau)
    w2 = math.cos(t * math.tau)
    # Firmly planted boots: keep pelvis static (no vertical float or foot-skating yaw!)
    # All breathing, menacing watch, and guard poise happens cleanly from the waist up.
    bones["pelvis"].location = (0.0, 0.0, 0.0)
    bones["pelvis"].rotation_euler = (_d(2.0), 0.0, _d(-8.0))
    bones["spine"].rotation_euler = (_d(5.0 + 3.2 * w), _d(1.5 * w2), _d(8.0 + 2.5 * w2))
    bones["head"].rotation_euler = (_d(-3.0 - 2.2 * w), _d(-1.0 * w2), _d(2.0 + 9.0 * w2))

    # Sword arm held cleanly outward-forward on right flank with subtle heavy breathing sway
    bones["upper_arm.R"].rotation_euler = (_d(-14.0 + 3.5 * w), _d(14.0 + 1.5 * w2), _d(-12.0))
    bones["forearm.R"].rotation_euler = (_d(-28.0 - 4.0 * w), _d(-8.0), 0.0)
    bones["weapon.R"].rotation_euler = (_d(-16.0 + 3.0 * w2), _d(-8.0), 0.0)

    # Shield arm breathing gently on left flank
    bones["upper_arm.L"].rotation_euler = (_d(-22.0 - 2.8 * w), _d(-10.0), _d(10.0))
    bones["forearm.L"].rotation_euler = (_d(-32.0 + 3.2 * w), _d(10.0), _d(10.0))

    # Locked, planted athletic warrior stance (feet glued to the stone floor)
    bones["thigh.R"].rotation_euler = (_d(-8.0), _d(-5.0), 0.0)
    bones["shin.R"].rotation_euler = (_d(12.0), 0.0, 0.0)
    bones["foot.R"].rotation_euler = (_d(-4.0), 0.0, 0.0)
    bones["thigh.L"].rotation_euler = (_d(6.0), _d(5.0), 0.0)
    bones["shin.L"].rotation_euler = (_d(8.0), 0.0, 0.0)
    bones["foot.L"].rotation_euler = (_d(-14.0), 0.0, 0.0)


def _pose_walk(bones, t: float):
    ph = t * math.tau
    s = math.sin(ph)
    c = math.cos(ph)
    # Hips dip slightly at wide stride contact (abs(s)=1) and peak at passing mid-stance (s=0)
    # so the planted foot stays firmly grounded instead of levitating!
    bob = -0.042 * abs(s)

    bones["pelvis"].location = (0.0, 0.0, bob)
    bones["pelvis"].rotation_euler = (_d(5.0), _d(3.0 * s), _d(10.0 * s))
    bones["spine"].rotation_euler = (_d(10.0 + 2.5 * abs(c)), _d(-3.0 * s), _d(-14.0 * s))
    bones["head"].rotation_euler = (_d(-8.0), 0.0, _d(6.0 * s))

    # Right leg
    r_hip = -34.0 * s
    r_knee = max(0.0, 52.0 * math.sin(ph - 0.65)) + 6.0
    bones["thigh.R"].rotation_euler = (_d(r_hip), 0.0, 0.0)
    bones["shin.R"].rotation_euler = (_d(r_knee), 0.0, 0.0)
    bones["foot.R"].rotation_euler = (_d(-0.35 * r_hip - 0.25 * r_knee), 0.0, 0.0)

    # Left leg (opposite phase)
    l_hip = 34.0 * s
    l_knee = max(0.0, 52.0 * math.sin(ph + math.pi - 0.65)) + 6.0
    bones["thigh.L"].rotation_euler = (_d(l_hip), 0.0, 0.0)
    bones["shin.L"].rotation_euler = (_d(l_knee), 0.0, 0.0)
    bones["foot.L"].rotation_euler = (_d(-0.35 * l_hip - 0.25 * l_knee), 0.0, 0.0)

    # Counter-swinging arms (sword & shield stay cleanly separated while marching)
    bones["upper_arm.R"].rotation_euler = (_d(-10.0 + 22.0 * s), _d(14.0), _d(-10.0))
    bones["forearm.R"].rotation_euler = (_d(-24.0 + 10.0 * c), _d(-6.0), 0.0)
    bones["weapon.R"].rotation_euler = (_d(-12.0 + 6.0 * s), _d(-6.0), 0.0)

    bones["upper_arm.L"].rotation_euler = (_d(-20.0 - 18.0 * s), _d(-8.0), _d(8.0))
    bones["forearm.L"].rotation_euler = (_d(-32.0 - 8.0 * c), _d(8.0), _d(10.0))


def _pose_attack1(bones, t: float):
    # 0.0..0.34: dramatic wind-up raising broadsword high & twisting right
    # 0.34..0.62: explosive diagonal slash forward & across left
    # 0.62..1.00: weighty follow-through & recovery to combat guard
    if t < 0.34:
        u = t / 0.34
        e = u * u * (3.0 - 2.0 * u)
        twist = -46.0 * e
        lean = -12.0 * e
        arm_x = -22.0 - 118.0 * e
        arm_y = -10.0 - 26.0 * e
        fore_x = -38.0 - 18.0 * e
        wpn_x = 10.0 - 28.0 * e
        sh_x = -28.0 + 18.0 * e
        step_l = -14.0 * e
    elif t < 0.62:
        u = (t - 0.34) / 0.28
        e = 1.0 - (1.0 - u) ** 3  # snappy strike acceleration
        twist = -46.0 + 96.0 * e
        lean = -12.0 + 34.0 * e
        arm_x = -140.0 + 148.0 * e
        arm_y = -36.0 + 62.0 * e
        fore_x = -56.0 + 44.0 * e
        wpn_x = -18.0 + 66.0 * e
        sh_x = -10.0 - 38.0 * e
        step_l = -14.0 + 34.0 * e
    else:
        u = (t - 0.62) / 0.38
        e = u * u * (3.0 - 2.0 * u)
        twist = 50.0 * (1.0 - e)
        lean = 22.0 * (1.0 - e) + 6.0 * e
        arm_x = 8.0 * (1.0 - e) - 22.0 * e
        arm_y = 26.0 * (1.0 - e) - 10.0 * e
        fore_x = -12.0 * (1.0 - e) - 38.0 * e
        wpn_x = 48.0 * (1.0 - e) + 10.0 * e
        sh_x = -48.0 * (1.0 - e) - 28.0 * e
        step_l = 20.0 * (1.0 - e)

    bones["pelvis"].location = (0.0, -0.05 * math.sin(t * math.pi), -0.04 * math.sin(t * math.pi))
    bones["pelvis"].rotation_euler = (_d(4.0 + lean * 0.25), 0.0, _d(twist * 0.4))
    bones["spine"].rotation_euler = (_d(lean), 0.0, _d(twist * 0.65))
    bones["head"].rotation_euler = (_d(-lean * 0.4), 0.0, _d(-twist * 0.45))

    bones["upper_arm.R"].rotation_euler = (_d(arm_x), _d(arm_y), _d(14.0))
    bones["forearm.R"].rotation_euler = (_d(fore_x), 0.0, 0.0)
    bones["weapon.R"].rotation_euler = (_d(wpn_x), 0.0, 0.0)

    bones["upper_arm.L"].rotation_euler = (_d(sh_x), _d(18.0), _d(-18.0))
    bones["forearm.L"].rotation_euler = (_d(-44.0), _d(16.0), _d(20.0))

    bones["thigh.L"].rotation_euler = (_d(-step_l), _d(5.0), 0.0)
    bones["shin.L"].rotation_euler = (_d(max(6.0, step_l * 1.4)), 0.0, 0.0)
    bones["thigh.R"].rotation_euler = (_d(step_l * 0.7), _d(-5.0), 0.0)
    bones["shin.R"].rotation_euler = (_d(12.0), 0.0, 0.0)


def _pose_cast(bones, t: float):
    # 0.0..0.50: gather dark arcane energy (arms spread & lifted, head tilted back)
    # 0.50..0.75: thrust both arms forward casting fireball/frostbolt
    # 0.75..1.00: settle back to stance
    if t < 0.50:
        u = t / 0.50
        e = u * u * (3.0 - 2.0 * u)
        lean = -16.0 * e
        arm_x = -24.0 - 96.0 * e
        sh_x = -28.0 - 82.0 * e
        spread = 28.0 * e
    elif t < 0.75:
        u = (t - 0.50) / 0.25
        e = 1.0 - (1.0 - u) ** 3
        lean = -16.0 + 36.0 * e
        arm_x = -120.0 + 50.0 * e
        sh_x = -110.0 + 35.0 * e
        spread = 28.0 * (1.0 - e)
    else:
        u = (t - 0.75) / 0.25
        e = u * u * (3.0 - 2.0 * u)
        lean = 20.0 * (1.0 - e) + 6.0 * e
        arm_x = -70.0 * (1.0 - e) - 22.0 * e
        sh_x = -75.0 * (1.0 - e) - 28.0 * e
        spread = 0.0

    bones["pelvis"].location = (0.0, 0.0, -0.015 * math.sin(t * math.pi))
    bones["spine"].rotation_euler = (_d(lean), 0.0, 0.0)
    bones["head"].rotation_euler = (_d(lean * 0.6), 0.0, 0.0)

    bones["upper_arm.R"].rotation_euler = (_d(arm_x), _d(-12.0 - spread), _d(12.0))
    bones["forearm.R"].rotation_euler = (_d(-24.0), 0.0, 0.0)
    bones["weapon.R"].rotation_euler = (_d(25.0), 0.0, 0.0)

    bones["upper_arm.L"].rotation_euler = (_d(sh_x), _d(12.0 + spread), _d(-12.0))
    bones["forearm.L"].rotation_euler = (_d(-26.0), _d(10.0), _d(12.0))

    bones["thigh.R"].rotation_euler = (_d(-10.0), _d(-5.0), 0.0)
    bones["shin.R"].rotation_euler = (_d(14.0), 0.0, 0.0)
    bones["thigh.L"].rotation_euler = (_d(8.0), _d(5.0), 0.0)
    bones["shin.L"].rotation_euler = (_d(10.0), 0.0, 0.0)


def _pose_death(bones, t: float):
    # 0.0..0.35: stagger back clutching torso, knees buckle
    # 0.35..0.85: topple backward onto the ground
    # 0.85..1.00: settle flat as a fallen skeleton corpse
    if t < 0.35:
        u = t / 0.35
        e = u * u * (3.0 - 2.0 * u)
        drop_z = -0.22 * e
        pelvis_x = -22.0 * e
        spine_x = -18.0 * e
        knee = 10.0 + 55.0 * e
        arm_r = -20.0 - 45.0 * e
        arm_l = -25.0 - 40.0 * e
    else:
        u = min(1.0, (t - 0.35) / 0.55)
        e = 1.0 - (1.0 - u) ** 2
        drop_z = -0.22 - 0.62 * e
        pelvis_x = -22.0 - 66.0 * e
        spine_x = -18.0 + 14.0 * e
        knee = 65.0 * (1.0 - 0.72 * e)
        arm_r = -65.0 + 45.0 * e
        arm_l = -65.0 + 50.0 * e

    bones["pelvis"].location = (0.0, 0.38 * t, drop_z)
    bones["pelvis"].rotation_euler = (_d(pelvis_x), _d(12.0 * t), _d(18.0 * t))
    bones["spine"].rotation_euler = (_d(spine_x), _d(-8.0 * t), 0.0)
    bones["head"].rotation_euler = (_d(-18.0 * t), _d(22.0 * t), _d(-16.0 * t))

    bones["upper_arm.R"].rotation_euler = (_d(arm_r), _d(-38.0 * t), _d(24.0 * t))
    bones["forearm.R"].rotation_euler = (_d(-18.0), 0.0, 0.0)
    bones["weapon.R"].rotation_euler = (_d(35.0 * t), _d(25.0 * t), 0.0)

    bones["upper_arm.L"].rotation_euler = (_d(arm_l), _d(42.0 * t), _d(-24.0 * t))
    bones["forearm.L"].rotation_euler = (_d(-22.0), _d(12.0), _d(15.0))

    bones["thigh.R"].rotation_euler = (_d(-18.0 * t), _d(-10.0 * t), 0.0)
    bones["shin.R"].rotation_euler = (_d(knee), 0.0, 0.0)
    bones["thigh.L"].rotation_euler = (_d(-10.0 * t), _d(14.0 * t), 0.0)
    bones["shin.L"].rotation_euler = (_d(knee * 0.85), 0.0, 0.0)


def build_character(scene):
    root = bpy.data.objects.new("SkeletonTurntableRoot", None)
    scene.collection.objects.link(root)

    mats = _build_materials()
    arm_obj = _build_armature(scene, root)
    _build_geometry(scene, arm_obj, mats)

    actions = {
        "idle": _create_action(arm_obj, "Skel_Idle", 56, _pose_idle, loop=True),
        "walk": _create_action(arm_obj, "Skel_Walk", 24, _pose_walk, loop=True),
        "attack1": _create_action(arm_obj, "Skel_Attack1", 24, _pose_attack1, loop=False),
        "cast": _create_action(arm_obj, "Skel_Cast", 24, _pose_cast, loop=False),
        "death": _create_action(arm_obj, "Skel_Death", 24, _pose_death, loop=False),
    }
    return {"root": root, "armature": arm_obj, "actions": actions}
