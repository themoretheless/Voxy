import bpy, json, math, sys, time
from mathutils import Vector

MESH = sys.argv[sys.argv.index('--mesh')+1] if '--mesh' in sys.argv else '/private/tmp/voxy-photoreal/mesh/female_pelvis.json'
OUT = sys.argv[sys.argv.index('--out')+1] if '--out' in sys.argv else '/private/tmp/voxy-photoreal/renders/pelvis_v1.png'
RES_X = int(sys.argv[sys.argv.index('--resx')+1]) if '--resx' in sys.argv else 750
RES_Y = int(sys.argv[sys.argv.index('--resy')+1]) if '--resy' in sys.argv else 1000
SAMPLES = int(sys.argv[sys.argv.index('--samples')+1]) if '--samples' in sys.argv else 48
HDRI = __import__('os').environ.get('VOXY_PHOTOREAL_HDRI', str(__import__('pathlib').Path(__file__).resolve().parents[2] / 'assets' / 'hdr' / 'studio_small_03_1k.hdr'))

t0 = time.time()
bpy.ops.wm.read_factory_settings(use_empty=True)
sc = bpy.context.scene
sc.unit_settings.system = 'METRIC'
sc.unit_settings.scale_length = 1.0

data = json.load(open(MESH))
pos = data['positions']; idx = data['indices']; nrm = data['normals']
tris = [tuple(idx[i:i+3]) for i in range(0, len(idx), 3)]
mesh = bpy.data.meshes.new('pelvis')
mesh.from_pydata([tuple(p) for p in pos], [], tris)
mesh.update()
for p in mesh.polygons: p.use_smooth = True
# custom authored normals, if supported
try:
    nl = [tuple(n) for n in nrm]
    mesh.normals_split_custom_set_from_vertices(nl)
    print('CUSTOM_NORMALS_OK')
except Exception as e:
    print('CUSTOM_NORMALS_FAIL', e)
obj = bpy.data.objects.new('pelvis', mesh)
sc.collection.objects.link(obj)

def float_attr(name, values):
    a = mesh.attributes.new(name=name, type='FLOAT', domain='POINT')
    a.data.foreach_set('value', values)

float_attr('wet', data['wet'])
float_attr('rough', data['rough'])
float_attr('patch', data['patch'])
ca = mesh.color_attributes.new(name='tone', type='FLOAT_COLOR', domain='POINT')
flat = []
for c in data['tones']:
    flat += [c[0], c[1], c[2], 1.0]
ca.data.foreach_set('color', flat)

# ---------------- material ----------------
mat = bpy.data.materials.new('Skin')
mat.use_nodes = True
nt = mat.node_tree; nodes = nt.nodes; links = nt.links; nodes.clear()
out = nodes.new('ShaderNodeOutputMaterial'); out.location=(1500,0)
bsdf = nodes.new('ShaderNodeBsdfPrincipled'); bsdf.location=(1150,0)
links.new(bsdf.outputs['BSDF'], out.inputs['Surface'])
tex = nodes.new('ShaderNodeTexCoord'); tex.location=(-1700,200)
objco = tex.outputs['Object']

def attr(name, loc):
    n = nodes.new('ShaderNodeAttribute'); n.attribute_name = name; n.location = loc; return n
a_tone = attr('tone', (-1500, 820))
a_wet = attr('wet', (-1500, 430))
a_rough = attr('rough', (-1500, 250))
a_patch = attr('patch', (-1500, 640))

def noise(scale, detail, rough, loc, distortion=0.0, coords=None):
    n = nodes.new('ShaderNodeTexNoise')
    n.inputs['Scale'].default_value = scale; n.inputs['Detail'].default_value = detail
    n.inputs['Roughness'].default_value = rough; n.inputs['Distortion'].default_value = distortion
    n.location = loc
    links.new(coords if coords is not None else objco, n.inputs['Vector'])
    return n

def mapping(scale, loc, coords=None, rotation=(0,0,0)):
    m = nodes.new('ShaderNodeMapping'); m.inputs['Scale'].default_value = scale
    m.inputs['Rotation'].default_value = rotation; m.location = loc
    links.new(coords if coords is not None else objco, m.inputs['Vector']); return m

def ramp(src, stops, loc):
    r = nodes.new('ShaderNodeValToRGB'); r.location = loc
    el = r.color_ramp.elements
    el[0].position = stops[0][0]; el[0].color = stops[0][1]
    el[1].position = stops[1][0]; el[1].color = stops[1][1]
    for p, c in stops[2:]:
        e = el.new(p); e.color = c
    links.new(src, r.inputs['Fac']); return r

def mix(fac, col1, col2, loc, blend='MIX'):
    m = nodes.new('ShaderNodeMixRGB'); m.blend_type = blend; m.location = loc
    if isinstance(fac, (int, float)): m.inputs['Fac'].default_value = fac
    else: links.new(fac, m.inputs['Fac'])
    for inp, val in (('Color1', col1), ('Color2', col2)):
        if isinstance(val, (tuple, list)): m.inputs[inp].default_value = (val[0], val[1], val[2], 1.0)
        else: links.new(val, m.inputs[inp])
    return m

def mnode(op, a, b=None, loc=(0,0), clamp=False):
    n = nodes.new('ShaderNodeMath'); n.operation = op; n.use_clamp = clamp; n.location = loc
    if isinstance(a, (int, float)): n.inputs[0].default_value = a
    else: links.new(a, n.inputs[0])
    if b is not None:
        if isinstance(b, (int, float)): n.inputs[1].default_value = b
        else: links.new(b, n.inputs[1])
    return n

# colour variation
n_big = noise(140.0, 4.0, 0.55, (-1300, 1050), 0.35)
r_big = ramp(n_big.outputs['Fac'], [(0.33, (0.82,0.78,0.76,1)), (0.68, (1.12,1.04,0.98,1))], (-1050, 1050))
n_mid = noise(520.0, 5.0, 0.62, (-1300, 1250), 0.2)
r_mid = ramp(n_mid.outputs['Fac'], [(0.30, (0.86,0.79,0.76,1)), (0.70, (1.10,1.05,1.02,1))], (-1050, 1250))
mott = mix(0.55, r_big.outputs['Color'], r_mid.outputs['Color'], (-820, 1150), 'MULTIPLY')
base = mix(1.0, a_tone.outputs['Color'], mott.outputs['Color'], (-560, 1000), 'MULTIPLY')
# faint blue vein bands, mostly on dry skin
m_vein = mapping((1.0, 1.0, 3.0), (-1300, 1500))
n_vein = noise(170.0, 6.0, 0.68, (-1100, 1500), 0.9, coords=m_vein.outputs['Vector'])
r_vein = ramp(n_vein.outputs['Fac'], [(0.46, (0,0,0,1)), (0.52, (1,1,1,1)), (0.58, (0,0,0,1))], (-860, 1500))
vein_fac = mnode('MULTIPLY', r_vein.outputs['Color'], 0.16, (-620, 1500))
vein_col = mix(1.0, base.outputs['Color'], (0.72,0.74,0.82,1), (-360, 1000), 'MULTIPLY')
base = mix(vein_fac.outputs[0], base.outputs['Color'], vein_col.outputs['Color'], (-160, 1000))
links.new(base.outputs['Color'], bsdf.inputs['Base Color'])

# roughness from attribute + noise
r_noise = mnode('MULTIPLY', n_mid.outputs['Fac'], 0.10, (520, 420))
r_add = mnode('ADD', a_rough.outputs['Fac'], r_noise.outputs[0], (680, 420), clamp=True)
links.new(r_add.outputs[0], bsdf.inputs['Roughness'])

# subsurface: more in wet mucosa; radius in metres
sss = mnode('MULTIPLY', a_wet.outputs['Fac'], 0.20, (520, 220))
sss = mnode('ADD', sss.outputs[0], 0.05, (640, 220), clamp=True)
links.new(sss.outputs[0], bsdf.inputs['Subsurface Weight'])
bsdf.inputs['Subsurface Radius'].default_value = (0.0026, 0.00080, 0.00045)
bsdf.inputs['Subsurface Scale'].default_value = 1.0
bsdf.inputs['IOR'].default_value = 1.42
bsdf.inputs['Specular IOR Level'].default_value = 0.5

# wet clearcoat
coat = mnode('MULTIPLY', a_wet.outputs['Fac'], 0.54, (520, 40))
coat = mnode('ADD', coat.outputs[0], 0.04, (640, 40), clamp=True)
links.new(coat.outputs[0], bsdf.inputs['Coat Weight'])
coat_rough = mnode('MULTIPLY', a_wet.outputs['Fac'], -0.24, (420, -140))
coat_rough = mnode('ADD', coat_rough.outputs[0], 0.32, (540, -140), clamp=True)
links.new(coat_rough.outputs[0], bsdf.inputs['Coat Roughness'])
bsdf.inputs['Coat IOR'].default_value = 1.33

# microrelief: wrinkles stretched along z on mucosa; pores everywhere
z_stretch = mapping((1.0, 1.0, 0.18), (-1300, 1800))
n_wr = noise(850.0, 5.0, 0.58, (-1100, 1800), 0.35, coords=z_stretch.outputs['Vector'])
r_wr = ramp(n_wr.outputs['Fac'], [(0.32, (0,0,0,1)), (0.68, (1,1,1,1))], (-860, 1800))
wr_weight = mnode('ADD', a_wet.outputs['Fac'], 0.25, (-620, 1800), clamp=True)
bump1 = nodes.new('ShaderNodeBump'); bump1.location=(740, 1400)
bump1.inputs['Strength'].default_value = 0.42; bump1.inputs['Distance'].default_value = 0.0009
links.new(r_wr.outputs['Color'], bump1.inputs['Height'])
vor = nodes.new('ShaderNodeTexVoronoi'); vor.feature='F1'; vor.distance='EUCLIDEAN'
vor.inputs['Scale'].default_value = 3200.0; vor.inputs['Randomness'].default_value = 1.0
vor.location = (-1300, 2100); links.new(objco, vor.inputs['Vector'])
r_pore = ramp(vor.outputs['Distance'], [(0.0, (1,1,1,1)), (0.13, (0,0,0,1))], (-1050, 2100))
dry = mnode('SUBTRACT', 1.0, a_wet.outputs['Fac'], (-820, 2100), clamp=True)
pore = mnode('MULTIPLY', r_pore.outputs['Color'], dry.outputs[0], (-620, 2100))
bump2 = nodes.new('ShaderNodeBump'); bump2.location=(940, 1400)
bump2.inputs['Strength'].default_value = 0.52; bump2.inputs['Distance'].default_value = 0.00038
links.new(pore.outputs[0], bump2.inputs['Height'])
links.new(bump1.outputs['Normal'], bump2.inputs['Normal'])
links.new(bump2.outputs['Normal'], bsdf.inputs['Normal'])
obj.data.materials.append(mat)

# ---------------- world / lights ----------------
world = bpy.data.worlds.new('World'); sc.world = world; world.use_nodes = True
wn = world.node_tree.nodes; wl = world.node_tree.links; wn.clear()
wout = wn.new('ShaderNodeOutputWorld'); wbg = wn.new('ShaderNodeBackground')
wtex = wn.new('ShaderNodeTexEnvironment'); wtex.image = bpy.data.images.load(HDRI)
wmap = wn.new('ShaderNodeMapping'); wmap.inputs['Rotation'].default_value = (0.0, 0.0, math.radians(120.0))
wcoord = wn.new('ShaderNodeTexCoord')
wl.new(wcoord.outputs['Generated'], wmap.inputs['Vector']); wl.new(wmap.outputs['Vector'], wtex.inputs['Vector'])
wl.new(wtex.outputs['Color'], wbg.inputs['Color']); wbg.inputs['Strength'].default_value = 0.075
wl.new(wbg.outputs['Background'], wout.inputs['Surface'])

def aim(o, target):
    d = Vector(target) - o.location
    o.rotation_euler = d.to_track_quat('-Z', 'Y').to_euler()

def area_light(name, loc, target, energy, size, color=(1,1,1), size_y=None):
    ld = bpy.data.lights.new(name, 'AREA'); ld.energy = energy; ld.color = color
    ld.shape = 'RECTANGLE' if size_y else 'DISK'; ld.size = size
    if size_y: ld.size_y = size_y
    ob = bpy.data.objects.new(name, ld); sc.collection.objects.link(ob); ob.location = loc; aim(ob, target); return ob

T = (0.0, -0.0612, 0.0300)
area_light('Key', (-0.110, -0.165, 0.140), T, 0.46, 0.070, (1.0, 0.94, 0.86))
area_light('Fill', (0.120, -0.175, 0.015), T, 0.040, 0.12, (0.80, 0.89, 1.0))
area_light('Rim', (0.045, -0.055, 0.155), (0.0, -0.058, 0.020), 0.16, 0.045, (1.0, 0.78, 0.66))

# dark backdrop far behind the subject (camera looks +Y)
bpy.ops.mesh.primitive_plane_add(size=2.0, location=(0, 0.34, 0.0), rotation=(math.radians(90), 0, 0))
back = bpy.context.object; back.name = 'Backdrop'
bmat = bpy.data.materials.new('Backdrop'); bmat.use_nodes = True
bbsdf = bmat.node_tree.nodes.get('Principled BSDF')
bbsdf.inputs['Base Color'].default_value = (0.028, 0.026, 0.028, 1)
bbsdf.inputs['Roughness'].default_value = 0.75
back.data.materials.append(bmat)

# ---------------- camera ----------------
cam_data = bpy.data.cameras.new('Camera'); cam = bpy.data.objects.new('Camera', cam_data)
sc.collection.objects.link(cam)
cam.location = (0.0020, -0.1232, 0.0327)
aim(cam, T)
cam_data.sensor_fit = 'VERTICAL'
cam_data.sensor_height = 24.0
cam_data.lens = 34.5
cam_data.clip_start = 0.002
cam_data.clip_end = 10.0
cam_data.dof.use_dof = False
sc.camera = cam

sc.render.engine = 'CYCLES'
prefs = bpy.context.preferences.addons['cycles'].preferences
prefs.compute_device_type = 'METAL'; prefs.get_devices()
for d in prefs.devices: d.use = (d.type == 'METAL')
sc.cycles.device = 'GPU'; sc.cycles.samples = SAMPLES; sc.cycles.use_denoising = True
sc.cycles.max_bounces = 8; sc.cycles.diffuse_bounces = 4; sc.cycles.glossy_bounces = 6
sc.cycles.transmission_bounces = 6; sc.cycles.transparent_max_bounces = 8
sc.cycles.use_adaptive_sampling = True; sc.cycles.adaptive_threshold = 0.015
sc.render.resolution_x = RES_X; sc.render.resolution_y = RES_Y; sc.render.resolution_percentage = 100
sc.render.image_settings.file_format = 'PNG'; sc.render.image_settings.color_mode = 'RGB'; sc.render.image_settings.color_depth = '16'
sc.view_settings.view_transform = 'AgX'; sc.view_settings.look = 'None'; sc.view_settings.exposure = 0.0
sc.render.film_transparent = False; sc.render.filepath = OUT
print('RENDER_START', MESH, RES_X, RES_Y, SAMPLES, flush=True)
bpy.ops.render.render(write_still=True)
print('RENDER_DONE', OUT, round(time.time()-t0, 2), flush=True)
