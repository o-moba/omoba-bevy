"""Original handheld pilot. Blender --background --python scripts/build_handheld_models.py.
GLB: grip origin, +Y shaft/blade, +Z fingertip direction. Metres. No textures.
"""
import json, math, struct
from pathlib import Path
import bpy
ROOT=Path(__file__).resolve().parents[1]
OUT=ROOT/'client/assets/weapons'
SOURCE=ROOT/'assets-src/weapons'
OUT.mkdir(parents=True,exist_ok=True);SOURCE.mkdir(parents=True,exist_ok=True)
previous=bpy.context.window.scene
scene=bpy.data.scenes.new('Handheld armory');bpy.context.window.scene=scene

def mat(name,color):
    m=bpy.data.materials.new(name);m.diffuse_color=(*color,1);m.use_nodes=True
    m.node_tree.nodes.clear();a=m.node_tree.nodes.new('ShaderNodeEmission');b=m.node_tree.nodes.new('ShaderNodeOutputMaterial');a.inputs['Color'].default_value=(*color,1);a.inputs['Strength'].default_value=1
    m.node_tree.links.new(a.outputs[0],b.inputs['Surface']);return m
steel=mat('Blue steel',(0.20,.34,.45));edge=mat('Silver edge',(.72,.89,.95));dark=mat('Leather grip',(.09,.045,.028));gold=mat('Brass',(.78,.43,.10));glow=mat('Cyan crystal',(.14,.82,1.0))

def primitive(name,kind,loc,scale,material,rotation=(0,0,0)):
    if kind=='cylinder':bpy.ops.mesh.primitive_cylinder_add(vertices=10,radius=1,depth=2)
    elif kind=='crystal':bpy.ops.mesh.primitive_ico_sphere_add(subdivisions=1,radius=1)
    else:bpy.ops.mesh.primitive_cube_add(size=2)
    o=bpy.context.object;o.name=name;o.location=loc;o.scale=scale;o.rotation_euler=rotation;o.data.materials.append(material);return o

def handle(length=.22):
    out=[primitive('Leather handle','cylinder',(0,0,0),(.042,.042,length/2),dark),primitive('Pommel','crystal',(0,0,-length/2-.045),(.073,.065,.07),gold)]
    for z in [-.07,-.035,0,.035,.07]:out.append(primitive('Grip wrap','cylinder',(0,0,z),(.046,.046,.006),gold))
    return out

def export(name,objects):
    bpy.ops.object.select_all(action='DESELECT')
    for o in objects:o.select_set(True)
    bpy.context.view_layer.objects.active=objects[0]
    bpy.ops.object.transform_apply(location=False,rotation=False,scale=True)
    if len(objects) > 1:
        bpy.ops.object.join()
    o = bpy.context.object
    o.name = name
    # Keep approved mesh names stable when changing other props' primitive counts.
    if name in ('forge-hammer', 'dawn-scepter'):
        o.data.rename('Cylinder.006' if name == 'forge-hammer' else 'Cylinder.013', mode='ALWAYS')
    bpy.context.scene.cursor.location=(0,0,0);bpy.ops.object.origin_set(type='ORIGIN_CURSOR')
    path = OUT / f'{name}.glb'
    bpy.ops.export_scene.gltf(filepath=str(path), export_format='GLB', use_selection=True,
                              use_active_scene=True, export_yup=True, export_vertex_color='ACTIVE')
    data=path.read_bytes();n=struct.unpack_from('<I',data,12)[0];d=json.loads(data[20:20+n])
    d['asset']['extras']={'ekza_handheld_v1':dict(bone='rightHand',offset=[0,0,0],rotation_degrees=[0,0,0],scale=1)}
    d.setdefault('extensionsUsed',[]).append('KHR_materials_unlit')
    painted = bool(o.data.color_attributes)
    if painted:
        assert all('COLOR_0' in p['attributes'] for p in d['meshes'][0]['primitives'])
    for m in d['materials']:
        # Vertex paint carries its own light and shadow. Use a white multiplier.
        tint = m.pop('emissiveFactor', None)
        m['pbrMetallicRoughness']['baseColorFactor'] = [1, 1, 1, 1] if painted else [*tint, 1]
        m.setdefault('extensions', {})['KHR_materials_unlit'] = {}
    raw=json.dumps(d,separators=(',',':')).encode();raw+=b' '*(-len(raw)%4);binary=data[20+n:]
    path.write_bytes(struct.pack('<4sII',b'glTF',2,20+len(raw)+len(binary))+struct.pack('<I4s',len(raw),b'JSON')+raw+binary)
    assert len(d['scenes'])==1
    return o


def forge_sword():
    """Paint individual facets in local millimetres. Blender Z becomes blade +Y."""
    import bmesh

    vertices, faces, colors = [], [], []

    def loop(points):
        start = len(vertices)
        vertices.extend(tuple(c / 1000 for c in p) for p in points)
        return list(range(start, len(vertices)))

    def face(indices, *tints):
        faces.append(indices)
        colors.extend(tints if len(tints) > 1 else tints * len(indices))

    def band(a, b, palette):
        for i in range(len(a)):
            k = (i + 1) % len(a)
            face([a[i], a[k], b[k], b[i]], palette[i % len(palette)])

    # Long reflection planes meet at the raised spine. Each side of the blade
    # has an ice-blue cutting bevel, a fine highlight and a broad silver flat.
    sections = []
    for z, w, depth, skew in [(151, 83, 32, 0), (327, 90, 34, 50),
                              (626, 99, 32, -92), (854, 97, 28, 46)]:
        front = [(-w, 0, z), (17-w, -6, z), (20-w, -8, z), (0, -depth, z+skew),
                 (w-20, -8, z), (w-17, -6, z), (w, 0, z)]
        sections.append(loop(front + [(-x, -y, h) for x, y, h in front[1:-1]]))
    face(sections[0], '71526b')
    planes = [
        ('87637b', 'ffeddf', '4b3452', 'aa9bb4'),
        ('ffeddf', 'fffffc', 'aa9bb4', 'cbcde5'),
        ('fffffc', 'ffe3d7', 'cbcde5', '8389b0'),
        ('ffe3d7', 'ffffff', '8389b0', 'def8ff'),
    ]
    tip = loop([(0, 0, 1120)])[0]
    for j, a in enumerate(sections):
        b = sections[j+1] if j < 3 else None
        l0, l1, r0, r1 = planes[j]
        for i in range(12):
            k = (i+1) % 12
            bottom, top = [
                ('08becb', '2dffff'), ('ffffff', 'ffffff'), (l0, l1),
                (r0, r1), ('c7ffff', 'ffffff'), ('1ee9f6', 'bbfffc'),
            ][i % 6]
            if b is None:
                face([a[i], a[k], tip], bottom, bottom, top)
            elif i % 6 in (2, 3):
                face([a[i], a[k], b[k]], bottom, bottom, top)
                glint = ('fff9e7', 'f9e8e2', 'fffdf1') if i % 6 == 2 else ('c8bcd1', 'e9edf9', 'b2bedd')
                face([a[i], b[k], b[i]], bottom, glint[j], top)
            else:
                face([a[i], a[k], b[k], b[i]], bottom, bottom, top, top)

    # Swept quillons taper through octagonal sections to a chisel edge.
    guard = []
    profile = [(0, 126, 202, 48), (83, 135, 213, 37), (138, 151, 227, 28), (180, 190, 246, 11)]
    for i in range(-3, 4):
        x, bottom, top, r = profile[abs(i)]
        guard.append(loop([(x if i >= 0 else -x, y, z) for y, z in [
            (-r*.6, bottom), (-r, bottom+13), (-r, top-15), (-r*.58, top),
            (r*.58, top), (r, top-15), (r, bottom+13), (r*.6, bottom)]]))
    face(guard[0], 'ffdf77')
    face(guard[-1], 'd37724')
    for i, (a, b) in enumerate(zip(guard, guard[1:])):
        glow = ('ffd856', 'fff294', 'ffbc27', 'ffa218', 'da680f', 'ffb52c')[i]
        band(a, b, ['fffaac', glow, 'bd5815', '783121', 'bd5815', glow, 'fffaac', 'f5a336'])

    # Raised sunburst settings flank both sides of the guard.
    for sign in (-1, 1):
        star = loop([(x, sign*34, 172+z) for x, z in [
            (0, 145), (45, 38), (142, 6), (45, -26),
            (0, -75), (-45, -26), (-142, 6), (-45, 38)]])
        bezel = loop([(x, sign*67, 177+z) for x, z in [(0, 55), (48, 0), (0, -55), (-48, 0)]])
        face(star, 'a44819')
        for i, tint in enumerate(['ffb722', 'eb8021', 'cd5a17', 'ffd151']):
            k = (i+1) % 4
            face([star[2*i], star[2*i+1], bezel[i]], tint)
            face([bezel[i], star[2*i+1], bezel[k]], '914021')
            face([star[2*i+1], star[2*k], bezel[k]], 'fff59d')
        for size, depth, palette in [
            (0.81, 68, ['ffd34b', 'fff8bc', 'ffb825', 'e47415']),
            (0.69, 65, ['914023']), (0.46, 77, ['0c88bf', '12e1e8', '76fff0', '148ca8']),
            (0.16, 81, ['0ba4c0', '026689', '04bec9', 'ddffff']),
        ]:
            inset = loop([(x*size, sign*depth, 177+z*size) for x, z in
                          [(0, 55), (48, 0), (0, -55), (-48, 0)]])
            band(bezel, inset, palette)
            bezel = inset
        face(bezel, '69fff7')

    # Slanted leather wraps and a turned, fluted pommel.
    brass = ['cc6716', 'ffb51e', 'ffdb58', 'fff3a5', 'fc9823', 'a04212']
    leather = ['391a24', '502636', '763836', '9f5439', '6b3031', '401c28']
    profile = [(-225, 24, brass), (-211, 38, ['ffcf53']), (-195, 43, brass),
               (-146, 40, ['a34512']), (-138, 34, ['ffe989']), (-129, 28, leather)]
    for z in range(-106, 107, 34):
        profile.extend([(z, 25, ['2d121b']), (z+4, 26, ['ad6445']), (z+8, 28, leather)])
    profile.extend([(120, 28, ['ffe287']), (125, 38, brass), (150, 39, ['b86519'])])
    rings = []
    angles = [i * math.tau / 12 for i in range(12)]
    for height, radius, _ in profile:
        slope = 10 if -106 <= height <= 106 else 0
        ring = loop([(radius * math.cos(t), radius * math.sin(t), height+slope*math.cos(t))
                     for t in angles])
        rings.append(ring)
    for a, b, (_, _, palette) in zip(rings, rings[1:], profile):
        band(a, b, palette)
    face(rings[0], 'ae5321')
    face(rings[-1], '6f321a')

    mesh = bpy.data.meshes.new('Sunsteel')
    mesh.from_pydata(vertices, [], faces)
    paint = mesh.color_attributes.new(name='Enamel', type='BYTE_COLOR', domain='CORNER')
    assert len(paint.data) == len(colors)
    for entry, tint in zip(paint.data, colors):
        entry.color_srgb = [v / 255 for v in bytes.fromhex(tint)] + [1]
    bm = bmesh.new()
    bm.from_mesh(mesh)
    bmesh.ops.recalc_face_normals(bm, faces=list(bm.faces))
    assert all(e.is_manifold for e in bm.edges)
    bm.to_mesh(mesh)
    bm.free()

    enamel = mat('Painted sunsteel', (1, 1, 1))
    nodes = enamel.node_tree.nodes
    pigments = nodes.new('ShaderNodeVertexColor')
    pigments.layer_name = 'Enamel'
    enamel.node_tree.links.new(pigments.outputs['Color'], nodes['Emission'].inputs['Color'])
    mesh.materials.append(enamel)
    sword = bpy.data.objects.new('Forge Sword', mesh)
    scene.collection.objects.link(sword)
    return sword


sword=export('forge-sword',[forge_sword()])
objects=handle();objects += [primitive('Hammer shaft','cylinder',(0,0,.31),(.045,.045,.32),dark),primitive('Forged hammer head','cube',(0,0,.68),(.29,.13,.14),steel),primitive('Head inlay','cube',(0,-.134,.68),(.075,.008,.15),gold)]
for side in [-1,1]:objects += [primitive('Brass striking rim','cube',(side*.29,0,.68),(.032,.144,.154),gold),primitive('Silver striking face','cube',(side*.328,0,.68),(.012,.12,.13),edge)]
hammer=export('forge-hammer',objects)
objects=handle();objects += [primitive('Scepter shaft','cylinder',(0,0,.28),(.037,.037,.31),steel),primitive('Crown base','cylinder',(0,0,.59),(.11,.11,.035),gold),primitive('Faceted crystal','crystal',(0,0,.78),(.13,.13,.24),glow)]
for side in [-1,1]:objects.append(primitive('Crown prong','cube',(side*.105,0,.69),(.018,.025,.13),gold,(0,side*-.25,0)))
scepter=export('dawn-scepter',objects)
for i,o in enumerate([sword,hammer,scepter]):o.location.x=i*1.5
bpy.data.libraries.write(str(SOURCE/'handheld-pilot.blend'),{scene});bpy.context.window.scene=previous
print('Exported sword, hammer, scepter; immutable grip metadata embedded in each GLB')
