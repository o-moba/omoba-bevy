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
ROSE = tuple(map(Vector, ((.097, .004, .022), (.42, .019, .090), (.86, .107, .29))))
JADE = tuple(map(Vector, ((.013, .037, .012), (.061, .143, .018), (.19, .35, .063))))
GOLD = tuple(map(Vector, ((.021, .046, .009), (.13, .226, .016), (.36, .47, .044))))
PETAL = Vector((1.0, .54, .70))
ROSE_PETAL = Vector((.69, .032, .16))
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
        self.smooth_faces = []

    def add(self, points, colors, faces, smooth=False):
        offset = len(self.points)
        self.points.extend(points)
        self.colors.extend(colors)
        self.faces.extend(tuple(offset + i for i in face) for face in faces)
        self.smooth_faces.extend([smooth] * len(faces))

    def bloom(self, center, direction, size, petal, pollen):
        side = direction.cross(Vector((1, 0, 0))).normalized()
        tangent = direction.cross(side)
        phase = self.rng.uniform(0, math.tau)
        shape = ((.04, 0, 0), (.58, -.26, .15), (.99, 0, .20), (.58, .26, .15))
        faces = [(0, 1, 2), (0, 2, 3)]
        for j in range(5):
            angle = phase + j * math.tau / 5
            ray = side * math.cos(angle) + tangent * math.sin(angle)
            cross = direction.cross(ray)
            points = [center + size * (ray * x + cross * y + direction * z)
                      for x, y, z in shape]
            base = petal * self.rng.uniform(.61, .79)
            self.add(points, [base, petal, petal, petal], faces, smooth=True)
        disk = [center + size * (direction * .16 + .18 * (side * math.cos(j * math.tau / 6)
                                                         + tangent * math.sin(j * math.tau / 6)))
                for j in range(6)]
        self.add(disk, [pollen] * 6, [tuple(range(6))])

    def rosette(self, center, direction, size, color):
        axis = direction.cross(Vector((1, 0, 0))).normalized()
        side = direction.cross(axis)
        phase = self.rng.uniform(0, math.tau)
        rim = []
        colors = [color * .61]
        for i in range(15):
            angle = phase + i * math.tau / 15
            radius, height = ((.53, .03), (1, .17), (.91, .11))[i % 3]
            rim.append(center + size * (radius * (math.cos(angle) * axis + math.sin(angle) * side)
                                        + height * direction))
            colors.append(color * self.rng.uniform(.81, 1.00))
        self.add([center, *rim], colors, [(0, i + 1, (i + 1) % 15 + 1) for i in range(15)], smooth=True)

    def leaf(self, root, direction, side, size, color, tip_color, *, width=.24):
        shoulder = root + direction * (size * .43)
        ridge = shoulder + Vector((0, 0, size * .07))
        tip = root + direction * size
        self.add([root, shoulder - side * (size * width), ridge, shoulder + side * (size * width), tip],
                 [color * .68, color, color.lerp(tip_color, .32), color * .86, tip_color],
                 [(0, 1, 2), (0, 2, 3), (1, 4, 2), (2, 4, 3)])

    def cluster(self, center, radii, template, flowering):
        shape, faces = template
        shadow, mid, light = self.palette
        phase = self.rng.uniform(0, math.tau)
        tint = self.rng.uniform(.70, 1.05)

        def surface(normal):
            ripple = (1 + .14 * math.sin(normal.x * 7.2 + phase) * math.cos(normal.y * 5 + normal.z * 3)
                      + .09 * math.cos(11 * normal.z + normal.y * 7 + phase))
            return center + Vector(tuple(normal[k] * radii[k] * ripple for k in range(3)))

        colors = []
        for normal in shape:
            lit = .5 + normal.z * .5
            color = shadow.lerp(mid, lit**1.7).lerp(light, max(0, lit - .66) * 1.25)
            speckle = .87 + .20 * math.sin(12 * normal.x + 7 * normal.z + phase)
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

        if flowering:
            # Petals sit in small sprays along the shoulders and across the top.
            # Alternate tighter burgundy groups with pale flowers at outward tips.
            for j in range(8):
                height = -.11 + (j + .37) / 8 * .85
                angle = phase + j * 2.39996
                point, normal = shell_point(angle, height)
                side = Vector((-math.sin(angle), math.cos(angle), 0))
                facing = (normal + side * self.rng.uniform(-.28, .28) + Vector((0, 0, .31))).normalized()
                color = ROSE_PETAL.lerp(PETAL, self.rng.uniform(.30, .89) ** 1.35)
                size = self.rng.uniform(.21, .40) * (.65 + .39 * radii[0])
                self.bloom(point + normal * .014, facing, size, color, light)
            # The compact five-petal rosettes interleave in the projected view.
            # Tight spacing on top distributes highlights instead of outlining lobes.
            for j in range(10):
                height = .38 + .59 * (j + .5) / 10
                angle = phase + (j + 1) * 2.39996 + self.rng.uniform(-.12, .12)
                point, normal = shell_point(angle, height)
                facing = (normal * .63 + Vector((0, 0, .41))).normalized()
                color = ROSE_PETAL.lerp(PETAL, self.rng.uniform(.27, 1.00))
                size = self.rng.uniform(.28, .53) * (.55 + .43 * radii[0])
                self.rosette(point + normal * .035, facing, size, color)
            return

        for j in range(7):
            angle = phase + j * 2.39996
            point, normal = shell_point(angle, .07 + j / 7 * .85)
            horizontal = Vector((-math.sin(angle), math.cos(angle), 0))
            for k in (-1, 1):
                direction = (normal + horizontal * k * .55 + Vector((0, 0, .24))).normalized()
                side = direction.cross(Vector((0, 0, 1))).normalized()
                tone = mid.lerp(light, self.rng.uniform(.17, .58))
                self.leaf(point - normal * .055, direction, side, self.rng.uniform(.24, .52), tone, light,
                          width=.34)

    def finish(self, name, material):
        mesh = bpy.data.meshes.new(name)
        mesh.from_pydata(self.points, [], self.faces)
        mesh.update()
        colors = mesh.color_attributes.new(name="Bloom color", type="BYTE_COLOR", domain="POINT")
        for item, rgb in zip(colors.data, self.colors):
            item.color = (*rgb, 1)
        for face, smooth in zip(mesh.polygons, self.smooth_faces):
            face.use_smooth = smooth
        mesh.materials.append(material)
        obj = bpy.data.objects.new(name, mesh)
        bpy.context.collection.objects.link(obj)


def canopy(name, variant, palette, template, fringe, material):
    # Follow the branch tips in nature._broadleaf so openings reveal the trunk.
    crown = Foliage(631 + variant, palette)
    height = (11.6, 10.3)[variant]
    bend_x, bend_y = ((.9, .3), (1.8, -.5))[variant]
    flowering = palette is ROSE
    for j in range(7):
        phase = j * 2.39996 + variant * 1.7
        reach = (2.69, 2.76)[variant] * (1 + .13 * math.sin(j * 2))
        center = Vector((math.cos(phase) * reach + bend_x * .5, math.sin(phase) * reach,
                         height * (.61 + .055 * (j % 3)) + .65))
        crown.cluster(center, (1.33, 1.10, .81), template, flowering)
        for k in range(3):
            angle = phase + k * 2.15
            reach = (1.04, 1.20, .94)[k]
            offset = Vector((math.cos(angle) * reach, math.sin(angle) * reach * .87, (-.30, .44, .03)[k]))
            scale = crown.rng.uniform(.76, 1.14)
            radii = (.89 * scale, .75 * scale, .51 * scale)
            crown.cluster(center + offset, radii, fringe, flowering)
    center = Vector((bend_x * .8, bend_y, height - 1.35))
    crown.cluster(center, (1.54, 1.24, .95), template, flowering)
    for dx, dy, dz in ((-.96, .72, -.31), (.79, -.62, .25), (.56, 1.04, -.15)):
        crown.cluster(center + Vector((dx, dy, dz)), (.96, .89, .57), fringe, flowering)
    crown.finish(name, material)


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
        flowers.bloom(center, normal, flowers.rng.uniform(.065, .155), color, POLLEN)
    # A loose ring of fallen petals ties the ground patch into the nearby crowns.
    for j in range(24):
        angle = j * 2.39996
        f = flowers.rng.uniform(.55, 1.0)
        axis = Vector((math.cos(angle), math.sin(angle), 0))
        side = Vector((-axis.y, axis.x, 0))
        center = axis * f + Vector((0, 0, .02))
        size = flowers.rng.uniform(.026, .055)
        color = ROSE_PETAL.lerp(PETAL, flowers.rng.uniform(.28, .95))
        flowers.leaf(center, axis, side, size, color * .75, color, width=.55)
    flowers.finish("wildflowers", material)


def undergrowth(name, material, *, fern):
    plants = Foliage(829 if fern else 439)
    shadow, green, tips = JADE if fern else GOLD
    for j in range(9 if fern else 21):
        angle = j * 2.39996
        axis = Vector((math.cos(angle), math.sin(angle), 0))
        side = Vector((-axis.y, axis.x, 0))
        offset = plants.rng.uniform(.02, .16) if fern else plants.rng.uniform(.04, .56)
        root = axis * offset
        amount = plants.rng.uniform(.60, 1.03)
        height = plants.rng.uniform(.40, .69) if fern else plants.rng.uniform(.22, .62)
        if not fern:
            direction = (axis * .47 + Vector((0, 0, .83))).normalized()
            plants.leaf(root, direction, side, height, green, tips * .81, width=.15)
            continue

        def spine(t):
            return root + axis * (amount * t) + Vector((0, 0, height * math.sin(t * 2.35)))

        for k in range(5):
            position = spine(.19 + k * .16)
            for sign in (-1, 1):
                direction = (axis * .57 + side * (.79 * sign) + Vector((0, 0, .18))).normalized()
                cross = Vector((-direction.y, direction.x, 0)).normalized()
                length = amount * (.43 - k * .063)
                plants.leaf(position, direction, cross, length, green, tips * .83, width=.27)
        for k in range(5):
            low, high = spine(k / 5), spine((k + 1) / 5)
            width = .014 * (1 - k / 6)
            plants.add([low - side * width, low + side * width, high], [shadow, green, green], [(0, 1, 2)])
    plants.finish(name, material)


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
    undergrowth("fern", material, fern=True)
    undergrowth("meadow-tuft", material, fern=False)
    bpy.ops.export_scene.gltf(filepath=str(OUTPUT), export_format="GLB", export_vertex_color="ACTIVE")


if __name__ == "__main__":
    main()
