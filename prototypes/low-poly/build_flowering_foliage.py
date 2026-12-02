# SPDX-License-Identifier: MPL-2.0
"""Author Shard Causeway's grove and flower meshes in Blender, in Z-up meters.

blender --background --factory-startup --python build_flowering_foliage.py
The native arena builder places these shared meshes without changing navigation.
"""

import math
from pathlib import Path
import random

import bmesh
import bpy
from mathutils import Vector
from mathutils.geometry import intersect_ray_tri


OUTPUT = Path(__file__).with_name("flowering-foliage.glb")
TREE_LIBRARY = Path(__file__).resolve().parents[2] / "art/verdant-confluence/library"
ROSE = tuple(map(Vector, ((.29, .016, .065), (.84, .065, .22), (1.0, .33, .53))))
JADE = tuple(map(Vector, ((.024, .083, .009), (.078, .27, .021), (.29, .47, .040))))
GOLD = tuple(map(Vector, ((.037, .091, .009), (.18, .30, .015), (.45, .57, .047))))
PETAL = Vector((1.0, .59, .73))
IVORY = Vector((.96, .90, .76))
POLLEN = Vector((.97, .49, .07))


def ellipsoid_template(subdivisions):
    sphere = bmesh.new()
    bmesh.ops.create_icosphere(sphere, subdivisions=subdivisions, radius=1)
    sphere.verts.index_update()
    points = [v.co.copy() for v in sphere.verts]
    faces = [tuple(v.index for v in face.verts) for face in sphere.faces]
    sphere.free()
    return points, faces


class Foliage:
    def __init__(self, seed, palette=ROSE):
        self.rng = random.Random(seed)
        self.palette = palette
        self.points = []
        self.colors = []
        self.faces = []
        self.shell_faces = []

    def add(self, points, colors, faces, smooth=False):
        offset = len(self.points)
        self.points.extend(points)
        self.colors.extend(colors)
        self.faces.extend(tuple(offset + i for i in face) for face in faces)
        self.shell_faces.extend([smooth] * len(faces))

    def bloom(self, center, direction, size, petal, pollen, split=True):
        side = direction.cross(Vector((1, 0, 0))).normalized()
        tangent = direction.cross(side)
        phase = self.rng.uniform(0, math.tau)
        # Paired tips give each cupped petal the sakura's split silhouette.
        if split:
            shape = ((.04, .01, .0), (.57, -.29, .17), (.98, -.20, .18), (.84, 0, .13),
                     (.98, .20, .18), (.57, .29, .17), (.54, 0, .10))
            faces = [(i, (i + 1) % 6, 6) for i in range(6)]
        else:
            shape = ((.04, 0, 0), (.58, -.26, .15), (.99, 0, .20), (.58, .26, .15))
            faces = [(0, 1, 2), (0, 2, 3)]
        for j in range(5):
            angle = phase + j * math.tau / 5
            ray = side * math.cos(angle) + tangent * math.sin(angle)
            cross = direction.cross(ray)
            points = [center + size * (ray * x + cross * y + direction * z)
                      for x, y, z in shape]
            base = petal * self.rng.uniform(.61, .79)
            shades = [base, petal, petal, petal, petal, petal, base] if split else [base, petal, petal, petal]
            self.add(points, shades, faces, smooth=True)
        disk = [center + size * (direction * .16 + .18 * (side * math.cos(j * math.tau / 6)
                                                         + tangent * math.sin(j * math.tau / 6)))
                for j in range(6)]
        self.add(disk, [pollen] * 6, [tuple(range(6))])

    def cluster(self, center, radii, template, fringe, accents):
        shape, faces = template
        shadow, mid, light = self.palette
        phase = self.rng.uniform(0, math.tau)
        tint = self.rng.uniform(.78, 1.05)

        def surface(normal):
            ripple = 1.0 + .10 * math.sin(normal.x * 8.2 + phase) * math.cos(normal.y * 7 + normal.z * 3)
            return center + Vector(tuple(normal[k] * radii[k] * ripple for k in range(3)))

        colors = []
        for normal in shape:
            lit = .5 + normal.z * .5
            color = shadow.lerp(mid, min(1, lit * 1.75)).lerp(light, max(0, lit - .4) * 1.35)
            speckle = .94 + .09 * math.sin(17 * normal.x + 11 * normal.z + phase)
            colors.append(color * tint * speckle)
        shell = [surface(n) for n in shape]
        self.add(shell, colors, faces, smooth=True)

        def shell_point(angle, height):
            radius = math.sqrt(1 - height * height)
            normal = Vector((math.cos(angle) * radius, math.sin(angle) * radius, height))
            ray = Vector(tuple(normal[k] * radii[k] for k in range(3))).normalized()
            for a, b, c in faces:
                point = intersect_ray_tri(shell[a], shell[b], shell[c], ray, center, True)
                if point is not None and (point - center).dot(ray) > 0:
                    return point, normal
            return surface(normal), normal

        fringe_points, fringe_faces = fringe
        for j in range(2):
            point, normal = shell_point(phase + j * 2.4 + 1.1, .36 + j * .38)
            root = point - normal * .075
            radius = self.rng.uniform(.30, .52)
            pieces = [root + Vector((v.x, v.y, .72 * v.z)) * radius for v in fringe_points]
            shades = [mid.lerp(light, .37 + .35 * n.z) for n in fringe_points]
            self.add(pieces, shades, fringe_faces, smooth=True)
        for j in range(accents):
            azimuth = j * 2.39996 + phase
            height = .41 + (j + .4) / accents * .53
            point, normal = shell_point(azimuth, height)
            self.bloom(point + normal * .02, normal, self.rng.uniform(.23, .43),
                       PETAL.lerp(light, self.rng.random()), light)

    def finish(self, name, material):
        mesh = bpy.data.meshes.new(name)
        mesh.from_pydata(self.points, [], self.faces)
        mesh.update()
        colors = mesh.color_attributes.new(name="Bloom color", type="BYTE_COLOR", domain="POINT")
        for item, rgb in zip(colors.data, self.colors):
            item.color = (*rgb, 1)
        for face, smooth in zip(mesh.polygons, self.shell_faces):
            face.use_smooth = smooth
        mesh.materials.append(material)
        obj = bpy.data.objects.new(name, mesh)
        bpy.context.collection.objects.link(obj)


def canopy(name, variant, palette, template, fringe, material):
    # Follow the branch tips in nature._broadleaf so the crowns fit the trunks.
    flowers = Foliage(631 + variant, palette)
    height = (11.6, 10.3)[variant]
    bend_x, bend_y = ((.9, .3), (1.8, -.5))[variant]
    blossoms = palette is ROSE
    for j in range(7):
        phase = j * 2.39996 + variant * 1.7
        reach = (2.65, 2.7)[variant] * (1 + .12 * math.sin(j * 2))
        center = Vector((math.cos(phase) * reach + bend_x * .5, math.sin(phase) * reach,
                         height * (.63 + .055 * (j % 3)) + .58))
        flowers.cluster(center, (1.52, 1.33, .91), template, fringe, 3 if blossoms else 0)
        for k in range(3):
            angle = phase + k * 2.15
            offset = Vector((math.cos(angle) * 1.06, math.sin(angle) * .96, .38 if k == 1 else -.08))
            flowers.cluster(center + offset, (1.02, .91, .64), template if blossoms else fringe,
                            fringe, 1 if blossoms else 0)
    center = Vector((bend_x * .8, bend_y, height - 1.35))
    flowers.cluster(center, (1.86, 1.54, 1.12), template, fringe, 5 if blossoms else 0)
    flowers.cluster(center + Vector((-.96, .72, -.22)), (1.14, 1.08, .76), template, fringe, 3 if blossoms else 0)
    flowers.finish(name, material)


def ground_flowers(material):
    flowers = Foliage(117)
    leaf, leaf_tip = Vector((.065, .21, .023)), Vector((.21, .36, .055))
    for j in range(17):
        angle = j * 2.39996
        direction = Vector((math.cos(angle), math.sin(angle), 0))
        side = Vector((-direction.y, direction.x, 0))
        radius = .19 + .13 * (j % 6)
        height = .23 + (j % 4) * .085
        root = direction * radius
        center = root + Vector((0, 0, height))
        for sign in (-1, 1):
            stem = root + Vector((0, 0, .04))
            joint = stem + side * (.10 * sign) + Vector((0, 0, .15))
            tip = joint + side * (.14 * sign) - Vector((0, 0, .04))
            flowers.add([stem, joint - direction * .05, tip, joint + direction * .06],
                        [leaf, leaf, leaf_tip, leaf], [(0, 1, 2), (0, 2, 3)])
        flowers.add([root, center - side * .015, center + side * .015], [leaf] * 3, [(0, 1, 2)])
        normal = Vector((direction.x * .28, direction.y * .28, 1)).normalized()
        color = PETAL if j % 5 == 0 else IVORY
        flowers.bloom(center, normal, flowers.rng.uniform(.065, .155), color, POLLEN, split=False)
    flowers.finish("wildflowers", material)


def trunk(name, variant):
    # Keep only the original native tree kit's branch and root geometry.
    source = ("tree_jade_canopy.glb", "tree_windswept_oak.glb")[variant]
    bpy.ops.import_scene.gltf(filepath=str(TREE_LIBRARY / source))
    obj, = [item for item in bpy.context.selected_objects if item.type == "MESH"]
    parent = obj.parent
    obj.parent = None
    bpy.data.objects.remove(parent, do_unlink=True)
    geo = bmesh.new()
    geo.from_mesh(obj.data)
    wood = next(i for i, material in enumerate(obj.data.materials) if material.name.startswith("VC / warm heartwood"))
    bmesh.ops.delete(geo, geom=[face for face in geo.faces if face.material_index != wood], context="FACES")
    for face in geo.faces:
        face.material_index = 0
    geo.to_mesh(obj.data)
    geo.free()
    material = obj.data.materials[wood]
    obj.data.materials.clear()
    obj.data.materials.append(material)
    material.node_tree.nodes.get("Principled BSDF").inputs["Base Color"].default_value = (.115, .059, .031, 1)
    obj.name = name
    obj.data.name = name


def main():
    bpy.ops.object.select_all(action="SELECT")
    bpy.ops.object.delete()
    material = bpy.data.materials.new("Shard / foliage colors")
    material.use_nodes = True
    bsdf = material.node_tree.nodes.get("Principled BSDF")
    bsdf.inputs["Base Color"].default_value = (1, 1, 1, 1)
    bsdf.inputs["Roughness"].default_value = .86
    material.use_backface_culling = False
    template = ellipsoid_template(2)
    fringe = ellipsoid_template(1)
    for variant, name in enumerate(("broad", "windswept")):
        canopy(f"rose-{name}", variant, ROSE, template, fringe, material)
        canopy(f"green-{name}", variant, (JADE, GOLD)[variant], template, fringe, material)
        trunk(f"wood-{name}", variant)
    ground_flowers(material)
    bpy.ops.export_scene.gltf(filepath=str(OUTPUT), export_format="GLB", export_vertex_color="ACTIVE")


if __name__ == "__main__":
    main()
