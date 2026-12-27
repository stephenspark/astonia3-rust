"""
Shared procedural dark-fantasy 3D modeling, PBR material, vertex-patina baking,
bone-to-skin conversion, and glTF 2.0 export helpers for Astonia 3 Blender kits.
"""

import math
import os
import bpy
import bmesh
from mathutils import Euler, Matrix, Vector


def d(deg: float) -> float:
    return math.radians(deg)


def set_smooth(obj):
    if obj.type != "MESH":
        return
    for poly in obj.data.polygons:
        poly.use_smooth = True


TEX_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "textures"))


def _load_tex_image(tex_name: str):
    path = os.path.join(TEX_DIR, tex_name)
    if not os.path.isfile(path):
        return None
    img = bpy.data.images.get(tex_name)
    if img is None:
        img = bpy.data.images.load(path, check_existing=True)
        img.name = tex_name
    return img


def project_box_uvs(obj, uv_scale: float = 1.6):
    """Assign clean non-stretched cubic/triplanar UVs to every loop of a mesh."""
    if obj.type != "MESH":
        return
    mesh = obj.data
    uv_layer = mesh.uv_layers.active or mesh.uv_layers.new(name="UVMap")
    mesh.uv_layers.active = uv_layer
    for poly in mesh.polygons:
        n = poly.normal
        ax, ay, az = abs(n.x), abs(n.y), abs(n.z)
        for li in poly.loop_indices:
            co = mesh.vertices[mesh.loops[li].vertex_index].co
            if az >= ax and az >= ay:
                u, v = co.x * uv_scale, co.y * uv_scale
            elif ax >= ay:
                u, v = co.y * uv_scale, co.z * uv_scale
            else:
                u, v = co.x * uv_scale, co.z * uv_scale
            uv_layer.data[li].uv = (u, v)


def make_mat(
    name: str,
    base_color,
    dark_color=None,
    metallic: float = 0.0,
    roughness: float = 0.62,
    emission_color=None,
    emission_strength: float = 0.0,
    alpha: float = 1.0,
    dye_channel: int = 0,
    tex_name: str = None,
):
    """Create a glTF-ready PBR material storing dark/base patina palette as custom props.
    Supports optional PBR albedo image texture (`tex_name` in `tools/blender/textures/`) and
    live Astonia `_dye1`/`_dye2`/`_dye3` channels with grayscale patina so dyes never muddy.
    """
    if dye_channel in (1, 2, 3) and f"_dye{dye_channel}" not in name.lower():
        name = f"{name}_dye{dye_channel}"
    mat = bpy.data.materials.new(name)
    nt = mat.node_tree
    nt.nodes.clear()

    out = nt.nodes.new("ShaderNodeOutputMaterial")
    bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
    bsdf.inputs["Metallic"].default_value = metallic
    bsdf.inputs["Roughness"].default_value = roughness
    if "Alpha" in bsdf.inputs:
        bsdf.inputs["Alpha"].default_value = alpha
    nt.links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])

    if dark_color is None:
        dark_color = tuple(c * 0.42 for c in base_color)

    img = _load_tex_image(tex_name) if tex_name else None
    if dye_channel in (1, 2, 3):
        mat["astonia_base"] = [1.0, 1.0, 1.0]
        mat["astonia_dark"] = [0.56, 0.56, 0.56]
    elif img is not None:
        # Image texture already carries rich detail; keep vertex patina gentle
        mat["astonia_base"] = list(base_color)
        mat["astonia_dark"] = [c * 0.64 for c in base_color]
    else:
        mat["astonia_base"] = list(base_color)
        mat["astonia_dark"] = list(dark_color)
    mat["astonia_emissive"] = 1 if (emission_color is not None and emission_strength > 0.0) else 0
    mat["astonia_dye_channel"] = dye_channel

    if emission_color is not None and emission_strength > 0.0:
        bsdf.inputs["Base Color"].default_value = (*base_color, alpha)
        if "Emission Color" in bsdf.inputs:
            bsdf.inputs["Emission Color"].default_value = (*emission_color, 1.0)
            bsdf.inputs["Emission Strength"].default_value = emission_strength
    elif img is not None:
        tex_node = nt.nodes.new("ShaderNodeTexImage")
        tex_node.image = img
        if dye_channel in (1, 2, 3):
            # Multiply texture * default base_color so glTF exports baseColorTexture + baseColorFactor!
            mix_c = nt.nodes.new("ShaderNodeMix")
            mix_c.data_type = "RGBA"
            mix_c.blend_type = "MULTIPLY"
            mix_c.inputs["Factor"].default_value = 1.0
            mix_c.inputs[7].default_value = (*base_color, alpha)
            nt.links.new(tex_node.outputs["Color"], mix_c.inputs[6])
            nt.links.new(mix_c.outputs[2], bsdf.inputs["Base Color"])
        else:
            vcol = nt.nodes.new("ShaderNodeVertexColor")
            vcol.layer_name = "Col"
            mix_c = nt.nodes.new("ShaderNodeMix")
            mix_c.data_type = "RGBA"
            mix_c.blend_type = "MULTIPLY"
            mix_c.inputs["Factor"].default_value = 1.0
            nt.links.new(tex_node.outputs["Color"], mix_c.inputs[6])
            nt.links.new(vcol.outputs["Color"], mix_c.inputs[7])
            nt.links.new(mix_c.outputs[2], bsdf.inputs["Base Color"])
        # Wire bump map for Blender EEVEE/Cycles isometric renders (ignored cleanly by glTF)
        bump = nt.nodes.new("ShaderNodeBump")
        bump.inputs["Strength"].default_value = 0.45
        bump.inputs["Distance"].default_value = 0.03
        nt.links.new(tex_node.outputs["Color"], bump.inputs["Height"])
        nt.links.new(bump.outputs["Normal"], bsdf.inputs["Normal"])
    elif dye_channel in (1, 2, 3):
        vcol = nt.nodes.new("ShaderNodeVertexColor")
        vcol.layer_name = "Col"
        mix = nt.nodes.new("ShaderNodeMix")
        mix.data_type = "RGBA"
        mix.blend_type = "MULTIPLY"
        mix.inputs["Factor"].default_value = 1.0
        mix.inputs[7].default_value = (*base_color, alpha)  # Socket B
        nt.links.new(vcol.outputs["Color"], mix.inputs[6])  # Socket A
        nt.links.new(mix.outputs[2], bsdf.inputs["Base Color"])
    else:
        vcol = nt.nodes.new("ShaderNodeVertexColor")
        vcol.layer_name = "Col"
        nt.links.new(vcol.outputs["Color"], bsdf.inputs["Base Color"])
    return mat


def _hash3(x: float, y: float, z: float) -> float:
    n = math.sin(x * 12.9898 + y * 78.233 + z * 37.719) * 43758.5453
    return n - math.floor(n)


def bake_vertex_patina(obj):
    if obj.type != "MESH" or not obj.data.materials:
        return
    mat = obj.data.materials[0]
    if mat is None or mat.get("astonia_emissive", 0) == 1:
        return
    base_col = mat.get("astonia_base", [0.6, 0.6, 0.6])
    dark_col = mat.get("astonia_dark", [0.25, 0.25, 0.25])

    mesh = obj.data
    ca = mesh.color_attributes.get("Col") or mesh.color_attributes.new(
        name="Col", type="BYTE_COLOR", domain="CORNER"
    )
    mesh.color_attributes.active_color = ca

    zs = [v.co.z for v in mesh.vertices]
    z_min = min(zs) if zs else 0.0
    z_span = max((max(zs) - z_min) if zs else 1.0, 1e-3)

    for poly in mesh.polygons:
        for loop_idx in poly.loop_indices:
            v = mesh.vertices[mesh.loops[loop_idx].vertex_index]
            p = v.co
            n = v.normal
            grain = _hash3(round(p.x * 16.0, 2), round(p.y * 16.0, 2), round(p.z * 16.0, 2))
            z_grad = 0.64 + 0.36 * ((p.z - z_min) / z_span)
            hemi = 0.72 + 0.28 * max(-1.0, min(1.0, n.z))
            t = max(0.14, min(1.0, (0.56 + 0.44 * grain) * z_grad * hemi))
            ca.data[loop_idx].color = (
                dark_col[0] + (base_col[0] - dark_col[0]) * t,
                dark_col[1] + (base_col[1] - dark_col[1]) * t,
                dark_col[2] + (base_col[2] - dark_col[2]) * t,
                1.0,
            )


def new_mesh_part(scene, name: str, bm: bmesh.types.BMesh, mat, bone_name: str, arm_obj, smooth=True):
    mesh = bpy.data.meshes.new(name)
    bm.to_mesh(mesh)
    bm.free()
    obj = bpy.data.objects.new(name, mesh)
    scene.collection.objects.link(obj)
    obj.data.materials.append(mat)
    if smooth:
        set_smooth(obj)
    obj.parent = arm_obj
    obj.parent_type = "BONE"
    obj.parent_bone = bone_name
    bone = arm_obj.data.bones[bone_name]
    obj.matrix_parent_inverse = (
        arm_obj.matrix_world @ bone.matrix_local @ Matrix.Translation((0.0, bone.length, 0.0))
    ).inverted()
    return obj


def add_ellipsoid(bm, center, radii, segs=12, rings=8, rot_euler=(0.0, 0.0, 0.0)):
    mat = (
        Matrix.Translation(center)
        @ Euler(rot_euler, "XYZ").to_matrix().to_4x4()
        @ Matrix.Diagonal((*radii, 1.0))
    )
    bmesh.ops.create_uvsphere(bm, u_segments=segs, v_segments=rings, radius=1.0, matrix=mat)


def add_box(bm, center, size, rot_euler=(0.0, 0.0, 0.0)):
    mat = (
        Matrix.Translation(center)
        @ Euler(rot_euler, "XYZ").to_matrix().to_4x4()
        @ Matrix.Diagonal((*size, 1.0))
    )
    bmesh.ops.create_cube(bm, size=1.0, matrix=mat)


def add_cone(bm, center, r1, r2, depth, segs=12, rot_euler=(0.0, 0.0, 0.0)):
    mat = Matrix.Translation(center) @ Euler(rot_euler, "XYZ").to_matrix().to_4x4()
    bmesh.ops.create_cone(
        bm,
        cap_ends=True,
        cap_tris=False,
        segments=segs,
        radius1=r1,
        radius2=r2,
        depth=depth,
        matrix=mat,
    )


def add_limb(bm, p0: Vector, p1: Vector, r0: float, r1: float, segs=10):
    vec = p1 - p0
    length = vec.length
    if length < 1e-4:
        return
    quat = Vector((0.0, 0.0, 1.0)).rotation_difference(vec.normalized())
    mid = (p0 + p1) * 0.5
    mat = Matrix.Translation(mid) @ quat.to_matrix().to_4x4()
    bmesh.ops.create_cone(
        bm,
        cap_ends=True,
        cap_tris=False,
        segments=segs,
        radius1=r0,
        radius2=r1,
        depth=length,
        matrix=mat,
    )
    add_ellipsoid(bm, p0, (r0 * 1.02, r0 * 1.02, r0 * 1.02), segs=8, rings=6)
    add_ellipsoid(bm, p1, (r1 * 1.02, r1 * 1.02, r1 * 1.02), segs=8, rings=6)


def create_action(arm_obj, name: str, frame_count: int, pose_fn, root_bone: str = "pelvis", loop: bool = True):
    act = bpy.data.actions.new(name)
    if arm_obj.animation_data is None:
        arm_obj.animation_data_create()
    arm_obj.animation_data.action = act

    for i in range(frame_count + 1):
        t = i / float(frame_count)
        frame = 1 + i
        for pb in arm_obj.pose.bones:
            pb.location = (0.0, 0.0, 0.0)
            pb.rotation_euler = (0.0, 0.0, 0.0)
            pb.scale = (1.0, 1.0, 1.0)
        pose_fn(arm_obj.pose.bones, t)
        for pb in arm_obj.pose.bones:
            pb.keyframe_insert(data_path="rotation_euler", frame=frame)
            if pb.name == root_bone:
                pb.keyframe_insert(data_path="location", frame=frame)

    return {"action": act, "start": 1.0, "end": float(1 + frame_count), "loop": loop}


def export_rigged_glb(scene, arm_obj, actions: dict, out_path: str):
    """Convert bone-parented meshes to skinned ARMATURE meshes, bake vertex patina, push NLA, export GLB."""
    os.makedirs(os.path.dirname(os.path.abspath(out_path)), exist_ok=True)
    arm_obj.data.pose_position = "REST"
    bpy.context.view_layer.update()

    # Merge meshes sharing the same material+bone? No — keep crisp per-part skinning and join by material
    # after assigning vertex groups so each model has minimal draw calls (~4-7 primitives!) and tiny GLB size!
    bone_meshes = [
        o for o in list(scene.collection.objects)
        if o.type == "MESH" and o.parent == arm_obj and o.parent_type == "BONE"
    ]
    for obj in bone_meshes:
        bone_name = obj.parent_bone
        world_mat = obj.matrix_world.copy()
        arm_local = arm_obj.matrix_world.inverted() @ world_mat
        obj.parent = arm_obj
        obj.parent_type = "OBJECT"
        obj.matrix_parent_inverse = Matrix.Identity(4)
        obj.matrix_basis = Matrix.Identity(4)
        obj.data.transform(arm_local)
        obj.data.update()

        vg = obj.vertex_groups.get(bone_name) or obj.vertex_groups.new(name=bone_name)
        all_v = [v.index for v in obj.data.vertices]
        if all_v:
            vg.add(all_v, 1.0, "REPLACE")
        project_box_uvs(obj, uv_scale=2.2)
        bake_vertex_patina(obj)

    # Join all child meshes into a SINGLE skinned mesh object (multi-material primitives -> fast 1-skin glTF!)
    if len(bone_meshes) > 1:
        bpy.ops.object.select_all(action="DESELECT")
        for o in bone_meshes:
            o.select_set(True)
        bpy.context.view_layer.objects.active = bone_meshes[0]
        bpy.ops.object.join()
        merged = bpy.context.view_layer.objects.active
    elif len(bone_meshes) == 1:
        merged = bone_meshes[0]
    else:
        raise RuntimeError("No meshes found on armature")

    mod = merged.modifiers.new(name="Armature", type="ARMATURE")
    mod.object = arm_obj
    arm_obj.data.pose_position = "POSE"
    bpy.context.view_layer.update()

    # Push all actions to NLA tracks with canonical names
    if arm_obj.animation_data is None:
        arm_obj.animation_data_create()
    ad = arm_obj.animation_data
    ad.action = None
    for tr in list(ad.nla_tracks):
        ad.nla_tracks.remove(tr)
    for cname, info in actions.items():
        act = info["action"]
        act.name = cname
        tr = ad.nla_tracks.new()
        tr.name = cname
        st = tr.strips.new(cname, int(info["start"]), act)
        st.name = cname
        tr.mute = True

    bpy.ops.export_scene.gltf(
        filepath=os.path.abspath(out_path),
        export_format="GLB",
        export_yup=True,
        export_apply=False,
        export_texcoords=True,
        export_normals=True,
        export_materials="EXPORT",
        export_skins=True,
        export_animations=True,
        export_animation_mode="NLA_TRACKS",
        export_force_sampling=True,
    )
    return os.path.getsize(out_path) / 1024.0
