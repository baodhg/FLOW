import sys

import bpy

args = sys.argv[sys.argv.index('--') + 1:]
modeling, out, mode = args
sys.path.insert(0, modeling)

import kit
import solid
from palette import Palette

for ob in list(bpy.data.objects):
    bpy.data.objects.remove(ob)

palette = Palette(['body', 'metal', 'trim'], ['glow'])
collection = bpy.data.collections.new('kit')
bpy.context.scene.collection.children.link(collection)


def material(name):
    mat = bpy.data.materials.new(name)
    if hasattr(mat, 'use_nodes'):
        mat.use_nodes = True
    return mat


surface = material('surface')
glow = material('glow')

crate = kit.HeroPart('crate', palette)
solid.rbox(crate, (0, 0, 0.3), (0.6, 0.6, 0.6), 'body', radius=0.02, segments=2)
ring = lambda z: [(0.8, -0.2, z), (1.2, -0.2, z), (1.2, 0.2, z), (0.8, 0.2, z)]
crate.loft([ring(0.0), ring(0.3)], lambda r, c: 'metal', levels=0, cut_row='trim', cutters=[{'center': (1.0, 0.0, 0.3), 'size': (0.1, 0.6, 0.1), 'radius': 0.01}])
solid.rbox(crate, (0, 0, 0.62), (0.3, 0.05, 0.04), 'glow')

road = kit.HeroPart('road', palette)
solid.rbox(road, (3, 0, -0.1), (1.0, 1.0, 0.2), 'body')

built = {
    'crate': kit.finish_hero(crate, collection, [surface, glow]),
    'road': kit.finish_hero(road, collection, [surface, glow]),
}
mesh = built['crate'].data
uv = mesh.uv_layers['palette']
found = set()
for poly in mesh.polygons:
    v = uv.data[poly.loop_indices[0]].uv[1]
    for row in palette.surface + palette.glow:
        if abs(palette.v(row) - v) < 1e-3:
            found.add(row)
print('ROWS', ','.join(sorted(found)))

ground_for = None if mode == 'ground' else (lambda name: name != 'road')
kit.bake_isolated(bpy.context.scene, collection, built, surface, 'kit-lightmap', 0.6, ground_for=ground_for, size=128, samples=16)
if mode == 'preview':
    preview = bpy.data.images['kit-lightmap-preview']
    print('PREVIEW', preview.size[0], preview.size[1], 'kit-lightmap' in bpy.data.images)
    raise SystemExit(0)
image = bpy.data.images['kit-lightmap']
width, height = image.size
pixels = list(image.pixels)
road_mesh = built['road'].data
light = road_mesh.uv_layers['lightmap']
values = []
for poly in road_mesh.polygons:
    if poly.normal.z > 0.9:
        u = sum(light.data[i].uv[0] for i in poly.loop_indices) / len(poly.loop_indices)
        v = sum(light.data[i].uv[1] for i in poly.loop_indices) / len(poly.loop_indices)
        x = min(width - 1, int(u * width))
        y = min(height - 1, int(v * height))
        values.append(pixels[(y * width + x) * 4])
print('ROAD_TOP', round(sum(values) / len(values), 3))
bpy.ops.export_scene.gltf(filepath=out, export_format='GLB')
print('EXPORTED', out)
