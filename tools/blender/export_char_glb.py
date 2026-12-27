#!/usr/bin/env python3
"""
Astonia 3 Real-Time 3D Character GLB Exporter (Blender 5.3+).

Exports procedural Blender character builders (or external .blend/.fbx/.glb rigs)
as clean, GPU-skinning-ready glTF 2.0 binary (.glb) files under:
  assets/models/chars/<archetype>/model.glb

Usage:
  blender --background --python tools/blender/export_char_glb.py -- \
      --builder tools/blender/models/skeleton.py --archetype 8
"""

import argparse
import importlib.util
import math
import os
import sys

import bpy
import mathutils


def parse_args():
    argv = sys.argv
    if "--" in argv:
        argv = argv[argv.index("--") + 1 :]
    else:
        argv = []
    p = argparse.ArgumentParser(description="Export rigged character GLB for Astonia 3 real-time 3D renderer.")
    p.add_argument("--builder", required=True, help="Path to procedural Python character builder module.")
    p.add_argument("--archetype", type=int, required=True, help="Base Astonia archetype ID (e.g. 8).")
    p.add_argument("--out", default="", help="Output .glb path (default: assets/models/chars/<archetype>/model.glb).")
    return p.parse_args(argv)


def _hash3(x: float, y: float, z: float) -> float:
    n = math.sin(x * 12.9898 + y * 78.233 + z * 37.719) * 43758.5453
    return n - math.floor(n)


def _bake_material_and_vertex_patina(obj):
    """
    Preserve material PBR colors/metallic/roughness/emission for glTF export and bake subtle
    procedural patina + height/crevice shading into a COLOR_0 vertex color attribute so
    procedural models look rich and weathered in real-time wgpu without needing image textures.
    """
    if obj.type != "MESH" or not obj.data.materials:
        return
    mat = obj.data.materials[0]
    if mat is None or mat.node_tree is None:
        return

    nt = mat.node_tree
    bsdf = next((n for n in nt.nodes if n.type == "BSDF_PRINCIPLED"), None)
    if bsdf is None:
        return

    # Extract base_color / dark_color from procedural Mix node if present so glTF exporter writes exact factor
    base_col = tuple(bsdf.inputs["Base Color"].default_value[:3])
    dark_col = tuple(c * 0.45 for c in base_col)
    for node in nt.nodes:
        if node.type == "MIX" and getattr(node, "data_type", "") == "RGBA" and node.blend_type == "MIX":
            dark_col = tuple(node.inputs[6].default_value[:3])
            base_col = tuple(node.inputs[7].default_value[:3])
            break

    # Disconnect procedural nodes feeding Base Color/Normal so glTF exporter cleanly reads BSDF inputs
    for inp_name in ("Base Color", "Normal"):
        inp = bsdf.inputs.get(inp_name)
        if inp is not None:
            for link in list(inp.links):
                nt.links.remove(link)

    # Keep BSDF Base Color white when using vertex COLOR_0 patina (glTF multiplies baseColorFactor * COLOR_0!)
    is_emissive = "Emission Strength" in bsdf.inputs and bsdf.inputs["Emission Strength"].default_value > 0.1
    if is_emissive:
        bsdf.inputs["Base Color"].default_value = (*base_col, 1.0)
        return

    # Plug ShaderNodeVertexColor("Col") into BSDF Base Color so Blender 5.3 glTF exporter writes COLOR_0!
    vcol = nt.nodes.new("ShaderNodeVertexColor")
    vcol.layer_name = "Col"
    nt.links.new(vcol.outputs["Color"], bsdf.inputs["Base Color"])

    mesh = obj.data
    ca = mesh.color_attributes.get("Col") or mesh.color_attributes.new(
        name="Col", type="BYTE_COLOR", domain="CORNER"
    )
    mesh.color_attributes.active_color = ca

    # Compute local bounding box for subtle vertical AO gradient (darker near joints/bottom, brighter on top)
    zs = [v.co.z for v in mesh.vertices]
    z_min = min(zs) if zs else 0.0
    z_span = max((max(zs) - z_min) if zs else 1.0, 1e-3)

    for poly in mesh.polygons:
        for loop_idx in poly.loop_indices:
            v = mesh.vertices[mesh.loops[loop_idx].vertex_index]
            p = v.co
            n = v.normal
            # Subtle procedural patina noise + upward hemisphere bias
            grain = _hash3(round(p.x * 18.0, 2), round(p.y * 18.0, 2), round(p.z * 18.0, 2))
            z_grad = 0.65 + 0.35 * ((p.z - z_min) / z_span)
            hemi = 0.72 + 0.28 * max(-1.0, min(1.0, n.z))
            mix_t = max(0.15, min(1.0, (0.55 + 0.45 * grain) * z_grad * hemi))
            r = dark_col[0] + (base_col[0] - dark_col[0]) * mix_t
            g = dark_col[1] + (base_col[1] - dark_col[1]) * mix_t
            b = dark_col[2] + (base_col[2] - dark_col[2]) * mix_t
            ca.data[loop_idx].color = (r, g, b, 1.0)


def _convert_bone_parented_meshes_to_skinned(arm_obj, scene):
    """
    Convert all BONE-parented meshes under `arm_obj` into standard vertex-weighted ARMATURE
    skinned meshes so glTF 2.0 exports a clean single-skin hierarchy with JOINTS_0 + WEIGHTS_0.
    """
    # Ensure armature is in pure REST pose when baking mesh rest transforms
    arm_obj.data.pose_position = "REST"
    bpy.context.view_layer.update()

    bone_meshes = [
        o for o in list(scene.collection.objects)
        if o.type == "MESH" and o.parent == arm_obj and o.parent_type == "BONE"
    ]
    for obj in bone_meshes:
        bone_name = obj.parent_bone
        world_mat = obj.matrix_world.copy()
        arm_local_mat = arm_obj.matrix_world.inverted() @ world_mat

        # Clear bone parenting & reset object transform into armature rest space
        obj.parent = arm_obj
        obj.parent_type = "OBJECT"
        obj.matrix_parent_inverse = mathutils.Matrix.Identity(4)
        obj.matrix_basis = mathutils.Matrix.Identity(4)

        # Bake rest transform directly into mesh vertices
        obj.data.transform(arm_local_mat)
        obj.data.update()

        # Assign 100% weight to its owning bone
        vg = obj.vertex_groups.get(bone_name) or obj.vertex_groups.new(name=bone_name)
        all_verts = [v.index for v in obj.data.vertices]
        if all_verts:
            vg.add(all_verts, 1.0, "REPLACE")

        mod = obj.modifiers.new(name="Armature", type="ARMATURE")
        mod.object = arm_obj

        _bake_material_and_vertex_patina(obj)

    arm_obj.data.pose_position = "POSE"
    bpy.context.view_layer.update()


def _push_actions_to_nla(arm_obj, actions: dict):
    """Register every action on its own NLA track with canonical name so glTF exports all clips."""
    if arm_obj.animation_data is None:
        arm_obj.animation_data_create()
    ad = arm_obj.animation_data
    ad.action = None

    for tr in list(ad.nla_tracks):
        ad.nla_tracks.remove(tr)

    for canonical_name, info in actions.items():
        act = info["action"]
        act.name = canonical_name
        track = ad.nla_tracks.new()
        track.name = canonical_name
        strip = track.strips.new(canonical_name, int(info["start"]), act)
        strip.name = canonical_name
        track.mute = True


def main():
    args = parse_args()
    out_path = os.path.abspath(
        args.out or os.path.join("assets", "models", "chars", str(args.archetype), "model.glb")
    )
    os.makedirs(os.path.dirname(out_path), exist_ok=True)

    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.fps = 24

    spec = importlib.util.spec_from_file_location("astonia_char_builder", args.builder)
    if spec is None or spec.loader is None:
        raise RuntimeError(f"Could not load builder: {args.builder}")
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)

    built = mod.build_character(scene)
    arm_obj = built["armature"]
    actions = built["actions"]

    _convert_bone_parented_meshes_to_skinned(arm_obj, scene)
    _push_actions_to_nla(arm_obj, actions)

    # Remove empty turntable root if present so armature sits cleanly at world origin
    root = built.get("root")
    if root is not None and root != arm_obj:
        arm_obj.parent = None
        bpy.data.objects.remove(root, do_unlink=True)

    bpy.ops.export_scene.gltf(
        filepath=out_path,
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
    size_kb = os.path.getsize(out_path) / 1024.0
    print(f"[export_glb] DONE -> {out_path} ({size_kb:.1f} KiB, actions={list(actions.keys())})")


if __name__ == "__main__":
    main()
