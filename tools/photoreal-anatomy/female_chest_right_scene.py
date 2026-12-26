import bpy, json, math, os, sys, time
import numpy as np
from mathutils import Vector, Matrix

MESH = sys.argv[sys.argv.index('--mesh')+1] if '--mesh' in sys.argv else '/private/tmp/voxy-photoreal/mesh/female_chest.json'
OUT = sys.argv[sys.argv.index('--out')+1] if '--out' in sys.argv else '/private/tmp/voxy-photoreal/renders/chest_v1.png'
RES_X = int(sys.argv[sys.argv.index('--resx')+1]) if '--resx' in sys.argv else 900
RES_Y = int(sys.argv[sys.argv.index('--resy')+1]) if '--resy' in sys.argv else 675
SAMPLES = int(sys.argv[sys.argv.index('--samples')+1]) if '--samples' in sys.argv else 64
VIEW = sys.argv[sys.argv.index('--view')+1] if '--view' in sys.argv else 'wide'
HDRI = '/private/tmp/voxy-photoreal/hdri/studio_small_03_1k.hdr'

def _arg_vec(name, default):
    if name in sys.argv:
        i = sys.argv.index(name); return tuple(float(v) for v in sys.argv[i+1:i+4])
    return default

t0 = time.time()
bpy.ops.wm.read_factory_settings(use_empty=True)
sc = bpy.context.scene
sc.unit_settings.system = 'METRIC'; sc.unit_settings.scale_length = 1.0
data = json.load(open(MESH))
pos = data['positions']; idx = data['indices']; nrm = data['normals']
tris = [tuple(idx[i:i+3]) for i in range(0, len(idx), 3)]
mesh = bpy.data.meshes.new('chest')
mesh.from_pydata([tuple(p) for p in pos], [], tris)
mesh.update()
for p in mesh.polygons: p.use_smooth = True
if '--no-custom-normals' not in sys.argv:
    try:
        mesh.normals_split_custom_set_from_vertices([tuple(n) for n in nrm])
        print('CUSTOM_NORMALS_OK')
    except Exception as e:
        print('CUSTOM_NORMALS_FAIL', e)
obj = bpy.data.objects.new('chest', mesh); sc.collection.objects.link(obj)
if '--smooth' in sys.argv:
    sm = obj.modifiers.new('smooth','SMOOTH'); sm.factor = 0.5; sm.iterations = 3

def float_attr(name, values):
    a = mesh.attributes.new(name=name, type='FLOAT', domain='POINT'); a.data.foreach_set('value', values)
for name in ('areola', 'nipple', 'areola_norm', 'nipple_norm', 'areola_angle', 'areola_streak', 'moles', 'freckles', 'montgomery', 'striae'):
    float_attr(name, data[name])
mc = mesh.attributes.new(name='mc', type='FLOAT_VECTOR', domain='POINT')
mc.data.foreach_set('vector', [v for p in data['material_coordinates'] for v in p])

# ---------------- material ----------------
mat = bpy.data.materials.new('ChestSkin'); mat.use_nodes = True
nt = mat.node_tree; nodes = nt.nodes; links = nt.links; nodes.clear()
out = nodes.new('ShaderNodeOutputMaterial'); out.location=(1600,0)
bsdf = nodes.new('ShaderNodeBsdfPrincipled'); bsdf.location=(1200,0)
bsdf.subsurface_method = 'RANDOM_WALK_SKIN'
links.new(bsdf.outputs['BSDF'], out.inputs['Surface'])
tex = nodes.new('ShaderNodeTexCoord'); tex.location=(-1800,150)
objco = tex.outputs['Object']

def attr(name, loc):
    n = nodes.new('ShaderNodeAttribute'); n.attribute_name = name; n.location = loc; return n
a_areola = attr('areola', (-1550, 760))
a_nipple = attr('nipple', (-1550, 580))
a_anorm = attr('areola_norm', (-1550, 400))
a_nnorm = attr('nipple_norm', (-1550, 220))
a_angle = attr('areola_angle', (-1550, 60))
a_streak = attr('areola_streak', (-1550, 180))
a_mole = attr('moles', (-1550, -100))
a_freck = attr('freckles', (-1550, -260))
a_stria = attr('striae', (-1550, -420))
a_mont = attr('montgomery', (-1550, -420))

def noise(scale, detail, rough, loc, distortion=0.0, coords=None):
    n = nodes.new('ShaderNodeTexNoise'); n.inputs['Scale'].default_value=scale; n.inputs['Detail'].default_value=detail
    n.inputs['Roughness'].default_value=rough; n.inputs['Distortion'].default_value=distortion; n.location=loc
    links.new(coords if coords is not None else objco, n.inputs['Vector']); return n
def mapping(scale, loc, coords=None, rotation=(0,0,0)):
    m = nodes.new('ShaderNodeMapping'); m.inputs['Scale'].default_value=scale; m.inputs['Rotation'].default_value=rotation; m.location=loc
    links.new(coords if coords is not None else objco, m.inputs['Vector']); return m
def ramp(src, stops, loc):
    r = nodes.new('ShaderNodeValToRGB'); r.location=loc; el=r.color_ramp.elements
    el[0].position=stops[0][0]; el[0].color=stops[0][1]; el[1].position=stops[1][0]; el[1].color=stops[1][1]
    for p,c in stops[2:]:
        e=el.new(p); e.color=c
    links.new(src, r.inputs['Fac']); return r
def mix(fac, col1, col2, loc, blend='MIX'):
    m = nodes.new('ShaderNodeMixRGB'); m.blend_type=blend; m.location=loc
    if isinstance(fac,(int,float)): m.inputs['Fac'].default_value=fac
    else: links.new(fac, m.inputs['Fac'])
    for inp,val in (('Color1',col1),('Color2',col2)):
        if isinstance(val,(tuple,list)): m.inputs[inp].default_value=(val[0],val[1],val[2],1.0)
        else: links.new(val, m.inputs[inp])
    return m
def mnode(op,a,b=None,loc=(0,0),clamp=False):
    n=nodes.new('ShaderNodeMath'); n.operation=op; n.use_clamp=clamp; n.location=loc
    if isinstance(a,(int,float)): n.inputs[0].default_value=a
    else: links.new(a,n.inputs[0])
    if b is not None:
        if isinstance(b,(int,float)): n.inputs[1].default_value=b
        else: links.new(b,n.inputs[1])
    return n

# base skin colour in linear space (sRGB 0.84,0.69,0.62)
S = (0.655, 0.405, 0.315)
# large and medium mottling
n_big = noise(28.0, 4.0, 0.55, (-1350, 1100), 0.4)
r_big = ramp(n_big.outputs['Fac'], [(0.28,(0.78,0.73,0.71,1)), (0.72,(1.15,1.07,1.01,1))], (-1100,1100))
n_mid = noise(110.0, 5.0, 0.62, (-1350, 1300), 0.25)
r_mid = ramp(n_mid.outputs['Fac'], [(0.28,(0.86,0.80,0.77,1)), (0.72,(1.12,1.06,1.02,1))], (-1100,1300))
mott = mix(0.55, r_big.outputs['Color'], r_mid.outputs['Color'], (-860,1200), 'MULTIPLY')
base = mix(1.0, S, mott.outputs['Color'], (-600,1050), 'MULTIPLY')
# subtle warm blush / vascularity on chest
n_red = noise(45.0, 4.0, 0.55, (-1350, 1500), 0.5)
r_red = ramp(n_red.outputs['Fac'], [(0.36,(0.92,0.90,0.90,1)), (0.68,(1.12,0.98,0.95,1))], (-1100,1500))
base = mix(1.0, base.outputs['Color'], r_red.outputs['Color'], (-380,1050), 'MULTIPLY')
# faint blue subcutaneous veins
m_vein = mapping((1.0, 1.4, 1.0), (-1350, 1700))
n_vein = noise(55.0, 6.0, 0.68, (-1150, 1700), 1.0, coords=m_vein.outputs['Vector'])
r_vein = ramp(n_vein.outputs['Fac'], [(0.46,(0,0,0,1)), (0.52,(1,1,1,1)), (0.58,(0,0,0,1))], (-900,1700))
vein_col = mix(1.0, base.outputs['Color'], (0.74,0.77,0.86,1), (-160,1050), 'MULTIPLY')
vein_fac = mnode('MULTIPLY', r_vein.outputs['Color'], 0.42, (-640,1700))
base = mix(vein_fac.outputs[0], base.outputs['Color'], vein_col.outputs['Color'], (40,1050))

# areola pigment: soft irregular rose-brown with radial variation
areola_noise = noise(260.0, 4.0, 0.6, (-1350, 1900), 0.7)
border_noise = mnode('ADD', areola_noise.outputs['Fac'], -0.5, (-1150, 1900))
border_mod = mnode('MULTIPLY', border_noise.outputs[0], 0.8, (-1020, 1900))
a_soft = mnode('ADD', a_areola.outputs['Fac'], border_mod.outputs[0], (-880, 1900), clamp=True)
areola_col = mix(1.0, (0.455,0.205,0.160,1), (1.15,0.96,0.90,1), (-620,1900), 'MULTIPLY')
# Montgomery glands: soft lighter bumps ring + dark speckles via Voronoi on object coords
vor = nodes.new('ShaderNodeTexVoronoi'); vor.feature='F1'; vor.distance='EUCLIDEAN'
vor.inputs['Scale'].default_value=380.0; vor.inputs['Randomness'].default_value=1.0; vor.location=(-1350, 2150)
links.new(objco, vor.inputs['Vector'])
ring = mnode('MULTIPLY', a_anorm.outputs['Fac'], 1.0, (-1150, 2150))
# gland mask: 0.35..0.95 of areola radius
g_lo = mnode('GREATER_THAN', ring.outputs[0], 0.35, (-1000, 2150))
g_hi = mnode('LESS_THAN', ring.outputs[0], 0.98, (-1000, 2300))
g_both = mnode('MULTIPLY', g_lo.outputs[0], g_hi.outputs[0], (-860, 2220))
r_gland = ramp(vor.outputs['Distance'], [(0.0,(1,1,1,1)), (0.18,(0,0,0,1))], (-1150, 2400))
gland = mnode('MULTIPLY', r_gland.outputs['Color'], g_both.outputs[0], (-700, 2300))
gland_col = mix(1.0, areola_col.outputs['Color'], (1.27,1.15,1.08,1), (-420, 1900), 'MULTIPLY')
gland_fac = mnode('MULTIPLY', gland.outputs[0], 0.56, (-560, 2300))
areola_final = mix(gland_fac.outputs[0], areola_col.outputs['Color'], gland_col.outputs['Color'], (-260, 1900))
# radial pigment / fibre streaks
def cos_math(angle_socket, freq, loc, phase=0.0):
    mul = mnode('MULTIPLY', angle_socket, freq, (loc[0], loc[1]))
    add = mnode('ADD', mul.outputs[0], phase, (loc[0]+110, loc[1]))
    c = mnode('COSINE', add.outputs[0], None, (loc[0]+220, loc[1]))
    n = mnode('MULTIPLY', c.outputs[0], 0.5, (loc[0]+330, loc[1]))
    return mnode('ADD', n.outputs[0], 0.5, (loc[0]+440, loc[1]))
# radial streaks precomputed per-vertex (avoids atan2 branch-cut interpolation seam)
streak_n = mnode('MULTIPLY', a_streak.outputs['Fac'], 1.0, (-300, 2750))
r_streak = ramp(streak_n.outputs[0], [(0.25,(0.95,0.93,0.92,1)), (0.75,(1.05,1.02,1.01,1))], (-600, 2500))
areola_final = mix(0.50, areola_final.outputs['Color'], r_streak.outputs['Color'], (-60, 1900), 'MULTIPLY')
# radial pigment gradient: paler inner ring, darker brownish outer rim
r_radial = ramp(a_anorm.outputs['Fac'], [(0.0,(1.07,1.04,1.01,1)), (0.60,(1.0,0.96,0.93,1)), (0.93,(0.78,0.67,0.61,1))], (-600, 1700))
areola_final = mix(1.0, areola_final.outputs['Color'], r_radial.outputs['Color'], (-260, 2050), 'MULTIPLY')
# blend areola into skin; border fuzz via noise
base = mix(a_soft.outputs[0], base.outputs['Color'], areola_final.outputs['Color'], (240, 1050))

# nipple pigment: rosy-brown fleshy with darker centre and radial creases
nip_base = mix(0.35, (0.400,0.170,0.135,1), r_streak.outputs['Color'], (-60, 1250), 'MULTIPLY')
r_nipshade = ramp(a_nnorm.outputs['Fac'], [(0.0,(0.95,0.85,0.78,1)), (0.34,(1.00,0.92,0.84,1)), (0.62,(1.12,1.05,1.0,1)), (1.0,(0.98,0.90,0.84,1))], (-600, 1150))
nip_base = mix(1.0, nip_base.outputs['Color'], r_nipshade.outputs['Color'], (120, 1250), 'MULTIPLY')
base = mix(a_nipple.outputs['Fac'], base.outputs['Color'], nip_base.outputs['Color'], (440, 1050))
# darken very center slightly and add warm highlight mottling
n_c = noise(600.0, 4.0, 0.6, (-1350, 2600), 0.5)
r_c = ramp(n_c.outputs['Fac'], [(0.35,(0.86,0.80,0.78,1)), (0.70,(1.15,1.05,1.0,1))], (-1100,2600))
base = mix(1.0, base.outputs['Color'], r_c.outputs['Color'], (640, 1050), 'MULTIPLY')
# soft stretch marks: pale, slightly pearly bands on lower/outer breast
base = mix(a_stria.outputs[0], base.outputs['Color'], (0.83, 0.62, 0.51, 1), (660, 950))
# faint freckles (softer and lighter than moles)
frec_fac = mnode('MULTIPLY', a_freck.outputs['Fac'], 0.58, (620, 760), clamp=True)
base = mix(frec_fac.outputs[0], base.outputs['Color'], (0.46, 0.255, 0.175, 1), (700, 880))
# moles: small warm-brown spots on skin only
mole_fac = mnode('MULTIPLY', a_mole.outputs['Fac'], 0.82, (620, 880), clamp=True)
base = mix(mole_fac.outputs[0], base.outputs['Color'], (0.16, 0.075, 0.045, 1), (820, 1050))
# Montgomery bumps slightly paler on areola
mont_fac = mnode('MULTIPLY', a_mont.outputs['Fac'], 0.20, (760, 680), clamp=True)
base = mix(mont_fac.outputs[0], base.outputs['Color'], (0.72, 0.50, 0.42, 1), (940, 1050))
# pass 78: irregular areola/nipple colour mottling (less uniform taupe/rose)
n_anm = noise(360.0, 4.0, 0.62, (-1350, 2100), 0.6)
r_anm = ramp(n_anm.outputs['Fac'], [(0.34, (0.91, 0.87, 0.85, 1)), (0.68, (1.07, 1.02, 1.00, 1))], (-1100, 2100))
m_anm = mix(a_areola.outputs['Fac'], (1.0, 1.0, 1.0, 1), r_anm.outputs['Color'], (-900, 2100))
mix_anm = mix(a_areola.outputs['Fac'], base.outputs['Color'], m_anm.outputs['Color'], (980, 1050), 'MULTIPLY')
links.new(mix_anm.outputs['Color'], bsdf.inputs['Base Color'])

# roughness: skin 0.46, areola 0.40, nipple 0.31
n_rfine = noise(1700.0, 4.0, 0.6, (-1350, 250), 0.3)
r_noise = mnode('MULTIPLY', n_mid.outputs['Fac'], 0.10, (520, 500))
r_noise2 = mnode('MULTIPLY', n_rfine.outputs['Fac'], 0.14, (520, 600))
r_noise = mnode('ADD', r_noise.outputs[0], r_noise2.outputs[0], (600, 550))
sk_r = mnode('ADD', r_noise.outputs[0], 0.44, (680, 500), clamp=True)
ar_r = mnode('ADD', r_noise.outputs[0], 0.37, (680, 380), clamp=True)
r1 = nodes.new('ShaderNodeMix'); r1.data_type='FLOAT'; r1.location=(860,460)
links.new(a_areola.outputs['Fac'], r1.inputs['Factor']); links.new(sk_r.outputs[0], r1.inputs['A']); links.new(ar_r.outputs[0], r1.inputs['B'])
r2 = nodes.new('ShaderNodeMix'); r2.data_type='FLOAT'; r2.location=(1010,460)
links.new(a_nipple.outputs['Fac'], r2.inputs['Factor']); links.new(r1.outputs['Result'], r2.inputs['A']); r2.inputs['B'].default_value = 0.395
links.new(r2.outputs['Result'], bsdf.inputs['Roughness'])

# subsurface
sss = mnode('MULTIPLY', a_areola.outputs['Fac'], 0.08, (760, 240))
sss = mnode('ADD', sss.outputs[0], 0.13, (880, 240), clamp=True)
nn = mnode('MULTIPLY', a_nipple.outputs['Fac'], 0.05, (760, 120))
sss = mnode('ADD', sss.outputs[0], nn.outputs[0], (1000, 240), clamp=True)
links.new(sss.outputs[0], bsdf.inputs['Subsurface Weight'])
bsdf.inputs['Subsurface Radius'].default_value = (0.0032, 0.0011, 0.00065)
bsdf.inputs['Subsurface Scale'].default_value = 1.0
bsdf.inputs['IOR'].default_value = 1.42
bsdf.inputs['Specular IOR Level'].default_value = 0.34

# natural skin sheen (light coat): fix pass 78 — areola + nipple contributions were
# overwriting each other; keep coat subtle and rougher so the highlight is not plastic
coat_a = mnode('MULTIPLY', a_areola.outputs['Fac'], 0.085, (780, 40))
coat_n = mnode('MULTIPLY', a_nipple.outputs['Fac'], 0.060, (780, -80))
coat = mnode('ADD', coat_a.outputs[0], coat_n.outputs[0], (860, 40), clamp=True)
coat = mnode('ADD', coat.outputs[0], 0.030, (940, 40), clamp=True)
links.new(coat.outputs[0], bsdf.inputs['Coat Weight'])
bsdf.inputs['Coat Roughness'].default_value = 0.30
bsdf.inputs['Coat IOR'].default_value = 1.4
# vellus-like sheen on dry skin
bsdf.inputs['Sheen Weight'].default_value = 0.17
bsdf.inputs['Sheen Roughness'].default_value = 0.44
bsdf.inputs['Sheen Tint'].default_value = (1.0, 0.84, 0.70, 1.0)

# ---------------- bump ----------------
# skin pores
vorp = nodes.new('ShaderNodeTexVoronoi'); vorp.feature='F1'; vorp.distance='EUCLIDEAN'
vorp.inputs['Scale'].default_value=2600.0; vorp.inputs['Randomness'].default_value=1.0; vorp.location=(-1350, 2850)
links.new(objco, vorp.inputs['Vector'])
r_pore = ramp(vorp.outputs['Distance'], [(0.0,(1,1,1,1)), (0.16,(0,0,0,1))], (-1100,2850))
pore_w = mnode('SUBTRACT', 1.0, a_areola.outputs['Fac'], (-880,2850), clamp=True)
pore = mnode('MULTIPLY', r_pore.outputs['Color'], pore_w.outputs[0], (-720,2850))
# fine skin wrinkles
m_wr = mapping((1.0, 0.22, 1.0), (-1350, 3100))
n_wr = noise(650.0, 5.0, 0.58, (-1150, 3100), 0.35, coords=m_wr.outputs['Vector'])
r_wr = ramp(n_wr.outputs['Fac'], [(0.32,(0,0,0,1)), (0.68,(1,1,1,1))], (-900,3100))
bump1 = nodes.new('ShaderNodeBump'); bump1.location=(820, 1450)
bump1.inputs['Strength'].default_value = 0.52; bump1.inputs['Distance'].default_value = 0.0009
links.new(r_wr.outputs['Color'], bump1.inputs['Height'])
# gland bumps on areola
g_bump = mnode('MULTIPLY', r_gland.outputs['Color'], g_both.outputs[0], (-700, 3400))
streak_b = mnode('MULTIPLY', streak_n.outputs[0], a_areola.outputs['Fac'], (-300, 2930))
streak_b = mnode('MULTIPLY', streak_b.outputs[0], 0.35, (-400, 3050))
# fade the streak bump to zero before the areola boundary; avoids a step in the bump
# derivative that showed up as a thin crease extending medially from each areola
edge_fade = ramp(a_areola.outputs['Fac'], [(0.0,(0,0,0,1)), (0.38,(1,1,1,1))], (-420, 3250))
streak_b = mnode('MULTIPLY', streak_b.outputs[0], edge_fade.outputs['Color'], (-300, 3150))
g_bump2 = mnode('ADD', g_bump.outputs[0], streak_b.outputs[0], (-500, 3400))
bump_g = nodes.new('ShaderNodeBump'); bump_g.location=(1040, 1450)
bump_g.inputs['Strength'].default_value = 1.02; bump_g.inputs['Distance'].default_value = 0.00055
links.new(g_bump2.outputs[0], bump_g.inputs['Height'])
links.new(bump1.outputs['Normal'], bump_g.inputs['Normal'])
# pass 61: fine areola skin microrelief (small irregular wrinkles) so the areola reads as
# skin rather than a painted radial disc
n_afine = noise(1050.0, 5.0, 0.62, (-1350, 4000), 0.5)
r_afine = ramp(n_afine.outputs['Fac'], [(0.36,(0,0,0,1)), (0.66,(1,1,1,1))], (-1100, 4000))
af_h = mnode('MULTIPLY', r_afine.outputs['Color'], a_areola.outputs['Fac'], (-860, 4000))
af_h = mnode('MULTIPLY', af_h.outputs[0], 0.75, (-700, 4000))
bump_af = nodes.new('ShaderNodeBump'); bump_af.location=(1100, 1450)
bump_af.inputs['Strength'].default_value = 0.34; bump_af.inputs['Distance'].default_value = 0.00038
links.new(af_h.outputs[0], bump_af.inputs['Height'])
links.new(bump_g.outputs['Normal'], bump_af.inputs['Normal'])
# nipple creases / pores (stronger)
n_nip = noise(900.0, 4.0, 0.6, (-1350, 3700), 0.4)
r_nip = ramp(n_nip.outputs['Fac'], [(0.35,(0,0,0,1)), (0.65,(1,1,1,1))], (-1100,3700))
nip_bump = mnode('MULTIPLY', r_nip.outputs['Color'], a_nipple.outputs['Fac'], (-720, 3500))
# radial nipple creases: mix angular streak pattern into nipple bump
streak_nip = mnode('MULTIPLY', streak_n.outputs[0], a_nipple.outputs['Fac'], (-720, 3380))
streak_nip = mnode('MULTIPLY', streak_nip.outputs[0], 0.65, (-720, 3300))
nip_bump = mnode('ADD', nip_bump.outputs[0], streak_nip.outputs[0], (-560, 3450))
# pass 52: irregular cobblestone crack network on the nipple (Voronoi distance-to-edge)
v_nip = nodes.new('ShaderNodeTexVoronoi'); v_nip.feature='DISTANCE_TO_EDGE'; v_nip.voronoi_dimensions='3D'
v_nip.inputs['Scale'].default_value = 1550.0; v_nip.location=(-1350, 4150)
links.new(objco, v_nip.inputs['Vector'])
r_vnip = ramp(v_nip.outputs['Distance'], [(0.0,(1,1,1,1)), (0.045,(0,0,0,1))], (-1100, 4150))
v_nip_fac = mnode('MULTIPLY', r_vnip.outputs['Color'], a_nipple.outputs['Fac'], (-880, 4150))
v_nip_fac = mnode('MULTIPLY', v_nip_fac.outputs[0], 0.72, (-720, 4150))
nip_bump = mnode('ADD', nip_bump.outputs[0], v_nip_fac.outputs[0], (-500, 4150))
bump_n = nodes.new('ShaderNodeBump'); bump_n.location=(1180, 1450)
bump_n.inputs['Strength'].default_value = 0.96; bump_n.inputs['Distance'].default_value = 0.00065
links.new(nip_bump.outputs[0], bump_n.inputs['Height'])
links.new(bump_af.outputs['Normal'], bump_n.inputs['Normal'])
# pores on top
bump_p = nodes.new('ShaderNodeBump'); bump_p.location=(1320, 1450)
bump_p.inputs['Strength'].default_value = 0.58; bump_p.inputs['Distance'].default_value = 0.00045
links.new(pore.outputs[0], bump_p.inputs['Height'])
links.new(bump_n.outputs['Normal'], bump_p.inputs['Normal'])
# cell microrelief + fine grain + extra pores (dry skin; softer on areola)
vor_cell = nodes.new('ShaderNodeTexVoronoi'); vor_cell.feature='F1'; vor_cell.distance='EUCLIDEAN'
vor_cell.inputs['Scale'].default_value=1500.0; vor_cell.inputs['Randomness'].default_value=1.0; vor_cell.location=(-1350, 3950)
links.new(objco, vor_cell.inputs['Vector'])
r_cell = ramp(vor_cell.outputs['Distance'], [(0.0,(0,0,0,1)), (0.42,(1,1,1,1))], (-1100, 3950))
cell_w = mnode('SUBTRACT', 1.0, a_areola.outputs['Fac'], (-880, 3950), clamp=True)
cell_w = mnode('MULTIPLY', cell_w.outputs[0], 0.80, (-720, 3950), clamp=True)
cell_h = mnode('MULTIPLY', r_cell.outputs['Color'], cell_w.outputs[0], (-560, 3950))
bump_cell = nodes.new('ShaderNodeBump'); bump_cell.location=(1460, 1450)
bump_cell.inputs['Strength'].default_value=0.42; bump_cell.inputs['Distance'].default_value=0.00055
links.new(cell_h.outputs[0], bump_cell.inputs['Height'])
links.new(bump_p.outputs['Normal'], bump_cell.inputs['Normal'])
# fine isotropic grain
n_grain = noise(3200.0, 5.0, 0.62, (-1350, 4200), 0.45)
r_grain = ramp(n_grain.outputs['Fac'], [(0.35,(0,0,0,1)), (0.68,(1,1,1,1))], (-1100, 4200))
grain_h = mnode('MULTIPLY', r_grain.outputs['Color'], 0.78, (-850, 4200))
bump_grain = nodes.new('ShaderNodeBump'); bump_grain.location=(1560, 1450)
bump_grain.inputs['Strength'].default_value=0.34; bump_grain.inputs['Distance'].default_value=0.00030
links.new(grain_h.outputs[0], bump_grain.inputs['Height'])
links.new(bump_cell.outputs['Normal'], bump_grain.inputs['Normal'])
links.new(bump_grain.outputs['Normal'], bsdf.inputs['Normal'])
obj.data.materials.append(mat)

# ---------------- procedural vellus / areola hair (generated from scratch) ----------------
def add_chest_hair(obj, vellus_count=6000, areola_count=260, seed=20261216):
    rng = np.random.default_rng(seed)
    mesh = obj.data
    mesh.calc_loop_triangles()
    V = np.array([v.co[:] for v in mesh.vertices], dtype=np.float64)
    T = np.array([t.vertices[:] for t in mesh.loop_triangles], dtype=np.int64)
    Nv = np.array([n for n in data['normals']], dtype=np.float64)
    a = V[T[:, 0]]; b = V[T[:, 1]]; c = V[T[:, 2]]
    fn = np.cross(b - a, c - a); area = 0.5 * np.linalg.norm(fn, axis=1)
    fn = fn / np.maximum(np.linalg.norm(fn, axis=1, keepdims=True), 1e-12)
    navg = Nv[T].mean(axis=1); navg /= np.maximum(np.linalg.norm(navg, axis=1, keepdims=True), 1e-12)
    cent = (a + b + c) / 3.0
    x = cent[:, 0]; y = cent[:, 1]; z = cent[:, 2]; ax = np.abs(x)
    def ss(e0, e1, v):
        t = np.clip((v - e0) / (e1 - e0), 0.0, 1.0); return t * t * (3.0 - 2.0 * t)
    front = ss(0.15, 0.35, navg[:, 2])
    # chest / breast vellus zone: front torso, avoiding a dense arm/neck covering
    w_v = front * ss(0.18, 0.24, y) * (1.0 - ss(0.53, 0.59, y)) * (1.0 - ss(0.19, 0.25, ax)) * (0.42 + 0.58 * np.exp(-((ax - 0.085) / 0.075) ** 2))
    # areola ring (fine hairs around areola, as in reference B2)
    areola_r = float(data['body_parameters']['areola_radius_mm']) / 1000.0
    d_ar = np.sqrt((ax - 0.08) ** 2 + (y - 0.36) ** 2)
    w_ar = front * np.exp(-((d_ar - 1.00 * areola_r) / (0.28 * areola_r)) ** 2) * ss(0.20, 0.28, y)
    # sparse longer terminal hairs on lower chest / around areola
    w_term = front * np.exp(-((d_ar - 1.15 * areola_r) / (0.45 * areola_r)) ** 2) * 0.55 + front * ss(0.22, 0.27, y) * (1.0 - ss(0.42, 0.48, y)) * 0.10

    def make_mat(name, melanin, redness, rough, radial, coat, rnd, tint=(1.0, 1.0, 1.0)):
        m = bpy.data.materials.new(name); m.use_nodes = True; nt = m.node_tree; nt.nodes.clear()
        o = nt.nodes.new('ShaderNodeOutputMaterial'); hb = nt.nodes.new('ShaderNodeBsdfHairPrincipled')
        hb.parametrization = 'MELANIN'
        hb.inputs['Melanin'].default_value = melanin; hb.inputs['Melanin Redness'].default_value = redness
        hb.inputs['Tint'].default_value = (tint[0], tint[1], tint[2], 1.0)
        hb.inputs['Roughness'].default_value = rough; hb.inputs['Radial Roughness'].default_value = radial
        hb.inputs['Coat'].default_value = coat; hb.inputs['IOR'].default_value = 1.55
        hb.inputs['Random Color'].default_value = rnd; hb.inputs['Random Roughness'].default_value = 0.22
        hb.inputs['Random'].default_value = 0.55
        nt.links.new(hb.outputs['BSDF'], o.inputs['Surface']); return m

    def add_sys(name, weight, count, len_fn, segs, rad, mat, curl, n_dir, bias, rnd, gravity=(0.0, -0.22, 0.0), taper=0.72):
        if count <= 0: return
        cand = np.where(weight > 0.03)[0]
        if len(cand) == 0: return
        pr = area[cand] * weight[cand]; pr /= pr.sum()
        pick = rng.choice(cand, size=count, replace=True, p=pr)
        pts_all = []; radii_all = []
        for fi in pick:
            r1 = math.sqrt(rng.random()); r2 = rng.random()
            bc = (1 - r1, r1 * (1 - r2), r1 * r2)
            root = a[fi] * bc[0] + b[fi] * bc[1] + c[fi] * bc[2]
            n = navg[fi]
            rv = rng.normal(0.0, 1.0, 3); rv /= max(np.linalg.norm(rv), 1e-9)
            d = n * n_dir + np.array(bias) + rv * rnd
            d /= max(np.linalg.norm(d), 1e-9)
            length = len_fn(rng)
            pts = [root.copy()]; p = root.copy()
            for j in range(segs):
                t = (j + 1) / segs
                c2 = rng.normal(0.0, 1.0, 3) * curl + np.array(gravity) * (0.35 + t)
                d = d + c2 * 0.55; d /= max(np.linalg.norm(d), 1e-9)
                p = p + d * (length / segs); pts.append(p.copy())
            br = rad * (0.78 + 0.45 * rng.random()) * (0.75 + 0.25 * min(1.0, length / 0.0025))
            for j, pt in enumerate(pts):
                pts_all.append((float(pt[0]), float(pt[1]), float(pt[2])))
                radii_all.append(br * (1.0 - taper * (j / segs)))
        cu = bpy.data.hair_curves.new(name); cu.add_curves([segs + 1] * count)
        for i, pt in enumerate(cu.points):
            pt.position = pts_all[i]; pt.radius = radii_all[i]
        cu.materials.append(mat); ob = bpy.data.objects.new(name, cu); sc.collection.objects.link(ob)
        print('CHEST_HAIR', name, count, 'strands x', segs + 1)

    mat_vellus = make_mat('ChestVellus', 0.30, 0.36, 0.52, 0.66, 0.02, 0.35, tint=(0.95, 0.82, 0.68))
    mat_areola = make_mat('AreolaHair', 0.62, 0.40, 0.44, 0.62, 0.03, 0.28)
    mat_term = make_mat('ChestTerminal', 0.72, 0.42, 0.42, 0.60, 0.04, 0.25)

    add_sys('ChestVellus', w_v, vellus_count, lambda r: 0.00026 + 0.00080 * (r.beta(1.6, 2.3) ** 1.1), 3, 0.000016, mat_vellus, 0.24, 0.38, (0.04, -0.58, 0.02), 0.42, gravity=(0.0, -0.16, 0.0), taper=0.68)
    add_sys('AreolaFuzz', w_ar, areola_count, lambda r: 0.0010 + 0.0022 * r.beta(1.5, 2.0), 4, 0.000030, mat_areola, 0.30, 0.62, (0.03, -0.25, 0.0), 0.35, gravity=(0.0, -0.12, 0.0))
    add_sys('ChestTerminal', w_term, 65, lambda r: 0.0017 + 0.0028 * r.beta(1.4, 2.2), 4, 0.000038, mat_term, 0.34, 0.68, (0.03, -0.30, 0.0), 0.35, gravity=(0.0, -0.14, 0.0))

if '--no-hair' not in sys.argv:
    hs = float(os.environ.get('VOXY_CHEST_HAIR_SCALE', '1.0'))
    add_chest_hair(obj, vellus_count=int(2400*hs), areola_count=int(180*hs))

# ---------------- world / lights / background ----------------
ENV = os.environ.get('VOXY_ENV', 'hotel_room_1k.hdr')
if not os.path.isabs(ENV):
    cand_env = os.path.join(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))), 'assets', 'hdr', ENV)
    ENV = cand_env if os.path.exists(cand_env) else os.path.join('/Users/themoretheless/Documents/Sources/voxy/assets/hdr', os.environ.get('VOXY_ENV', 'lythwood_room_1k.hdr'))
ENV_ROT = float(os.environ.get('VOXY_ENV_ROT', '0'))
BG_STRENGTH = float(os.environ.get('VOXY_BG_STRENGTH', '0.55'))
LIGHT_STRENGTH = float(os.environ.get('VOXY_ENV_LIGHT', '0.060'))
USE_ENV_BG = '--studio-bg' not in sys.argv
world = bpy.data.worlds.new('World'); sc.world = world; world.use_nodes = True
wn = world.node_tree.nodes; wl = world.node_tree.links; wn.clear()
wout = wn.new('ShaderNodeOutputWorld'); wbg = wn.new('ShaderNodeBackground')
wtex = wn.new('ShaderNodeTexEnvironment'); wtex.image = bpy.data.images.load(ENV)
wmap = wn.new('ShaderNodeMapping'); wmap.inputs['Rotation'].default_value = (0.0, 0.0, math.radians(ENV_ROT))
wcoord = wn.new('ShaderNodeTexCoord')
wl.new(wcoord.outputs['Generated'], wmap.inputs['Vector']); wl.new(wmap.outputs['Vector'], wtex.inputs['Vector'])
wl.new(wtex.outputs['Color'], wbg.inputs['Color'])
lp = wn.new('ShaderNodeLightPath')
bg_light = wn.new('ShaderNodeBackground'); bg_light.inputs['Color'].default_value = (0.9, 0.82, 0.74, 1.0); bg_light.inputs['Strength'].default_value = LIGHT_STRENGTH
bg_cam = wn.new('ShaderNodeBackground'); bg_cam.inputs['Strength'].default_value = BG_STRENGTH
wl.new(wtex.outputs['Color'], bg_cam.inputs['Color'])
wmix = wn.new('ShaderNodeMixShader')
wl.new(lp.outputs['Is Camera Ray'], wmix.inputs['Fac']); wl.new(bg_light.outputs['Background'], wmix.inputs[1]); wl.new(bg_cam.outputs['Background'], wmix.inputs[2])
wl.new(wmix.outputs['Shader'], wout.inputs['Surface'])

def aim(o, target):
    d = Vector(target) - o.location; o.rotation_euler = d.to_track_quat('-Z','Y').to_euler()
def aim_camera(cam, target, up=(0.0, 1.0, 0.0)):
    eye = cam.location.copy(); f = (Vector(target) - eye).normalized()
    upw = Vector(up).normalized(); right = f.cross(upw).normalized(); upc = right.cross(f).normalized()
    m = Matrix(((right.x, upc.x, -f.x), (right.y, upc.y, -f.y), (right.z, upc.z, -f.z)))
    cam.rotation_euler = m.to_euler()
def area_light(name, loc, target, energy, size, color=(1,1,1), size_y=None):
    ld = bpy.data.lights.new(name,'AREA'); ld.energy=energy; ld.color=color
    ld.shape='RECTANGLE' if size_y else 'DISK'; ld.size=size
    if size_y: ld.size_y=size_y
    ob=bpy.data.objects.new(name,ld); sc.collection.objects.link(ob); ob.location=loc; aim(ob,target); return ob

T = (0.0, 0.365, 0.13)
area_light('Key', (0.72, 0.52, 0.56), T, 13.0, 0.34, (1.0, 0.90, 0.80))
area_light('Fill', (-0.66, 0.34, 0.42), T, 0.58, 0.85, (0.84, 0.90, 1.0))
area_light('Rim', (-0.44, 0.70, 0.08), (0.0, 0.42, 0.10), 5.2, 0.24, (1.0, 0.80, 0.66))
area_light('Bounce', (-0.05, 0.02, 0.58), T, 0.24, 0.55, (1.0, 0.86, 0.76))

# optional dark studio backdrop (enabled with --studio-bg); otherwise the room HDRI is visible
if not USE_ENV_BG:
    bpy.ops.mesh.primitive_plane_add(size=4.0, location=(0, 0.25, -0.45))
    back = bpy.context.object; back.name='Backdrop'
    bmat = bpy.data.materials.new('Backdrop'); bmat.use_nodes = True
    bbsdf = bmat.node_tree.nodes.get('Principled BSDF')
    bbsdf.inputs['Base Color'].default_value = (0.021, 0.019, 0.018, 1)
    bbsdf.inputs['Roughness'].default_value = 0.85
    back.data.materials.append(bmat)

# ---------------- camera ----------------
cam_data = bpy.data.cameras.new('Camera'); cam = bpy.data.objects.new('Camera', cam_data)
sc.collection.objects.link(cam)
if '--eye' in sys.argv or '--target' in sys.argv or '--lens' in sys.argv:
    cam.location = _arg_vec('--eye', (0.075, 0.360, 0.450))
    T = _arg_vec('--target', (-0.005, 0.345, 0.140))
    aim_camera(cam, T)
    cam_data.lens = float(sys.argv[sys.argv.index('--lens')+1]) if '--lens' in sys.argv else 42.0
elif VIEW == 'close':
    if '--right' in sys.argv:
        T = (0.072, 0.365, 0.147)
        cam.location = (0.020, 0.382, 0.430)
    else:
        T = (-0.072, 0.365, 0.147)
        cam.location = (-0.020, 0.382, 0.430)
    aim_camera(cam, T)
    cam_data.lens = 85.0
else:
    cam.location = (0.105, 0.395, 0.475)
    aim_camera(cam, T)
    cam_data.lens = 41.5
cam_data.sensor_width = 36.0
cam_data.clip_start = 0.01; cam_data.clip_end = 20.0
cam_data.dof.use_dof = True
cam_data.dof.focus_distance = (Vector(cam.location) - Vector(T)).length
cam_data.dof.aperture_fstop = float(sys.argv[sys.argv.index('--fstop')+1]) if '--fstop' in sys.argv else 3.8
cam_data.dof.aperture_blades = 7
sc.camera = cam

sc.render.engine='CYCLES'
prefs = bpy.context.preferences.addons['cycles'].preferences
prefs.compute_device_type='METAL'; prefs.get_devices()
for d in prefs.devices: d.use = (d.type == 'METAL')
sc.cycles.device='GPU'; sc.cycles.samples=SAMPLES; sc.cycles.use_denoising=True
sc.cycles.max_bounces=8; sc.cycles.diffuse_bounces=4; sc.cycles.glossy_bounces=6
sc.cycles.transmission_bounces=6; sc.cycles.transparent_max_bounces=8
sc.cycles.use_adaptive_sampling=True; sc.cycles.adaptive_threshold=0.015
sc.render.resolution_x=RES_X; sc.render.resolution_y=RES_Y; sc.render.resolution_percentage=100
sc.render.image_settings.file_format='PNG'; sc.render.image_settings.color_mode='RGB'; sc.render.image_settings.color_depth='16'
sc.view_settings.view_transform='AgX'; sc.view_settings.look='None'; sc.view_settings.exposure=float(os.environ.get('VOXY_EXPOSURE', '0.17'))
sc.render.film_transparent=False; sc.render.filepath=OUT
print('RENDER_START', MESH, RES_X, RES_Y, SAMPLES, flush=True)
bpy.ops.render.render(write_still=True)
print('RENDER_DONE', OUT, round(time.time()-t0,2), flush=True)
