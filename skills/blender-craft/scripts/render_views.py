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
    parser.add_argument('--ref-height', type=float, default=0.0, help='stand a plain figure this tall (m) beside the target for scale')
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


FIGURE = [
    ('leg_l', (-0.05, 0, 0.265), (0.075, 0.09, 0.53)),
    ('leg_r', (0.05, 0, 0.265), (0.075, 0.09, 0.53)),
    ('torso', (0, 0, 0.68), (0.2, 0.11, 0.3)),
    ('arm_l', (-0.13, 0, 0.635), (0.05, 0.06, 0.37)),
    ('arm_r', (0.13, 0, 0.635), (0.05, 0.06, 0.37)),
    ('neck', (0, 0, 0.85), (0.045, 0.045, 0.04)),
    ('head', (0, 0, 0.935), (0.08, 0.1, 0.13)),
]


def add_reference(scene, height, lo, hi):
    material = bpy.data.materials.new('render_views_ref')
    material.diffuse_color = (0.55, 0.57, 0.6, 1.0)
    origin = Vector((lo.x - 0.2 * height, (lo.y + hi.y) / 2, lo.z))
    figure = []
    for name, centre, size in FIGURE:
        bpy.ops.mesh.primitive_cube_add(size=1)
        ob = bpy.context.object
        ob.name = 'render_views_ref_' + name
        ob.scale = Vector(size) * height
        ob.location = origin + Vector(centre) * height
        ob.data.materials.append(material)
        figure.append(ob)
    bpy.context.view_layer.update()
    flo, fhi = bounds(figure)
    print('REF height', round(fhi.z - flo.z, 3), 'beside the target at x', round(origin.x, 3), 'y', round(origin.y, 3))
    return figure


def report_lights(scene, lights, centre, size):
    if lights:
        print('LIGHTS', ', '.join(sorted(ob.name for ob in lights)))
        return
    data = bpy.data.lights.new('render_views_key', 'AREA')
    data.energy = 400 * max(max(size), 0.1) ** 2
    data.size = max(size) * 2
    key = bpy.data.objects.new('render_views_key', data)
    key.location = centre + Vector((1.0, -1.2, 1.6)) * max(max(size), 0.1) * 2
    key.rotation_euler = (centre - key.location).to_track_quat('-Z', 'Y').to_euler()
    scene.collection.objects.link(key)
    print('LIGHTS render_views_key (added)')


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
        if ob.type != 'LIGHT':
            ob.hide_render = ob not in targets
    lights = [ob for ob in scene.objects if ob.type == 'LIGHT' and not ob.hide_render]
    lo, hi = bounds(targets)
    size = hi - lo
    centre = (lo + hi) / 2
    print('SIZE', round(size.x, 3), round(size.y, 3), round(size.z, 3), 'tris', triangles(targets))
    setup_scene(scene, args.size, args.engine)
    if args.ref_height > 0:
        figure = add_reference(scene, args.ref_height, lo, hi)
        lo, hi = bounds(targets + figure)
        size = hi - lo
        centre = (lo + hi) / 2
    if args.engine != 'workbench':
        report_lights(scene, lights, centre, size)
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
