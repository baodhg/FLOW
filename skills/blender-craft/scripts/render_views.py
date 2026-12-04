import argparse
import sys

import bpy
from mathutils import Vector

VIEWS = {
    'front': (0.0, -1.0, 0.35),
    'back': (0.0, 1.0, 0.35),
    'side': (1.0, 0.15, 0.3),
    'top': (0.0, -0.05, 1.0),
    'iso': (0.9, -0.9, 0.55),
}


def parse():
    argv = sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else []
    parser = argparse.ArgumentParser(prog='render_views.py')
    parser.add_argument('blend')
    parser.add_argument('target', help='object name, or * for every mesh')
    parser.add_argument('prefix', help='output path prefix; writes <prefix>-<view>.png')
    parser.add_argument('--views', default=','.join(VIEWS))
    parser.add_argument('--size', type=int, default=900)
    parser.add_argument('--engine', choices=['workbench', 'eevee'], default='workbench')
    return parser.parse_args(argv)


def bounds(objects):
    corners = [ob.matrix_world @ Vector(c) for ob in objects for c in ob.bound_box]
    lo = Vector([min(c[i] for c in corners) for i in range(3)])
    hi = Vector([max(c[i] for c in corners) for i in range(3)])
    return lo, hi


def triangles(objects):
    return sum(len(p.vertices) - 2 for ob in objects for p in ob.data.polygons)


def setup_scene(scene, size, engine):
    scene.render.resolution_x = size
    scene.render.resolution_y = round(size * 0.85)
    scene.view_settings.view_transform = 'Standard'
    world = bpy.data.worlds.new('render_views')
    world.color = (0.12, 0.12, 0.14)
    scene.world = world
    if engine == 'workbench':
        scene.render.engine = 'BLENDER_WORKBENCH'
        scene.display.shading.light = 'STUDIO'
        scene.display.shading.color_type = 'MATERIAL'
        scene.display.shading.show_cavity = True
    else:
        scene.render.engine = 'BLENDER_EEVEE_NEXT' if 'BLENDER_EEVEE_NEXT' in {e.identifier for e in bpy.types.RenderSettings.bl_rna.properties['engine'].enum_items} else 'BLENDER_EEVEE'


def main():
    args = parse()
    bpy.ops.wm.open_mainfile(filepath=args.blend)
    scene = bpy.context.scene
    if args.target == '*':
        targets = [ob for ob in scene.objects if ob.type == 'MESH']
    else:
        if args.target not in bpy.data.objects:
            raise SystemExit('no object named {!r} in {}'.format(args.target, args.blend))
        targets = [bpy.data.objects[args.target]]
    for ob in scene.objects:
        ob.hide_render = ob not in targets
    lo, hi = bounds(targets)
    size = hi - lo
    centre = (lo + hi) / 2
    print('SIZE', round(size.x, 3), round(size.y, 3), round(size.z, 3), 'tris', triangles(targets))
    setup_scene(scene, args.size, args.engine)
    camera_data = bpy.data.cameras.new('render_views')
    camera_data.lens = 50
    camera = bpy.data.objects.new('render_views', camera_data)
    scene.collection.objects.link(camera)
    scene.camera = camera
    radius = max(size) * 2.1
    for name in args.views.split(','):
        direction = Vector(VIEWS[name]).normalized()
        camera.location = centre + direction * radius
        camera.rotation_euler = (centre - camera.location).to_track_quat('-Z', 'Y').to_euler()
        scene.render.filepath = '{}-{}.png'.format(args.prefix, name)
        bpy.ops.render.render(write_still=True)
        print('RENDERED', name, scene.render.filepath)


main()
