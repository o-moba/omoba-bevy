# SPDX-License-Identifier: MPL-2.0
"""Build Calyx Lantern for the Verdant Confluence map. Run with Blender 5.2.

blender -b -P create_calyx_lantern.py -- OUTPUT_DIRECTORY
The camera, lights and backdrop are prepared after the game asset is exported.
"""
import math
import sys
from pathlib import Path

import bpy
from mathutils import Vector


destination = Path(sys.argv[sys.argv.index("--") + 1]).resolve()
destination.mkdir(parents=True, exist_ok=True)
bpy.ops.wm.read_factory_settings(use_empty=True)
TAU = math.tau


def surface(name, color, metal=0, rough=.65, glow=0):
    mat = bpy.data.materials.new(name)
    mat.diffuse_color = (*color, 1)
    mat.use_nodes = True
    shader = mat.node_tree.nodes.get("Principled BSDF")
    shader.inputs["Base Color"].default_value = (*color, 1)
    shader.inputs["Roughness"].default_value = rough
    shader.inputs["Metallic"].default_value = metal
    if glow:
        shader.inputs["Emission Color"].default_value = (*color, 1)
        shader.inputs["Emission Strength"].default_value = glow
    return mat


slate = surface("Basalt | rain", (.10, .155, .155))
cut = surface("Basalt | cut edge", (.21, .29, .255))
bark = surface("Heartwood | smoked umber", (.12, .065, .035))
bronze = surface("Bronze | dark patina", (.28, .135, .045), .62, .44)
rim = surface("Brass | rubbed edge", (.63, .335, .103), .55, .33)
jade = surface("Enamel | spruce", (.037, .19, .135), .25, .42)
sage = surface("Enamel | salvia", (.12, .32, .195), .25, .46)
amber = surface("Lamp | honey", (1.00, .41, .055), .03, .36, .75)
pollen = surface("Lamp | lit facets", (1.00, .68, .17), .03, .37, .8)


def mesh(name, vertices, polygons, materials, indices):
    data = bpy.data.meshes.new(name)
    data.from_pydata(vertices, [], polygons)
    data.update()
    obj = bpy.data.objects.new(name, data)
    bpy.context.collection.objects.link(obj)
    for material in materials:
        data.materials.append(material)
    for face, index in zip(data.polygons, indices):
        face.material_index = index
    return obj


def lathe(name, profile, sides, materials, bevels=None, phase=0):
    """Build faceted sections; profile rows are height, radius, X, Y, phase."""
    points, faces, indices = [], [], []
    for z, radius, x, y, twist in profile:
        for side in range(sides):
            angle = TAU * side / sides + phase + twist
            points.append((x + radius * math.cos(angle), y + radius * math.sin(angle), z))
    faces.append(tuple(reversed(range(sides))))
    indices.append(0)
    for row in range(len(profile) - 1):
        for side in range(sides):
            a = row * sides + side
            b = row * sides + (side + 1) % sides
            faces.append((a, b, b + sides, a + sides))
            indices.append(bevels(row, side) if bevels else 0)
    faces.append(tuple(range((len(profile) - 1) * sides, len(profile) * sides)))
    indices.append(0)
    return mesh(name, points, faces, materials, indices)


def collar(name, heights, sides, mats, phase=0):
    return lathe(name, [(z, r, 0, 0, 0) for z, r in heights], sides, mats,
                 lambda i, j: min(i, len(mats) - 1), phase)


def spoke(angle, route, name, mats):
    """Ridged sepals. Each row encodes z, radial offset, half-width and rib depth."""
    radial = Vector((math.cos(angle), math.sin(angle), 0))
    tangent = Vector((-math.sin(angle), math.cos(angle), 0))
    points, polygons, indices = [], [], []
    for z, radius, width, ridge in route:
        base = radial * radius + Vector((0, 0, z))
        points.extend((tuple(base - tangent * width), tuple(base + radial * ridge),
                       tuple(base + tangent * width), tuple(base - radial * .025)))
    for row in range(len(route)-1):
        for column in range(4):
            a = row * 4 + column
            b = row * 4 + (column+1) % 4
            polygons.append((a, b, b+4, a+4))
            indices.append([0, 1, 2, 2][column])
    polygons.extend(((3, 2, 1, 0), tuple(range(len(points)-4, len(points)))))
    indices.extend((2, 0))
    return mesh(name, points, polygons, mats, indices)


def pin(name, a, b, radius, material, sides=6):
    delta = Vector(b) - Vector(a)
    bpy.ops.mesh.primitive_cone_add(vertices=sides, radius1=radius, radius2=radius,
                                    depth=delta.length, location=(Vector(a) + Vector(b)) * .5)
    obj = bpy.context.object
    obj.name = name
    obj.rotation_euler = delta.to_track_quat("Z", "Y").to_euler()
    obj.data.materials.append(material)
    return obj


# A broad, low foundation gives the narrow dark stem a firm silhouette at map scale.
collar("Foot / stepped basalt", [(0,.50),(.06,.59),(.20,.55),(.28,.46),(.41,.40)],
       7, [slate, cut, slate, cut], .18)
collar("Foot / clasp", [(.32,.43),(.36,.43),(.41,.408)], 7, [bronze, rim], .18)
lathe("Stem / hewn wood", [(.33,.37,0,0,0),(.52,.285,.015,0,.08),
      (1.10,.22,-.037,.035,.14),(1.55,.255,-.02,.012,.10),(1.78,.29,0,0,0)],
      8, [bark, bronze], lambda i,j: 1 if j % 4 == 0 and i == 0 else 0, .12)
for k in range(4):
    a = TAU*k/4 + .18
    spoke(a, [(.16,.445,.125,.06),(.42,.315,.135,.075),
              (.79,.247,.097,.042),(1.13,.205,.009,.018)], "Root / carved flute", [slate,cut,slate])
collar("Stem / bronze socket", [(1.49,.252),(1.54,.282),(1.64,.276),(1.69,.318)],
       8, [rim,bronze,rim], .12)
collar("Cage / lower calyx", [(1.62,.264),(1.76,.39),(1.83,.432),(1.90,.402)],
       8, [bronze,jade,rim], .12)

# An untextured, closed glowing seed remains visible from the elevated game camera.
lathe("Lamp / faceted ember", [(1.79,.09,0,0,0),(1.94,.266,0,0,.10),
      (2.21,.37,0,0,.24),(2.39,.336,0,0,.39),(2.59,.21,0,0,.48),
      (2.76,.035,0,0,.60)], 9, [amber,pollen],
      lambda i,j: int(i >= 2 and ((2*j+i) % 5 in (0,1))), .08)

for k in range(4):
    a = TAU * k / 4 + .38
    # The leaf-shaped sockets protect the glass without closing its lit silhouette.
    spoke(a, [(1.69,.314,.043,.022),(1.85,.398,.117,.044),(2.03,.431,.143,.058),
              (2.24,.439,.094,.060),(2.40,.405,.010,.029)],
          "Bowl / jade sepal", [jade,sage,bronze])
    for side in (-1,1):
        b = a + side*.2
        pin("Bowl / brass seam", (.406*math.cos(b),.406*math.sin(b),1.85),
            (.445*math.cos(a+side*.085),.445*math.sin(a+side*.085),2.10),.012,rim,5)
    # Four continuous square bronze ribs rise to the roof apex.
    path=[(1.82,.37,.032,.029),(2.12,.395,.030,.036),(2.46,.412,.030,.037),
          (2.76,.425,.028,.035),(2.97,.208,.025,.026)]
    spoke(a+math.pi/4, path, "Cage / bronze rib", [bronze,rim,bronze])

# The umbrella is vented. Deep overlaps leave small shafts of warm color underneath.
for k in range(6):
    a = TAU*k/6 + .20
    spoke(a, [(2.66,.51,.010,.018),(2.73,.452,.167,.040),
              (2.82,.36,.188,.067),(2.94,.22,.114,.055),
              (3.06,.085,.047,.027),(3.10,.025,.011,.012)],
          "Crown / folded leaf", [jade,sage,bronze])
    route=[(2.68,.507),(2.75,.466),(2.85,.402),(2.96,.264),(3.07,.110)]
    for (z1,r1),(z2,r2) in zip(route,route[1:]):
        pin("Crown / chased spine", (math.cos(a)*r1, math.sin(a)*r1,z1),
            (math.cos(a)*r2,math.sin(a)*r2,z2),.013,rim,5)
collar("Crown / bud knot", [(3.035,.081),(3.10,.093),(3.145,.063)], 8, [bronze,rim], .2)
for k in range(3):
    a = .4 + k*TAU/3
    spoke(a, [(3.09,.044,.05,.006),(3.17,.067,.04,.02),
              (3.23,.035,.028,.01),(3.29,.004,.004,.005)], "Finial / bud", [rim,bronze,jade])

# Join the parts while preserving material slots, so the game has a single mesh node.
bpy.ops.object.select_all(action="SELECT")
bpy.context.view_layer.objects.active = bpy.data.objects["Foot / stepped basalt"]
bpy.ops.object.join()
asset = bpy.context.object
asset.name = "Calyx Lantern"
asset.data.name = "Calyx Lantern | faceted geometry"
asset["asset_id"] = "calyx_lantern"
asset["role"] = "base_accent"
asset["generated_with"] = "OpenAI Codex | procedural mesh authored with Blender Python"
bpy.ops.wm.save_as_mainfile(filepath=str(destination / "calyx-lantern.blend"), compress=True)
bpy.ops.export_scene.gltf(filepath=str(destination / "calyx-lantern.glb"),
    export_format="GLB", use_selection=True, export_yup=True,
    export_extras=True, export_animations=False, export_cameras=False, export_lights=False)


def look_at(obj, target):
    obj.rotation_euler=(Vector(target)-obj.location).to_track_quat("-Z","Y").to_euler()


def light(name, location, energy, size, color):
    data=bpy.data.lights.new(name, "AREA")
    data.energy, data.shape, data.size, data.color=energy, "DISK", size, color
    lamp=bpy.data.objects.new(name,data)
    bpy.context.collection.objects.link(lamp)
    lamp.location=location
    look_at(lamp, (0,0,1.5))


scene=bpy.context.scene
backdrop=surface("Studio | dusk", (.067,.104,.105), rough=.92)
bpy.ops.mesh.primitive_plane_add(size=200, location=(0,0,-.003))
bpy.context.object.data.materials.append(backdrop)
scene.world=bpy.data.worlds.new("Studio")
scene.world.use_nodes=True
scene.world.node_tree.nodes["Background"].inputs[0].default_value=(.30,.41,.47,1)
scene.world.node_tree.nodes["Background"].inputs[1].default_value=.42
light("Key",(-3,-4,6),435,4.0,(1,.85,.64))
light("Fill",(3,-1,4),260,4.0,(.66,.84,1))
light("Rim",(.6,3,4.2),420,2.6,(.99,.7,.38))
bpy.ops.object.camera_add(location=(4.65,-6.4,4.3))
scene.camera=bpy.context.object
look_at(scene.camera,(0,0,1.60))
scene.camera.data.type="ORTHO"
scene.camera.data.ortho_scale=4.12
scene.render.engine="CYCLES"
scene.cycles.samples=20
scene.cycles.use_denoising=True
scene.render.resolution_x=760
scene.render.resolution_y=840
scene.render.resolution_percentage=100
scene.render.image_settings.file_format="PNG"
scene.render.filepath=str(destination / "calyx-lantern.png")
bpy.ops.render.render(write_still=True)
