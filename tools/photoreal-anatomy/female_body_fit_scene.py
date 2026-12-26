import bpy, json, math, os, sys, time
import numpy as np
from mathutils import Vector, Matrix

MESH = sys.argv[sys.argv.index('--mesh')+1] if '--mesh' in sys.argv else '/private/tmp/voxy-photoreal/mesh/female_body_bridge.json'
OUT = sys.argv[sys.argv.index('--out')+1] if '--out' in sys.argv else '/private/tmp/voxy-photoreal/renders/body_context_v1.png'
RES_X = int(sys.argv[sys.argv.index('--resx')+1]) if '--resx' in sys.argv else 1600
RES_Y = int(sys.argv[sys.argv.index('--resy')+1]) if '--resy' in sys.argv else 1200
SAMPLES = int(sys.argv[sys.argv.index('--samples')+1]) if '--samples' in sys.argv else 48
HDRI = '/private/tmp/voxy-photoreal/hdri/studio_small_03_1k.hdr'

def _arg_vec(name, default):
    if name in sys.argv:
        i = sys.argv.index(name); return tuple(float(v) for v in sys.argv[i+1:i+4])
    return default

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

# ---------------- procedural hair (generated from scratch) ----------------
def add_procedural_hair(obj, pubic_count=3200, stubble_count=1400, vellus_count=2600, seed=20261216):
    rng = np.random.default_rng(seed)
    mesh = obj.data
    mesh.calc_loop_triangles()
    V = np.array([v.co[:] for v in mesh.vertices], dtype=np.float64)
    T = np.array([t.vertices[:] for t in mesh.loop_triangles], dtype=np.int64)
    a = V[T[:, 0]]; b = V[T[:, 1]]; c = V[T[:, 2]]
    fn = np.cross(b - a, c - a)
    area = 0.5 * np.linalg.norm(fn, axis=1)
    fn = fn / np.maximum(np.linalg.norm(fn, axis=1, keepdims=True), 1e-12)
    fn[fn[:, 1] > 0] *= -1.0  # outward is -Y in this look-dev space
    cent = (a + b + c) / 3.0
    x = cent[:, 0]; y = cent[:, 1]; z = cent[:, 2]; ax = np.abs(x)
    patt = np.array(data['patch'], dtype=np.float64)
    face_patch = (patt[T].min(axis=1) > 0.5).astype(np.float64)
    Nv = np.array(data['normals'], dtype=np.float64)
    navg = Nv[T].mean(axis=1); navg /= np.maximum(np.linalg.norm(navg, axis=1, keepdims=True), 1e-12)
    def ss(e0, e1, v):
        t = np.clip((v - e0) / (e1 - e0), 0.0, 1.0); return t * t * (3.0 - 2.0 * t)
    def new_ss(ssf, e0, e1, v):
        return ssf(e0, e1, v)
    yg = ss(-0.125, -0.095, y)

    # --- spatial masks ---
    w_mons = ss(0.050, 0.055, z) * (1.0 - ss(0.064, 0.067, z)) * (1.0 - ss(0.006, 0.010, ax))
    w_majora = ss(0.0058, 0.0074, ax) * (1.0 - ss(0.0088, 0.0102, ax)) * ss(0.003, 0.008, z) * (1.0 - ss(0.035, 0.045, z)) * yg
    crest_clear = 1.0 - ss(0.006, 0.011, z) * (1.0 - ss(0.020, 0.032, z)) * (1.0 - ss(0.0040, 0.0065, ax))
    w_peri = ss(0.013, 0.004, z) * (1.0 - ss(0.0038, 0.0078, ax)) * (1.0 - ss(-0.018, -0.008, z)) * yg
    # pass 41: stray terminal/stubble hairs spreading onto the body band around the patch
    w_body_stray = ss(0.010, 0.014, ax) * (1.0 - ss(0.030, 0.044, ax)) * ss(0.000, 0.010, z) * (1.0 - ss(0.048, 0.064, z)) * (1.0 - face_patch) * yg
    w_pubic = np.clip((0.62 * w_mons + 1.0 * w_majora * crest_clear + 0.55 * w_peri) * face_patch + 0.12 * w_body_stray, 0.0, 1.0)
    # short stubble spreads a little wider on the outer cushions
    w_stubble = np.clip((0.35 * w_mons + 0.85 * new_ss(ss, 0.0065, 0.0088, ax) * (1.0 - new_ss(ss, 0.0125, 0.0150, ax)) * new_ss(ss, 0.001, 0.005, z) * (1.0 - new_ss(ss, 0.046, 0.058, z)) + 0.55 * w_peri) * yg + 0.65 * w_body_stray, 0.0, 1.0)
    # fine vellus over the surrounding skin / skirt
    w_vellus = np.clip((new_ss(ss, 0.0072, 0.0100, ax) * (1.0 - new_ss(ss, 0.0155, 0.0190, ax)) * new_ss(ss, 0.000, 0.004, z) * (1.0 - new_ss(ss, 0.052, 0.060, z))) * yg, 0.0, 1.0)
    w_vellus = np.clip(w_vellus + 0.35 * w_mons + 0.35 * w_peri + 0.55 * ss(0.010, 0.018, ax) * (1.0 - ss(0.052, 0.065, ax)) * ss(-0.004, 0.006, z) * (1.0 - ss(0.072, 0.086, z)) * yg + 0.70 * np.exp(-((ax - 0.0175) / 0.0030) ** 2) * ss(0.000, 0.008, z) * (1.0 - ss(0.050, 0.064, z)) * yg + 0.70 * np.exp(-((ax - 0.0240) / 0.0075) ** 2) * ss(-0.002, 0.008, z) * (1.0 - ss(0.050, 0.066, z)) * yg, 0.0, 1.0)

    def make_material(name, melanin, redness, rough, radial, coat, rnd_color, tint=(1.0, 1.0, 1.0)):
        mat = bpy.data.materials.new(name); mat.use_nodes = True
        nt = mat.node_tree; nt.nodes.clear()
        outn = nt.nodes.new('ShaderNodeOutputMaterial')
        hb = nt.nodes.new('ShaderNodeBsdfHairPrincipled')
        hb.parametrization = 'MELANIN'
        hb.inputs['Melanin'].default_value = melanin
        hb.inputs['Melanin Redness'].default_value = redness
        hb.inputs['Tint'].default_value = (tint[0], tint[1], tint[2], 1.0)
        hb.inputs['Roughness'].default_value = rough
        hb.inputs['Radial Roughness'].default_value = radial
        hb.inputs['Coat'].default_value = coat
        hb.inputs['IOR'].default_value = 1.55
        hb.inputs['Random Color'].default_value = rnd_color
        hb.inputs['Random Roughness'].default_value = 0.22
        hb.inputs['Random'].default_value = 0.55
        nt.links.new(hb.outputs['BSDF'], outn.inputs['Surface'])
        return mat

    def add_system(name, weight, count, length_fn, segs, base_radius, material,
                   curl_amt, dir_normal, dir_bias, dir_random, gravity=(-0.30, -0.05, -0.35), tip_taper=0.76):
        if count <= 0: return
        cand = np.where(weight > 0.03)[0]
        if len(cand) == 0: return
        probs = area[cand] * weight[cand]; probs /= probs.sum()
        pick = rng.choice(cand, size=count, replace=True, p=probs)
        pts_all = []; radii_all = []
        for fi in pick:
            r1 = math.sqrt(rng.random()); r2 = rng.random()
            bc = (1 - r1, r1 * (1 - r2), r1 * r2)
            root = a[fi] * bc[0] + b[fi] * bc[1] + c[fi] * bc[2]
            n = navg[fi]
            sx = 1.0 if root[0] >= 0 else -1.0
            rr = root[0] * 450.0 + root[2] * 380.0
            flow = np.array([math.sin(rr) * 0.34, 0.0, -0.20 * math.cos(rr * 0.73)])
            rand_v = rng.normal(0.0, 1.0, 3); rand_v /= max(np.linalg.norm(rand_v), 1e-9)
            d = n * dir_normal + np.array([sx * dir_bias[0], dir_bias[1], dir_bias[2]]) + rand_v * dir_random + flow * 0.45
            d /= max(np.linalg.norm(d), 1e-9)
            length = length_fn(rng)
            pts = [root.copy()]; p = root.copy()
            for j in range(segs):
                t = (j + 1) / segs
                curl = rng.normal(0.0, 1.0, 3) * curl_amt + np.array([sx * 0.07, -0.06, gravity[2]]) * t + np.array([0.0, 0.0, gravity[0] * 0.2])
                d = d + curl * 0.58
                d /= max(np.linalg.norm(d), 1e-9)
                p = p + d * (length / segs)
                pts.append(p.copy())
            br = base_radius * (0.78 + 0.48 * rng.random()) * (0.72 + 0.28 * min(1.0, length / 0.0045))
            for j, pt in enumerate(pts):
                pts_all.append((float(pt[0]), float(pt[1]), float(pt[2])))
                radii_all.append(br * (1.0 - tip_taper * (j / segs)))
        cu = bpy.data.hair_curves.new(name)
        cu.add_curves([segs + 1] * count)
        for i, pt in enumerate(cu.points):
            pt.position = pts_all[i]; pt.radius = radii_all[i]
        cu.materials.append(material)
        hobj = bpy.data.objects.new(name, cu); sc.collection.objects.link(hobj)
        print('HAIR', name, count, 'strands x', segs + 1, 'pts')
        return hobj

    def len_pubic(rng):
        return 0.0008 + 0.0036 * (rng.beta(1.45, 2.1) ** 1.25)
    def len_stubble(rng):
        return 0.00035 + 0.00115 * rng.random() ** 1.2
    def len_vellus(rng):
        return 0.00035 + 0.00100 * rng.beta(1.6, 2.3) ** 1.1

    mat_dark = make_material('HairDark', melanin=0.88, redness=0.46, rough=0.38, radial=0.58, coat=0.05, rnd_color=0.22)
    mat_mid = make_material('HairMid', melanin=0.70, redness=0.42, rough=0.42, radial=0.62, coat=0.04, rnd_color=0.26)
    mat_stubble = make_material('HairStubble', melanin=0.90, redness=0.40, rough=0.48, radial=0.65, coat=0.02, rnd_color=0.18)
    mat_vellus = make_material('HairVellus', melanin=0.34, redness=0.38, rough=0.52, radial=0.68, coat=0.02, rnd_color=0.30, tint=(0.95, 0.82, 0.68))

    # denser cropped pubic hair: 70% dark + 30% mid-brown
    n_dark = int(pubic_count * 0.70); n_mid = pubic_count - n_dark
    add_system('PubicDark', w_pubic, n_dark, len_pubic, 8, 0.000060, mat_dark, 0.46, 0.55, (0.25, 0.0, -0.40), 0.55)
    add_system('PubicMid', w_pubic, n_mid, len_pubic, 8, 0.000055, mat_mid, 0.50, 0.55, (0.25, 0.0, -0.40), 0.58)
    # short stubble / underfur for density and follicle stipple
    add_system('Stubble', w_stubble, stubble_count, len_stubble, 3, 0.000045, mat_stubble, 0.26, 0.82, (0.08, 0.0, -0.15), 0.28)
    # fine vellus / peach fuzz on the surrounding skin
    add_system('Vellus', w_vellus, vellus_count, len_vellus, 3, 0.000018, mat_vellus, 0.22, 0.32, (0.22, 0.05, -0.62), 0.38, tip_taper=0.68)

# ---------------- procedural moisture droplets on wet mucosa (generated from scratch) ----------------
def add_droplets(obj, count=16, seed=20261217):
    rng = np.random.default_rng(seed)
    mesh = obj.data; mesh.calc_loop_triangles()
    V = np.array([v.co[:] for v in mesh.vertices], dtype=np.float64)
    T = np.array([t.vertices[:] for t in mesh.loop_triangles], dtype=np.int64)
    Wv = np.array(data['wet'], dtype=np.float64)
    a = V[T[:, 0]]; b = V[T[:, 1]]; c = V[T[:, 2]]
    fn = np.cross(b - a, c - a); area = 0.5 * np.linalg.norm(fn, axis=1)
    fn /= np.maximum(np.linalg.norm(fn, axis=1, keepdims=True), 1e-12)
    fn[fn[:, 1] > 0] *= -1.0
    cent = (a + b + c) / 3.0
    wf = Wv[T].mean(1)
    x = cent[:, 0]; z = cent[:, 2]
    wet_zone = (wf > 0.52) & (z > 0.006) & (z < 0.040) & (np.abs(x) < 0.0085)
    cand = np.where(wet_zone)[0]
    if len(cand) == 0:
        return
    probs = area[cand]; probs /= probs.sum()
    pick = rng.choice(cand, size=count, replace=True, p=probs)
    water = bpy.data.materials.new('WaterDroplet'); water.use_nodes = True
    wb = water.node_tree.nodes.get('Principled BSDF')
    wb.inputs['Base Color'].default_value = (1.0, 1.0, 1.0, 1.0)
    wb.inputs['Roughness'].default_value = 0.015
    wb.inputs['IOR'].default_value = 1.333
    wb.inputs['Transmission Weight'].default_value = 1.0
    wb.inputs['Coat Weight'].default_value = 0.0
    for fi in pick:
        r1 = math.sqrt(rng.random()); r2 = rng.random()
        bc = (1 - r1, r1 * (1 - r2), r1 * r2)
        root = a[fi] * bc[0] + b[fi] * bc[1] + c[fi] * bc[2]
        n = fn[fi]
        r = 0.00025 + 0.00062 * (rng.random() ** 1.6)
        bpy.ops.mesh.primitive_uv_sphere_add(segments=16, ring_count=10, radius=1.0, location=(0, 0, 0))
        ob = bpy.context.object; ob.name = 'Droplet'
        ob.scale = (r, r * 0.62, r)
        ob.rotation_euler = Vector(n).to_track_quat('Y', 'Z').to_euler()
        ob.location = Vector(root) + Vector(n) * (r * 0.20)
        for p in ob.data.polygons: p.use_smooth = True
        ob.data.materials.append(water)
    print('DROPLETS', len(pick))

if '--no-droplets' not in sys.argv:
    add_droplets(obj, count=int(os.environ.get('VOXY_DROPLETS', '16')))

if '--no-hair' not in sys.argv:
    scale_hair = float(os.environ.get('VOXY_HAIR_SCALE', '1.0'))
    add_procedural_hair(obj,
        pubic_count=int(2400*scale_hair), stubble_count=int(900*scale_hair), vellus_count=int(3600*scale_hair))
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
# additional fine colour variation / subtle erythema on dry skin
n_ery = noise(95.0, 4.0, 0.55, (-1300, 500), 0.35)
r_ery = ramp(n_ery.outputs['Fac'], [(0.35,(0.93,0.90,0.90,1)), (0.68,(1.10,0.97,0.95,1))], (-1050, 500))
base = mix(1.0, base.outputs['Color'], r_ery.outputs['Color'], (-40, 1000), 'MULTIPLY')
links.new(base.outputs['Color'], bsdf.inputs['Base Color'])

# roughness from attribute + noise
n_rfine = noise(1800.0, 4.0, 0.6, (-1300, 400), 0.3)
r_noise = mnode('MULTIPLY', n_mid.outputs['Fac'], 0.10, (520, 420))
r_noise2 = mnode('MULTIPLY', n_rfine.outputs['Fac'], 0.15, (520, 520))
r_add0 = mnode('ADD', a_rough.outputs['Fac'], r_noise.outputs[0], (660, 420))
r_add = mnode('ADD', r_add0.outputs[0], r_noise2.outputs[0], (780, 420), clamp=True)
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
coat = mnode('MULTIPLY', a_wet.outputs['Fac'], 0.66, (520, 40))
coat = mnode('ADD', coat.outputs[0], 0.025, (640, 40), clamp=True)
links.new(coat.outputs[0], bsdf.inputs['Coat Weight'])
coat_rough = mnode('MULTIPLY', a_wet.outputs['Fac'], -0.27, (420, -140))
coat_rough = mnode('ADD', coat_rough.outputs[0], 0.39, (540, -140), clamp=True)
links.new(coat_rough.outputs[0], bsdf.inputs['Coat Roughness'])
bsdf.inputs['Coat IOR'].default_value = 1.33
# soft vellus-like sheen on dry skin, alpha-blended by wetness
sheen_w = mnode('SUBTRACT', 1.0, a_wet.outputs['Fac'], (520, -260), clamp=True)
sheen_w = mnode('MULTIPLY', sheen_w.outputs[0], 0.16, (640, -260), clamp=True)
links.new(sheen_w.outputs[0], bsdf.inputs['Sheen Weight'])
bsdf.inputs['Sheen Roughness'].default_value = 0.42
bsdf.inputs['Sheen Tint'].default_value = (1.0, 0.82, 0.68, 1.0)

# microrelief: wrinkles stretched along z on mucosa; pores everywhere
z_stretch = mapping((1.0, 1.0, 0.18), (-1300, 1800))
n_wr = noise(850.0, 5.0, 0.58, (-1100, 1800), 0.35, coords=z_stretch.outputs['Vector'])
r_wr = ramp(n_wr.outputs['Fac'], [(0.32, (0,0,0,1)), (0.68, (1,1,1,1))], (-860, 1800))
wr_weight = mnode('ADD', a_wet.outputs['Fac'], 0.25, (-620, 1800), clamp=True)
bump1 = nodes.new('ShaderNodeBump'); bump1.location=(740, 1400)
bump1.inputs['Strength'].default_value = 0.36; bump1.inputs['Distance'].default_value = 0.0009
links.new(r_wr.outputs['Color'], bump1.inputs['Height'])
vor = nodes.new('ShaderNodeTexVoronoi'); vor.feature='F1'; vor.distance='EUCLIDEAN'
vor.inputs['Scale'].default_value = 3200.0; vor.inputs['Randomness'].default_value = 1.0
vor.location = (-1300, 2100); links.new(objco, vor.inputs['Vector'])
r_pore = ramp(vor.outputs['Distance'], [(0.0, (1,1,1,1)), (0.13, (0,0,0,1))], (-1050, 2100))
dry = mnode('SUBTRACT', 1.0, a_wet.outputs['Fac'], (-820, 2100), clamp=True)
pore = mnode('MULTIPLY', r_pore.outputs['Color'], dry.outputs[0], (-620, 2100))
bump2 = nodes.new('ShaderNodeBump'); bump2.location=(940, 1400)
bump2.inputs['Strength'].default_value = 0.40; bump2.inputs['Distance'].default_value = 0.00038
links.new(pore.outputs[0], bump2.inputs['Height'])
links.new(bump1.outputs['Normal'], bump2.inputs['Normal'])
# cell-like microrelief + fine grain + tiny pores on dry skin and mucosa edges
vor_cell = nodes.new('ShaderNodeTexVoronoi'); vor_cell.feature='F1'; vor_cell.distance='EUCLIDEAN'
vor_cell.inputs['Scale'].default_value=1500.0; vor_cell.inputs['Randomness'].default_value=1.0; vor_cell.location=(-1300, 2450)
links.new(objco, vor_cell.inputs['Vector'])
r_cell = ramp(vor_cell.outputs['Distance'], [(0.0,(0,0,0,1)), (0.42,(1,1,1,1))], (-1050, 2450))
cell_w0 = mnode('MULTIPLY', dry.outputs[0], 0.72, (-1000, 2450))
cell_w = mnode('ADD', cell_w0.outputs[0], 0.16, (-820, 2450), clamp=True)
cell_h = mnode('MULTIPLY', r_cell.outputs['Color'], cell_w.outputs[0], (-600, 2450))
bump_cell = nodes.new('ShaderNodeBump'); bump_cell.location=(820, 1250)
bump_cell.inputs['Strength'].default_value=0.40; bump_cell.inputs['Distance'].default_value=0.00055
links.new(cell_h.outputs[0], bump_cell.inputs['Height'])
links.new(bump2.outputs['Normal'], bump_cell.inputs['Normal'])
# fine isotropic skin grain
n_grain = noise(3300.0, 5.0, 0.62, (-1300, 2700), 0.45)
r_grain = ramp(n_grain.outputs['Fac'], [(0.35,(0,0,0,1)), (0.68,(1,1,1,1))], (-1050, 2700))
grain_h = mnode('MULTIPLY', r_grain.outputs['Color'], 0.75, (-800, 2700))
bump_grain = nodes.new('ShaderNodeBump'); bump_grain.location=(920, 1250)
bump_grain.inputs['Strength'].default_value=0.32; bump_grain.inputs['Distance'].default_value=0.00028
links.new(grain_h.outputs[0], bump_grain.inputs['Height'])
links.new(bump_cell.outputs['Normal'], bump_grain.inputs['Normal'])
# sparse larger pores (extra on dry skin)
vor_p2 = nodes.new('ShaderNodeTexVoronoi'); vor_p2.feature='F1'; vor_p2.distance='EUCLIDEAN'
vor_p2.inputs['Scale'].default_value=4200.0; vor_p2.inputs['Randomness'].default_value=1.0; vor_p2.location=(-1300, 3000)
links.new(objco, vor_p2.inputs['Vector'])
r_p2 = ramp(vor_p2.outputs['Distance'], [(0.0,(1,1,1,1)), (0.10,(0,0,0,1))], (-1050, 3000))
pore2 = mnode('MULTIPLY', r_p2.outputs['Color'], dry.outputs[0], (-820, 3000))
p2_h = mnode('MULTIPLY', pore2.outputs[0], 0.85, (-660, 3000))
bump_p2 = nodes.new('ShaderNodeBump'); bump_p2.location=(1020, 1250)
bump_p2.inputs['Strength'].default_value=0.48; bump_p2.inputs['Distance'].default_value=0.00034
links.new(p2_h.outputs[0], bump_p2.inputs['Height'])
links.new(bump_grain.outputs['Normal'], bump_p2.inputs['Normal'])
links.new(bump_p2.outputs['Normal'], bsdf.inputs['Normal'])
obj.data.materials.append(mat)

# ---------------- world / lights ----------------
ENV = os.environ.get('VOXY_ENV', 'hotel_room_1k.hdr')
if not os.path.isabs(ENV):
    ENV = os.path.join(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))), 'assets', 'hdr', ENV)
    if not os.path.exists(ENV):
        ENV = os.path.join('/Users/themoretheless/Documents/Sources/voxy/assets/hdr', os.environ.get('VOXY_ENV', 'lythwood_room_1k.hdr'))
ENV_ROT = float(os.environ.get('VOXY_ENV_ROT', '0'))
BG_STRENGTH = float(os.environ.get('VOXY_BG_STRENGTH', '0.65'))
LIGHT_STRENGTH = float(os.environ.get('VOXY_ENV_LIGHT', '0.060'))

world = bpy.data.worlds.new('World'); sc.world = world; world.use_nodes = True
wn = world.node_tree.nodes; wl = world.node_tree.links; wn.clear()
wout = wn.new('ShaderNodeOutputWorld'); wbg = wn.new('ShaderNodeBackground')
wtex = wn.new('ShaderNodeTexEnvironment'); wtex.image = bpy.data.images.load(ENV)
wmap = wn.new('ShaderNodeMapping'); wmap.inputs['Rotation'].default_value = (0.0, 0.0, math.radians(ENV_ROT))
wcoord = wn.new('ShaderNodeTexCoord')
wl.new(wcoord.outputs['Generated'], wmap.inputs['Vector']); wl.new(wmap.outputs['Vector'], wtex.inputs['Vector'])
wl.new(wtex.outputs['Color'], wbg.inputs['Color'])
# camera rays see a brighter room background; lighting uses a dimmer environment
lp = wn.new('ShaderNodeLightPath')
bg_light = wn.new('ShaderNodeBackground'); bg_light.inputs['Color'].default_value = (0.9, 0.82, 0.74, 1.0); bg_light.inputs['Strength'].default_value = LIGHT_STRENGTH
bg_cam = wn.new('ShaderNodeBackground'); bg_cam.inputs['Strength'].default_value = BG_STRENGTH
wl.new(wtex.outputs['Color'], bg_cam.inputs['Color'])
wmix = wn.new('ShaderNodeMixShader')
wl.new(lp.outputs['Is Camera Ray'], wmix.inputs['Fac'])
wl.new(bg_light.outputs['Background'], wmix.inputs[1])
wl.new(bg_cam.outputs['Background'], wmix.inputs[2])
wl.new(wmix.outputs['Shader'], wout.inputs['Surface'])

def aim(o, target):
    d = Vector(target) - o.location
    o.rotation_euler = d.to_track_quat('-Z', 'Y').to_euler()

def area_light(name, loc, target, energy, size, color=(1,1,1), size_y=None):
    ld = bpy.data.lights.new(name, 'AREA'); ld.energy = energy; ld.color = color
    ld.shape = 'RECTANGLE' if size_y else 'DISK'; ld.size = size
    if size_y: ld.size_y = size_y
    ob = bpy.data.objects.new(name, ld); sc.collection.objects.link(ob); ob.location = loc; aim(ob, target); return ob

T = _arg_vec('--target', (0.0, -0.0550, 0.0320))
KEY_E = float(os.environ.get('VOXY_KEY_E', '0.62'))
area_light('Key', (-0.23, -0.15, 0.30), T, KEY_E*1.9, 0.16, (1.0, 0.91, 0.82))
area_light('Fill', (0.24, -0.04, 0.24), T, 0.055, 0.32, (0.86, 0.92, 1.0))
area_light('Front', (-0.06, -0.27, 0.08), T, 0.22, 0.25, (1.0, 0.94, 0.88))
area_light('Rim', (0.12, 0.02, 0.055), (0.0, -0.045, 0.02), 0.45, 0.10, (1.0, 0.80, 0.68))

# ---------------- camera ----------------
cam_data = bpy.data.cameras.new('Camera'); cam = bpy.data.objects.new('Camera', cam_data)
sc.collection.objects.link(cam)
cam.location = _arg_vec('--eye', (0.0160, -0.2820, 0.0580))
# camera looks up at the perineum from the front/below; +Z (body forward) is image-up
def aim_camera(cam, target, up=(0.0, 0.0, 1.0)):
    eye = cam.location.copy(); f = (Vector(target) - eye).normalized()
    upw = Vector(up).normalized(); right = f.cross(upw).normalized(); upc = right.cross(f).normalized()
    m = Matrix(((right.x, upc.x, -f.x), (right.y, upc.y, -f.y), (right.z, upc.z, -f.z)))
    cam.rotation_euler = m.to_euler()
aim_camera(cam, T)
cam_data.sensor_fit = 'VERTICAL'
cam_data.sensor_height = 24.0
cam_data.lens = float(sys.argv[sys.argv.index('--lens')+1]) if '--lens' in sys.argv else 68.0
cam_data.clip_start = 0.002
cam_data.clip_end = 10.0
cam_data.dof.use_dof = '--dof' in sys.argv
if cam_data.dof.use_dof:
    cam_data.dof.focus_distance = (Vector(cam.location) - Vector(T)).length
    cam_data.dof.aperture_fstop = float(sys.argv[sys.argv.index('--fstop')+1]) if '--fstop' in sys.argv else 11.0
    cam_data.dof.aperture_blades = 7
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
sc.view_settings.view_transform = 'AgX'; sc.view_settings.look = 'None'; sc.view_settings.exposure = float(os.environ.get('VOXY_EXPOSURE', '0.42'))
sc.render.film_transparent = False; sc.render.filepath = OUT
print('RENDER_START', MESH, RES_X, RES_Y, SAMPLES, flush=True)
bpy.ops.render.render(write_still=True)
print('RENDER_DONE', OUT, round(time.time()-t0, 2), flush=True)
