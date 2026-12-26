import bpy, bmesh, json, math, sys, os, time
from mathutils import Vector, Euler

MESH = sys.argv[sys.argv.index('--mesh')+1] if '--mesh' in sys.argv else '/private/tmp/voxy-photoreal/mesh/labia_rest.json'
OUT = sys.argv[sys.argv.index('--out')+1] if '--out' in sys.argv else '/private/tmp/voxy-photoreal/renders/labia_test.png'
RES_X = int(sys.argv[sys.argv.index('--resx')+1]) if '--resx' in sys.argv else 900
RES_Y = int(sys.argv[sys.argv.index('--resy')+1]) if '--resy' in sys.argv else 675
SAMPLES = int(sys.argv[sys.argv.index('--samples')+1]) if '--samples' in sys.argv else 64
HDRI = __import__('os').environ.get('VOXY_PHOTOREAL_HDRI', str(__import__('pathlib').Path(__file__).resolve().parents[2] / 'assets' / 'hdr' / 'studio_small_03_1k.hdr'))

t0 = time.time()
bpy.ops.wm.read_factory_settings(use_empty=True)
sc = bpy.context.scene
sc.unit_settings.system = 'METRIC'
sc.unit_settings.scale_length = 1.0

data = json.load(open(MESH))
pos = data['positions']
idx = data['indices']
tris = [tuple(idx[i:i+3]) for i in range(0, len(idx), 3)]
verts = [(p[0]*0.001, p[1]*0.001, p[2]*0.001) for p in pos]  # mm -> m

mesh = bpy.data.meshes.new('labia')
mesh.from_pydata(verts, [], tris)
mesh.update()
for p in mesh.polygons:
    p.use_smooth = True
obj = bpy.data.objects.new('labia', mesh)
sc.collection.objects.link(obj)

# vertex attributes
def float_attr(name, values):
    a = mesh.attributes.new(name=name, type='FLOAT', domain='POINT')
    a.data.foreach_set('value', values)
    return a

float_attr('region', data['region_id'])
float_attr('wetness', data['wetness'])
float_attr('sss', data['sss'])
float_attr('rough', data['roughness'])
ca = mesh.color_attributes.new(name='src_col', type='FLOAT_COLOR', domain='POINT')
flat = []
for c in data['colors']:
    flat += [c[0], c[1], c[2], 1.0]
ca.data.foreach_set('color', flat)

# optional subdivision for smoother silhouette
sub = obj.modifiers.new('subsurf', 'SUBSURF')
sub.levels = 1
sub.render_levels = 1

# ---------------- material ----------------
mat = bpy.data.materials.new('Skin')
mat.use_nodes = True
nt = mat.node_tree
nodes = nt.nodes
links = nt.links
nodes.clear()

out = nodes.new('ShaderNodeOutputMaterial')
out.location = (1400, 0)
bsdf = nodes.new('ShaderNodeBsdfPrincipled')
bsdf.location = (1050, 0)
links.new(bsdf.outputs['BSDF'], out.inputs['Surface'])

tex = nodes.new('ShaderNodeTexCoord')
tex.location = (-1600, 200)
objco = tex.outputs['Object']

# attributes
def attr(name, loc, outname='Fac'):
    n = nodes.new('ShaderNodeAttribute')
    n.attribute_name = name
    n.location = loc
    return n

a_region = attr('region', (-1500, 600))
a_wet = attr('wetness', (-1500, 420))
a_sss = attr('sss', (-1500, 240))
a_src = attr('src_col', (-1500, 780), 'Color')
a_rough = attr('rough', (-1500, 60))

# noise helpers
def noise(scale, detail, rough, loc, distortion=0.0, coords=None):
    n = nodes.new('ShaderNodeTexNoise')
    n.inputs['Scale'].default_value = scale
    n.inputs['Detail'].default_value = detail
    n.inputs['Roughness'].default_value = rough
    n.inputs['Distortion'].default_value = distortion
    n.location = loc
    links.new(coords if coords is not None else objco, n.inputs['Vector'])
    return n

def mapping(scale, loc, coords=None, rotation=(0,0,0)):
    m = nodes.new('ShaderNodeMapping')
    m.inputs['Scale'].default_value = scale
    m.inputs['Rotation'].default_value = rotation
    m.location = loc
    links.new(coords if coords is not None else objco, m.inputs['Vector'])
    return m

def ramp(src, stops, loc):
    r = nodes.new('ShaderNodeValToRGB')
    r.location = loc
    el = r.color_ramp.elements
    el[0].position = stops[0][0]; el[0].color = stops[0][1]
    el[1].position = stops[1][0]; el[1].color = stops[1][1]
    for pos, col in stops[2:]:
        e = el.new(pos); e.color = col
    links.new(src, r.inputs['Fac'])
    return r

def mix(fac, col1, col2, loc, blend='MIX'):
    m = nodes.new('ShaderNodeMixRGB')
    m.blend_type = blend
    m.location = loc
    if isinstance(fac, (int, float)):
        m.inputs['Fac'].default_value = fac
    else:
        links.new(fac, m.inputs['Fac'])
    for inp, val in (('Color1', col1), ('Color2', col2)):
        if isinstance(val, (tuple, list)):
            m.inputs[inp].default_value = (val[0], val[1], val[2], 1.0)
        else:
            links.new(val, m.inputs[inp])
    return m

def math_node(op, a, b=None, loc=(0,0), clamp=False):
    n = nodes.new('ShaderNodeMath')
    n.operation = op
    n.use_clamp = clamp
    n.location = loc
    if isinstance(a, (int, float)):
        n.inputs[0].default_value = a
    else:
        links.new(a, n.inputs[0])
    if b is not None:
        if isinstance(b, (int, float)):
            n.inputs[1].default_value = b
        else:
            links.new(b, n.inputs[1])
    return n

# masks
majora = ramp(a_region.outputs['Fac'], [(1.10, (0,0,0,1)), (1.75, (1,1,1,1))], (-1150, 600))
mucosa = ramp(a_region.outputs['Fac'], [(0.10, (1,1,1,1)), (0.90, (0,0,0,1))], (-1150, 420))
deep = ramp(a_region.outputs['Fac'], [(0.0, (1,1,1,1)), (0.35, (0,0,0,1))], (-1150, 240))

# large-scale colour mottling
n_big = noise(180.0, 4.0, 0.55, (-1250, 900), 0.45)
r_big = ramp(n_big.outputs['Fac'], [(0.30, (0.74,0.68,0.64,1)), (0.70, (1.12,1.05,0.99,1))], (-1000, 900))
n_mid = noise(520.0, 5.0, 0.62, (-1250, 1100), 0.2)
r_mid = ramp(n_mid.outputs['Fac'], [(0.30, (0.86,0.78,0.74,1)), (0.70, (1.10,1.05,1.02,1))], (-1000, 1100))
mott = mix(0.55, r_big.outputs['Color'], r_mid.outputs['Color'], (-780, 1000), 'MULTIPLY')

# fine mottling & haemoglobin blotches
n_red = noise(760.0, 4.0, 0.6, (-1250, 1300), 0.6)
r_red = ramp(n_red.outputs['Fac'], [(0.35, (0.86,0.84,0.84,1)), (0.68, (1.16,1.00,0.96,1))], (-1000, 1300))

tone_scaled = mix(1.0, a_src.outputs['Color'], (0.86, 0.80, 0.76, 1), (-720, 940), 'MULTIPLY')
base = mix(1.0, tone_scaled.outputs['Color'], mott.outputs['Color'], (-540, 940), 'MULTIPLY')
base = mix(1.0, base.outputs['Color'], r_red.outputs['Color'], (-360, 940), 'MULTIPLY')

# veins: faint bluish bands on majora
m_vein = mapping((1.0, 2.8, 1.0), (-1250, 1550))
n_vein = noise(280.0, 6.0, 0.68, (-1050, 1550), 0.9, coords=m_vein.outputs['Vector'])
r_vein = ramp(n_vein.outputs['Fac'], [(0.46, (0,0,0,1)), (0.52, (1,1,1,1)), (0.58, (0,0,0,1))], (-820, 1550))
vein_col = mix(1.0, base.outputs['Color'], (0.72,0.74,0.82,1), (-180, 940), 'MULTIPLY')
vein_fac = math_node('MULTIPLY', r_vein.outputs['Color'], majora.outputs['Color'], (-620, 1550))
vein_fac = math_node('MULTIPLY', vein_fac.outputs[0], 0.28, (-440, 1550))
base = mix(vein_fac.outputs[0], base.outputs['Color'], vein_col.outputs['Color'], (0, 940))

# colour zones: deeper rose in vestibule/mucosa, warmer glans
muc_col = mix(1.0, base.outputs['Color'], (1.10, 0.86, 0.84, 1), (180, 940), 'MULTIPLY')
glans = ramp(a_rough.outputs['Fac'], [(0.1, (1,1,1,1)), (0.3, (0,0,0,1))], (-360, 700))
base = mix(mucosa.outputs['Color'], base.outputs['Color'], muc_col.outputs['Color'], (360, 940))

# roughness: dry skin ~0.48; mucosa ~0.24; wet film lowers it
rough_base = mix(mucosa.outputs['Color'], (0.50,0.50,0.50,1), (0.27,0.27,0.27,1), (100, 500))
# use a Value-like: MixRGB with grey -> take output to roughness; easier use MapRange
rough_map = nodes.new('ShaderNodeMapRange')
rough_map.location = (100, 500)
links.new(a_wet.outputs['Fac'], rough_map.inputs['Value'])
rough_map.inputs['From Min'].default_value = 0.0
rough_map.inputs['From Max'].default_value = 1.0
rough_map.inputs['To Min'].default_value = 0.46
rough_map.inputs['To Max'].default_value = 0.16
# mix with mucosa
r_mix = nodes.new('ShaderNodeMix')
r_mix.data_type = 'FLOAT'
r_mix.location = (320, 500)
links.new(mucosa.outputs['Color'], r_mix.inputs['Factor'])
links.new(rough_map.outputs['Result'], r_mix.inputs['A'])
r_mix.inputs['B'].default_value = 0.24
# noise variation on roughness
r_noise = math_node('MULTIPLY', n_mid.outputs['Fac'], 0.10, (320, 360))
r_noise = math_node('ADD', r_noise.outputs[0], r_mix.outputs['Result'], (500, 420))
links.new(r_noise.outputs[0], bsdf.inputs['Roughness'])

# base color
links.new(base.outputs['Color'], bsdf.inputs['Base Color'])

# subsurface
sss_weight = nodes.new('ShaderNodeMath'); sss_weight.operation='MULTIPLY'; sss_weight.location=(620, 220)
# weight = 0.16 + 0.38*mucosa + 0.14*wet
mix_sss = math_node('ADD', mucosa.outputs['Color'], a_wet.outputs['Fac'], (400, 220))
mix_sss = math_node('MULTIPLY', mix_sss.outputs[0], 0.24, (520, 220))
mix_sss = math_node('ADD', mix_sss.outputs[0], 0.02, (620, 220))
links.new(mix_sss.outputs[0], bsdf.inputs['Subsurface Weight'])
bsdf.inputs['Subsurface Radius'].default_value = (0.0022, 0.00065, 0.00038)
bsdf.inputs['Subsurface Scale'].default_value = 1.0
bsdf.inputs['IOR'].default_value = 1.42
bsdf.inputs['Specular IOR Level'].default_value = 0.5

# wet clearcoat
coat = math_node('MULTIPLY', a_wet.outputs['Fac'], 0.62, (620, 40))
coat = math_node('ADD', coat.outputs[0], 0.05, (720, 40))
links.new(coat.outputs[0], bsdf.inputs['Coat Weight'])
links.new(rough_map.outputs['Result'], bsdf.inputs['Coat Roughness'])
bsdf.inputs['Coat IOR'].default_value = 1.33

# bump / microrelief
# micro-wrinkles on mucosa: stretched noise
m_wr = mapping((1.0, 0.22, 1.0), (-1250, 1900))
n_wr = noise(700.0, 5.0, 0.55, (-1050, 1900), 0.35, coords=m_wr.outputs['Vector'])
r_wr = ramp(n_wr.outputs['Fac'], [(0.30, (0,0,0,1)), (0.70, (1,1,1,1))], (-820, 1900))
bump1 = nodes.new('ShaderNodeBump')
bump1.location = (700, 1300)
bump1.inputs['Strength'].default_value = 0.45
bump1.inputs['Distance'].default_value = 0.0010
links.new(r_wr.outputs['Color'], bump1.inputs['Height'])
# pores: voronoi
vor = nodes.new('ShaderNodeTexVoronoi')
vor.feature = 'F1'
vor.distance = 'EUCLIDEAN'
vor.inputs['Scale'].default_value = 2600.0
vor.inputs['Randomness'].default_value = 1.0
vor.location = (-1250, 2200)
links.new(objco, vor.inputs['Vector'])
r_pore = ramp(vor.outputs['Distance'], [(0.0, (1,1,1,1)), (0.16, (0,0,0,1))], (-1000, 2200))
pore_mask = math_node('SUBTRACT', 1.0, majora.outputs['Color'], (-760, 2200))
# pores stronger on dry skin/menor? use majora + wetness reductions
pore_fade = math_node('MULTIPLY', a_wet.outputs['Fac'], -1.0, (-760, 2050))
pore_fade = math_node('ADD', pore_fade.outputs[0], 1.0, (-620, 2050))
pore_fade = math_node('MULTIPLY', pore_fade.outputs[0], 0.9, (-500, 2050))
pore = math_node('MULTIPLY', r_pore.outputs['Color'], pore_fade.outputs[0], (-560, 2200))
bump2 = nodes.new('ShaderNodeBump')
bump2.location = (900, 1300)
bump2.inputs['Strength'].default_value = 0.58
bump2.inputs['Distance'].default_value = 0.0004
links.new(pore.outputs[0], bump2.inputs['Height'])
links.new(bump1.outputs['Normal'], bump2.inputs['Normal'])
links.new(bump2.outputs['Normal'], bsdf.inputs['Normal'])

# disperse slightly
obj.data.materials.append(mat)

# ---------------- world / lights ----------------
world = bpy.data.worlds.new('World')
sc.world = world
world.use_nodes = True
wn = world.node_tree.nodes; wl = world.node_tree.links
wn.clear()
wout = wn.new('ShaderNodeOutputWorld')
wbg = wn.new('ShaderNodeBackground')
wtex = wn.new('ShaderNodeTexEnvironment')
wtex.image = bpy.data.images.load(HDRI)
wtex.location = (-400, 0)
wmap = wn.new('ShaderNodeMapping')
wmap.inputs['Rotation'].default_value = (0.0, 0.0, math.radians(110.0))
wcoord = wn.new('ShaderNodeTexCoord')
wl.new(wcoord.outputs['Generated'], wmap.inputs['Vector'])
wl.new(wmap.outputs['Vector'], wtex.inputs['Vector'])
wl.new(wtex.outputs['Color'], wbg.inputs['Color'])
wbg.inputs['Strength'].default_value = 0.09
wl.new(wbg.outputs['Background'], wout.inputs['Surface'])

def aim(o, target):
    d = Vector(target) - o.location
    o.rotation_euler = d.to_track_quat('-Z', 'Y').to_euler()

def area_light(name, loc, target, energy, size, color=(1,1,1), size_y=None, spread=math.radians(180)):
    ld = bpy.data.lights.new(name, 'AREA')
    ld.energy = energy
    ld.color = color
    ld.shape = 'RECTANGLE' if size_y else 'DISK'
    ld.size = size
    if size_y:
        ld.size_y = size_y
    ld.spread = spread
    ob = bpy.data.objects.new(name, ld)
    sc.collection.objects.link(ob)
    ob.location = loc
    aim(ob, target)
    return ob

# macro studio: key softbox upper-left, fill right, rim back
area_light('Key', (-0.095, -0.050, 0.110), (0, 0, 0), 0.72, 0.070, (1.0, 0.93, 0.85))
area_light('Fill', (0.100, -0.075, 0.080), (0, 0, 0), 0.045, 0.14, (0.76, 0.87, 1.0))
area_light('Rim', (0.048, 0.078, 0.058), (0, 0.006, 0), 0.40, 0.040, (1.0, 0.78, 0.66))

# dark neutral backdrop, far below the mesh
bpy.ops.mesh.primitive_plane_add(size=0.5, location=(0, 0, -0.06))
back = bpy.context.object
back.name = 'Backdrop'
bmat = bpy.data.materials.new('Backdrop'); bmat.use_nodes = True
bbsdf = bmat.node_tree.nodes.get('Principled BSDF')
bbsdf.inputs['Base Color'].default_value = (0.045, 0.042, 0.046, 1)
bbsdf.inputs['Roughness'].default_value = 0.72
back.data.materials.append(bmat)

# ---------------- camera ----------------
cam_data = bpy.data.cameras.new('Camera')
cam = bpy.data.objects.new('Camera', cam_data)
sc.collection.objects.link(cam)
cam.location = (0.0030, -0.0340, 0.0850)
aim(cam, (0.0, -0.0015, 0.0015))
cam_data.lens = 118.0
cam_data.clip_start = 0.001
cam_data.clip_end = 10.0
cam_data.sensor_width = 36.0
cam_data.dof.use_dof = False
cam_data.dof.focus_distance = 0.092
cam_data.dof.aperture_fstop = 16.0
cam_data.dof.aperture_blades = 7
sc.camera = cam

# render settings
sc.render.engine = 'CYCLES'
prefs = bpy.context.preferences.addons['cycles'].preferences
prefs.compute_device_type = 'METAL'
prefs.get_devices()
for d in prefs.devices:
    d.use = (d.type == 'METAL')
sc.cycles.device = 'GPU'
sc.cycles.samples = SAMPLES
sc.cycles.use_denoising = True
sc.cycles.max_bounces = 8
sc.cycles.diffuse_bounces = 4
sc.cycles.glossy_bounces = 6
sc.cycles.transmission_bounces = 6
sc.cycles.transparent_max_bounces = 8
sc.cycles.use_adaptive_sampling = True
sc.cycles.adaptive_threshold = 0.015
sc.render.resolution_x = RES_X
sc.render.resolution_y = RES_Y
sc.render.resolution_percentage = 100
sc.render.image_settings.file_format = 'PNG'
sc.render.image_settings.color_mode = 'RGB'
sc.render.image_settings.color_depth = '16'
sc.view_settings.view_transform = 'AgX'
sc.view_settings.look = 'None'
sc.view_settings.exposure = 0.0
sc.render.film_transparent = False
sc.render.filepath = OUT
print('RENDER_START', MESH, RES_X, RES_Y, SAMPLES, flush=True)
bpy.ops.render.render(write_still=True)
print('RENDER_DONE', OUT, round(time.time()-t0, 2), flush=True)
