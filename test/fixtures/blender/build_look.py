import json
import sys

import bpy

args = sys.argv[sys.argv.index('--') + 1:]
modeling, palette_file, out = args
sys.path.insert(0, modeling)

import kit
import solid
from palette import Palette

for ob in list(bpy.data.objects):
    bpy.data.objects.remove(ob)

palette = Palette.from_json(palette_file)
collection = bpy.data.collections.new('kit')
bpy.context.scene.collection.children.link(collection)
materials = kit.palette_materials(palette)
print('MATERIALS', ','.join(m.name for m in materials))

crate = kit.HeroPart('crate', palette)
solid.rbox(crate, (0, 0, 0.3), (0.6, 0.6, 0.6), 'body')
solid.rbox(crate, (0, 0, 0.65), (0.4, 0.4, 0.1), 'metal')
solid.rbox(crate, (0, 0, 0.72), (0.3, 0.05, 0.04), 'strip')
ob = kit.finish_hero(crate, collection, materials)

color = bpy.data.images['palette-color']
orm = bpy.data.images['palette-orm']
width, height = color.size
print('ATLAS', width, height, len(palette.uv_rows))


def pixel(image, row, u):
    y = min(height - 1, int(palette.v(row) * height))
    x = min(width - 1, int(u * width))
    start = (y * width + x) * 4
    return [round(c, 2) for c in image.pixels[start:start + 3]]


for row in ('body', 'metal', 'strip'):
    print('PIXEL', row, json.dumps({'left': pixel(color, row, 0.0), 'right': pixel(color, row, 0.99), 'orm': pixel(orm, row, 0.5)}))
bpy.ops.object.select_all(action='DESELECT')
ob.select_set(True)
bpy.ops.export_scene.gltf(filepath=out, export_format='GLB', use_selection=True)
print('EXPORTED', out)
