# Run by Blender (spec 59): blender --background --python this.py -- in.glb out.fbx
import sys
import bpy

source, target = sys.argv[sys.argv.index("--") + 1 :]
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=source)
bpy.ops.export_scene.fbx(
    filepath=target,
    object_types={"EMPTY", "MESH"},
    path_mode="COPY",
    embed_textures=True,
)
