import json, numpy as np, math

SRC='/private/tmp/voxy-photoreal/mesh/female_vulva_patch.json'
OUT='/private/tmp/voxy-photoreal/mesh/female_vulva_natural.json'
d=json.load(open(SRC))
p=np.array(d['positions'],dtype=np.float64).reshape(193,129,3)
ton=np.array(d['tones'],dtype=np.float64).reshape(193,129,3)
wet=np.array(d['wet'],dtype=np.float64).reshape(193,129)
rough=np.array(d['rough'],dtype=np.float64).reshape(193,129)

def gauss_blur(a, sigma):
    r=int(max(1,round(3*sigma))); xs=np.arange(-r,r+1); k=np.exp(-0.5*(xs/sigma)**2); k/=k.sum()
    out=a.copy()
    for axis in (0,1):
        pad=[(0,0),(0,0),(0,0)]; pad[axis]=(r,r)
        ap=np.pad(out,pad,mode='edge'); acc=np.zeros_like(out)
        for i,w in enumerate(k):
            sl=[slice(None),slice(None)]; sl[axis]=slice(i,i+out.shape[axis]); acc+=w*ap[tuple(sl)]
        out=acc
    return out

def smooth(a,b,x):
    t=np.clip((x-a)/(b-a),0,1); return t*t*(3-2*t)

P=p.copy()
base=gauss_blur(P, 6.0)
X=P[:,:,0]; Z=P[:,:,2]
# feature ellipse masks (rest x,z coordinates)
r_int = np.sqrt((X/0.0042)**2 + ((Z-0.0220)/0.0068)**2)
r_ure = np.sqrt((X/0.0019)**2 + ((Z-0.0365)/0.0024)**2)
r_clit = np.sqrt((X/0.0052)**2 + ((Z-0.0448)/0.0060)**2)
m_int = smooth(1.35, 0.72, r_int)
m_ure = smooth(1.30, 0.65, r_ure)
m_clit = smooth(1.35, 0.70, r_clit)
# flatten the exaggerated procedural relief toward a smooth anatomical base
P += (base - P) * (0.78*m_clit + 0.90*m_ure + 0.92*m_int)[:,:,None]
# gentle clitoral glans mound (outward = -Y)
P[:,:,0] *= (1.0 - 0.14 * m_clit)
P[:,:,1] += 0.00145 * m_clit  # push the bulky procedural hood inward
P[:,:,1] -= 0.00092 * np.exp(-((X/0.0019)**2 + ((Z-0.0448)/0.0024)**2))  # expose clitoral glans
# soft transverse prepuce folds over the hood
hood_wr = np.exp(-((Z-0.0462)/0.0028)**2) * (1.0 - smooth(0.0030, 0.0055, np.abs(X)))
P[:,:,1] -= 0.00014 * np.sin((Z-0.044)*1900.0 + 0.9*np.sin(X*650.0)) * hood_wr
P[:,:,1] += 0.00016 * hood_wr
# pass 47: soften the regular pleated fan of the prepuce rim; replace with irregular,
# asymmetric folds (hood rim z≈0.048)
hood_rim = np.exp(-((Z-0.0482)/0.0022)**2) * (1.0 - smooth(0.0030,0.0058,np.abs(X)))
Pb = gauss_blur(P, 2.6)
P += (Pb - P) * (0.62*hood_rim)[:,:,None]
P[:,:,1] -= 0.00024 * np.sin(X*980.0 + 2.4*np.sin(Z*380.0 + 0.6) + 0.7) * hood_rim
P[:,:,1] -= 0.00012 * np.sin(Z*1250.0 + 1.1*np.sin(X*520.0)) * hood_rim
# soft vaginal introitus: shallow dimple with subtle radial mucosal folds
theta = np.arctan2(X/0.0042, (Z-0.0220)/0.0068)
irr = 1.0 + 0.06*np.sin(5.0*theta + 0.9) + 0.035*np.sin(9.0*theta + 2.1)
dimple = 0.0021 * np.exp(-(r_int/(0.40*irr))**2)
fold = 0.00042 * np.sin(11.0*theta + 2.0*np.sin(r_int*8.0) + 1.2) * np.exp(-((r_int-0.68)/0.27)**2)
P[:,:,1] += dimple
P[:,:,1] += fold * (0.4+0.6*m_int)
tags = 0.00026 * np.maximum(np.sin(7.0*theta + 0.6), 0.0)**2 * np.exp(-((r_int-0.85)/0.20)**2)
P[:,:,1] -= tags * (0.5 + 0.5*np.sin(3.0*theta + 1.0))
# urethral meatus dimple
P[:,:,1] += 0.00052 * np.exp(-(r_ure/0.40)**2)
P[:,:,1] -= 0.00018 * np.exp(-((np.abs(X)-0.00110)/0.00045)**2 - ((Z-0.0365)/0.0016)**2)
# subtle labia minora asymmetry and soft lower folds
asym = 0.00048 * np.sin((Z-0.018)*205.0 + 0.7) * np.exp(-((Z-0.028)/0.014)**2) * (X/0.004)
P[:,:,0] += asym * (1.0 + 0.4*np.tanh(X/0.003))
P[:,:,1] += 0.00030 * np.sin(Z*260.0 + 1.1) * np.exp(-((Z-0.030)/0.012)**2) * np.exp(-((np.abs(X)-0.0045)/0.0035)**2)
# left/right minora crest asymmetry: slightly fuller left fold, flatter right
P[:,:,1] -= 0.00038 * np.tanh((-X)/0.0025) * np.exp(-((Z-0.028)/0.012)**2) * np.exp(-((np.abs(X)-0.0038)/0.0022)**2)

# gentle minora edge folds / sulcus / perineal raphe (small amplitudes; reference-informed)
minora_v = smooth(0.008, 0.014, Z) * (1.0 - smooth(0.0392, 0.0430, Z))
minora_phase = np.clip((Z - 0.008) / 0.035, 0.0, 1.0)
minora_arch = np.maximum(np.sin(np.pi * minora_phase), 0.0) ** 1.05
minora_center_x = 0.0013 + 0.0032 * minora_arch
minora_sigma = 0.00095 + 0.00028 * minora_arch
minora_dist = (np.abs(X) - minora_center_x) / minora_sigma
m_edge_soft = np.exp(-((minora_dist - 1.05) / 0.50)**2) * minora_v
folds_m = np.sin((Z - 0.009) * (2*np.pi/0.00255) + 1.8*np.sin(X*430.0 + 0.5) + 0.7*np.sin(Z*1300.0))
P[:,:,1] -= 0.00023 * folds_m * m_edge_soft * (0.55 + 0.45*minora_arch)
P[:,:,0] += 0.00020 * np.sin(Z*1250.0 + 0.8*np.sin(X*380.0)) * m_edge_soft * (X/np.maximum(np.abs(X), 1e-9))
sulcus = np.exp(-((np.abs(X) - (minora_center_x + 2.05*minora_sigma)) / 0.00115)**2) * smooth(0.009, 0.014, Z) * (1.0 - smooth(0.039, 0.044, Z))
P[:,:,1] += 0.00022 * sulcus
P[:,:,1] -= 0.00030 * np.exp(-(X/0.0012)**2) * smooth(0.006, -0.004, Z) * (1.0 - smooth(-0.040, -0.026, Z))
P[:,:,1] -= 0.00010 * np.sin(Z*760.0 + 0.7) * smooth(0.002, -0.006, Z) * np.exp(-((np.abs(X)-0.0045)/0.0030)**2)

# ---- pass 3: resting/partially closed vulva (reference V1/V3); less gaping, softer relief ----
base_y=gauss_blur(P,6.0)[:,:,1]
m_close = smooth(0.0025, 0.0055, np.abs(X)) * (1.0 - smooth(0.0085, 0.0115, np.abs(X))) * smooth(0.008, 0.014, Z) * (1.0 - smooth(0.041, 0.046, Z))
P[:,:,0] *= (1.0 - 0.42*m_close)                 # adduct labia minora toward midline
P[:,:,1] = base_y + (P[:,:,1]-base_y)*(1.0 - 0.45*m_close)  # flatten the deep balloon-like relief
P[:,:,0] *= (1.0 - 0.20*m_clit)                  # narrower prepuce
# soften the interlabial sulcus slightly so it doesn't read as a cut-out groove
P[:,:,1] += 0.00055 * np.exp(-((np.abs(X)-0.0060)/0.0014)**2) * smooth(0.007, 0.013, Z) * (1.0 - smooth(0.038, 0.046, Z))

# pass 4 test: define labia minora petals/midline cleft; shorten prepuce
X2=P[:,:,0]; Z2=P[:,:,2]
petal_env = smooth(0.010, 0.014, Z2) * (1.0 - smooth(0.038, 0.043, Z2))
P[:,:,1] += 0.00115 * np.exp(-(X2/0.00070)**2) * petal_env
P[:,:,1] -= 0.00085 * np.exp(-((np.abs(X2)-0.00155)/0.00068)**2) * petal_env
P[:,:,2] = 0.0448 + (P[:,:,2]-0.0448)*(1.0 - 0.36*m_clit)

# pass 16 test: labia minora free-edge frills + longitudinal folds (less smooth petal edges)
Xp=P[:,:,0]; Zp=P[:,:,2]
env_e = smooth(0.011, 0.016, Zp) * (1.0 - smooth(0.036, 0.042, Zp))
edge_w = np.exp(-((np.abs(Xp) - (0.0019 + 0.0011*np.sin((Zp-0.010)*95.0))) / 0.0016)**2) * env_e
# pass 49: less regular, softer minora free-edge frills — warped phase + slightly lower amplitude
# so the pale ruffle edges no longer read as a repeating sine wave
ph1 = (Zp-0.010)*590.0 + 1.7*np.sin(Zp*1370.0 + 0.4) + 1.15*np.sin(Xp*2100.0 + Zp*430.0 + 0.9)
ph2 = (Zp-0.010)*410.0 + 2.0*np.sin(Zp*1010.0 + 1.3) + 0.9*np.sin(Xp*1700.0 + 0.3)
ph3 = (Zp-0.010)*310.0 + 0.6 + 0.85*np.sin(Xp*950.0 + Zp*520.0)
P[:,:,1] -= 0.00027 * np.sin(ph1) * edge_w
P[:,:,0] += 0.00027 * np.sin(ph2) * edge_w * np.sign(Xp + 1e-12)
P[:,:,1] += 0.00014 * np.sin(ph3) * edge_w

# pass 5 test: soft inguinal/outer skin creases + baked stubble dots
Ax2=np.abs(P[:,:,0]); Z2=P[:,:,2]
m_outer = smooth(0.0098, 0.0118, Ax2) * (1.0 - smooth(0.0142, 0.0164, Ax2)) * smooth(0.004, 0.010, Z2) * (1.0 - smooth(0.042, 0.052, Z2))
P[:,:,1] += (0.00085*np.sin(Z2*150.0 + Ax2*95.0 + 0.6) + 0.00045*np.sin(Z2*265.0 - Ax2*140.0 + 1.9)) * m_outer

# pass 15 test: soft outer-labia fullness + gentle mons pubis convexity (less flat board)
Xl=np.abs(P[:,:,0]); Zl=P[:,:,2]
m_lip = np.exp(-((Xl-0.0112)/0.0026)**2) * smooth(0.004, 0.011, Zl) * (1.0 - smooth(0.040, 0.051, Zl))
P[:,:,1] -= 0.00110 * m_lip
m_mons = np.exp(-((P[:,:,0]/0.0135)**2 + ((Zl-0.056)/0.0135)**2))
P[:,:,1] -= 0.00135 * m_mons

# pass 6: tone down / flatten the anal rosette (visible only in full-body context; outside close-up frame)
X2a=np.abs(P[:,:,0]); Z2a=P[:,:,2]
m_anal = smooth(-0.010, -0.020, Z2a) * (1.0 - smooth(0.0055, 0.0110, X2a))
P += (base - P) * (0.72*m_anal)[:,:,None]

# ---- pass 81: real mucosal / glans micro-relief (sculpted; normals recomputed below) ----
Xg = P[:, :, 0]; Zg = P[:, :, 2]; Ag = np.abs(Xg)
# glans clitoris cobblestone (z≈0.043–0.047, |x|<0.0022)
m_glans = np.exp(-((Xg / 0.0022) ** 2 + ((Zg - 0.0448) / 0.0024) ** 2))
rngv = np.random.default_rng(811)
for _ in range(24):
    gx = rngv.normal(0.0, 0.00075); gz = 0.0448 + rngv.normal(0.0, 0.00095)
    sgx = rngv.uniform(0.00024, 0.00044); sgz = rngv.uniform(0.00042, 0.00066)
    P[:, :, 1] -= rngv.uniform(0.00007, 0.00014) * np.exp(-(((Xg - gx) / sgx) ** 2 + ((Zg - gz) / sgz) ** 2)) * m_glans
# vestibular papillae / mucosal cobbles along the inner labia / vestibule (z 0.014–0.040)
m_vest = smooth(0.011, 0.015, Zg) * (1.0 - smooth(0.037, 0.041, Zg)) * smooth(0.0006, 0.0016, Ag) * (1.0 - smooth(0.0062, 0.0082, Ag))
m_vest *= (1.0 - 0.85 * smooth(1.0, 0.72, r_int))  # skip the introitus itself
for _ in range(120):
    px = rngv.uniform(0.0012, 0.0080) * rngv.choice([-1.0, 1.0])
    pz = rngv.uniform(0.0140, 0.0405)
    sgx = rngv.uniform(0.00024, 0.00046); sgz = rngv.uniform(0.00046, 0.00076)
    amp = rngv.uniform(0.00009, 0.00019)
    P[:, :, 1] -= amp * np.exp(-(((Xg - px) / sgx) ** 2 + ((Zg - pz) / sgz) ** 2)) * m_vest
# inner-labia longitudinal ridges (wavy, in x), 0.05–0.09 mm
warp_x = 1.6 * np.sin(Zg * 430.0 + 0.7) + 0.8 * np.sin(Zg * 870.0 + 2.1)
m_ridge = smooth(0.012, 0.017, Zg) * (1.0 - smooth(0.038, 0.042, Zg)) * smooth(0.0010, 0.0020, Ag) * (1.0 - smooth(0.0065, 0.0085, Ag))
P[:, :, 1] -= 0.000075 * (0.5 + 0.5 * np.cos(Xg * 2450.0 + warp_x)) * m_ridge
# fine hood/prepuce wrinkles
m_hoodw = np.exp(-((Zg - 0.0505) / 0.0022) ** 2) * (1.0 - smooth(0.0032, 0.0060, Ag))
P[:, :, 1] -= 0.000070 * np.sin(Xg * 2200.0 + 1.4 * np.sin(Zg * 610.0 + 0.4) + 0.6) * m_hoodw
# fine outer-labia skin crepe (subtle; shader pores remain)
m_crepe = smooth(0.0090, 0.0110, Ag) * (1.0 - smooth(0.0140, 0.0158, Ag)) * smooth(0.006, 0.011, Zg) * (1.0 - smooth(0.039, 0.045, Zg))
P[:, :, 1] -= 0.000055 * np.sin(Xg * 1500.0 + 1.3 * np.sin(Zg * 240.0 + 0.3) + Zg * 180.0) * m_crepe

# ---- pass 84: sharper glans/hood definition + crisp minora edge/sulcus ----
Xq = P[:, :, 0]; Zq = P[:, :, 2]; Aq = np.abs(Xq)
# glans clitoris: stronger exposed button (outward = -Y) + coronal sulcus ring
g_expo = np.exp(-((Xq / 0.0018) ** 2 + ((Zq - 0.0446) / 0.0022) ** 2))
P[:, :, 1] -= 0.00055 * g_expo
gr = np.sqrt((Xq / 0.0038) ** 2 + ((Zq - 0.0446) / 0.0042) ** 2)
P[:, :, 1] += 0.00040 * np.exp(-((gr - 1.0) / 0.30) ** 2) * (1.0 - smooth(0.0055, 0.0070, Aq))
# hood/prepuce arch above the glans + groove between hood and glans
hood_arch = np.exp(-((Xq / 0.0042) ** 2 + ((Zq - 0.0508) / 0.0024) ** 2))
P[:, :, 1] -= 0.00042 * hood_arch
P[:, :, 1] += 0.00030 * np.exp(-((Xq / 0.0040) ** 2 + ((Zq - 0.0478) / 0.0012) ** 2))
# frenulum folds from glans down along the inner labia
fren = np.exp(-(((Aq - 0.0017) / 0.0008) ** 2 + ((Zq - 0.0418) / 0.0022) ** 2))
P[:, :, 1] -= 0.00030 * fren * (0.75 + 0.25 * np.sin(Zq * 900.0 + 0.4))
# crisper minora free-edge fold + deeper sulcus next to the edge
minora_v2 = smooth(0.008, 0.014, Zq) * (1.0 - smooth(0.0392, 0.0430, Zq))
minora_phase2 = np.clip((Zq - 0.008) / 0.035, 0.0, 1.0)
minora_arch2 = np.maximum(np.sin(np.pi * minora_phase2), 0.0) ** 1.05
minora_center_x2 = 0.0013 + 0.0032 * minora_arch2
minora_sigma2 = 0.00095 + 0.00028 * minora_arch2
minora_dist2 = (Aq - minora_center_x2) / minora_sigma2
m_edge2 = np.exp(-((minora_dist2 - 1.05) / 0.46) ** 2) * minora_v2
folds2 = np.sin((Zq - 0.009) * (2 * np.pi / 0.00255) + 1.8 * np.sin(Xq * 430.0 + 0.5) + 0.7 * np.sin(Zq * 1300.0))
P[:, :, 1] -= 0.00010 * folds2 * m_edge2
m_sul2 = np.exp(-((Aq - (minora_center_x2 + 2.05 * minora_sigma2)) / 0.00110) ** 2) * smooth(0.009, 0.014, Zq) * (1.0 - smooth(0.039, 0.044, Zq))
P[:, :, 1] += 0.00016 * m_sul2
# stronger outer-labia crepe (subtle)
m_crepe2 = smooth(0.0090, 0.0110, Aq) * (1.0 - smooth(0.0140, 0.0158, Aq)) * smooth(0.006, 0.011, Zq) * (1.0 - smooth(0.039, 0.045, Zq))
P[:, :, 1] -= 0.000030 * np.sin(Xq * 1300.0 + 1.1 * np.sin(Zq * 270.0 + 0.8) + Zq * 330.0) * m_crepe2

# ---- pass 86: asymmetric minora fullness, stronger outer-face rugae, finer irregular hood folds ----
Xw = P[:, :, 0]; Zw = P[:, :, 2]; Aw = np.abs(Xw)
m_labv = smooth(0.010, 0.014, Zw) * (1.0 - smooth(0.038, 0.043, Zw))
m_left = m_labv * np.exp(-((Aw - 0.0035) / 0.0018) ** 2) * (Xw < 0)
m_right = m_labv * np.exp(-((Aw - 0.0035) / 0.0018) ** 2) * (Xw >= 0)
# left labium minus slightly fuller / more protruding, right slightly flatter (natural asymmetry)
P[:, :, 1] -= 0.00028 * m_left
P[:, :, 1] += 0.00016 * m_right
P[:, :, 0] -= 0.00022 * m_left
P[:, :, 0] += 0.00014 * m_right
# stronger longitudinal rugae on the inner labia, amplitude modulated along z
warp_w = 1.6 * np.sin(Zw * 430.0 + 0.7) + 0.8 * np.sin(Zw * 870.0 + 2.1)
m_rugae = smooth(0.012, 0.017, Zw) * (1.0 - smooth(0.038, 0.042, Zw)) * smooth(0.0010, 0.0020, Aw) * (1.0 - smooth(0.0065, 0.0085, Aw))
P[:, :, 1] -= 0.000050 * (0.5 + 0.5 * np.cos(Xw * 2450.0 + warp_w)) * m_rugae * (0.7 + 0.3 * np.sin(Zw * 620.0 + 0.4))
# finer irregular transverse folds near the hood rim, asymmetric
hood_rim2 = np.exp(-((Zw - 0.0482) / 0.0026) ** 2) * (1.0 - smooth(0.0030, 0.0058, Aw))
P[:, :, 1] -= 0.000085 * np.sin(Xw * 1300.0 + 1.35 * np.sin(Zw * 520.0 + 0.2) + 0.9 + 0.5 * np.sign(Xw)) * hood_rim2

# ---- pass 87: thinner, irregularly fringed minora free edges (less tubular) ----
Xx = P[:, :, 0]; Zx = P[:, :, 2]; Ax = np.abs(Xx)
ph87 = np.clip((Zx - 0.008) / 0.035, 0.0, 1.0)
arch87 = np.maximum(np.sin(np.pi * ph87), 0.0) ** 1.05
cx87 = 0.0013 + 0.0032 * arch87
sg87 = 0.00095 + 0.00028 * arch87
m_edge87 = np.exp(-((np.abs(Xx) - cx87) / (1.55 * sg87)) ** 2) * smooth(0.011, 0.016, Zx) * (1.0 - smooth(0.036, 0.042, Zx))
# compress toward the midline only the edge band -> thinner flaps
P[:, :, 0] = P[:, :, 0] * (1.0 - 0.085 * m_edge87)
# small irregular fringe / notch modulation of the edge along z
P[:, :, 0] += (0.00013 * np.sin(Zx * 560.0 + 1.5 * np.sin(Zx * 210.0 + 0.3) + 0.8 * np.sin(Ax * 900.0)) + 0.00006 * np.sin(Zx * 990.0 + 1.1)) * m_edge87 * np.sign(Xx + 1e-12)
P[:, :, 1] -= 0.00006 * np.sin(Zx * 720.0 + 0.9 * np.sin(Ax * 1100.0 + 0.4) + 0.5) * m_edge87

# recompute normals
du=np.zeros_like(P); dv=np.zeros_like(P)
dv[1:-1,:,:]=P[2:,:,:]-P[:-2,:,:]; dv[0,:,:]=P[1,:,:]-P[0,:,:]; dv[-1,:,:]=P[-1,:,:]-P[-2,:,:]
du=np.roll(P,-1,axis=1)-np.roll(P,1,axis=1)
N=np.cross(dv,du); N/=np.maximum(np.linalg.norm(N,axis=2,keepdims=True),1e-12)
# orientation to match old normals
oldn=np.array(d['normals'],dtype=np.float64).reshape(193,129,3)
if np.mean(np.sum(N*oldn,axis=2))<0: N=-N
# light normal smoothing
for _ in range(2):
    k=gauss_blur(N, 0.8); N=k/np.maximum(np.linalg.norm(k,axis=2,keepdims=True),1e-12)

# tone: slightly desaturate, lift, keep mucosal hue, warm the skin slightly
def sstep(a,b,x):
    t=np.clip((x-a)/(b-a),0,1); return t*t*(3-2*t)
lum=ton.mean(axis=2,keepdims=True)
ton2=np.clip((lum + 0.86*(ton-lum))*1.06, 0, 1)
ton2[...,0]*=1.03; ton2[...,2]*=0.94
noise = 0.5+0.5*np.sin(X*900.0+1.3*np.sin(Z*700.0))*np.sin(Z*800.0+0.6)
ton2 *= (0.93 + 0.11*noise)[:,:,None]
# tone-space masks
m_int = smooth(1.35, 0.72, r_int)
m_ure = smooth(1.35, 0.62, r_ure)
m_inner = np.exp(-(minora_dist / 0.85) ** 2) * minora_v
m_min = np.exp(-(minora_dist / 1.55) ** 2) * minora_v
m_edge = np.exp(-((minora_dist - 1.05) / 0.55) ** 2) * minora_v
# perineal/perianal warm hyperpigmentation (V1/V2/V4)
per_mask = np.clip(sstep(0.018, 0.004, Z) * (0.55 + 0.45*sstep(0.004, 0.010, np.abs(X))), 0, 1)
ton2 = ton2*(1-per_mask[:,:,None]*0.28) + np.array([0.37,0.23,0.19])[None,None,:]*(per_mask[:,:,None]*0.28)
# darker rose-brown free edges of minora
edge_pig = np.clip(m_edge * 0.36, 0, 1)
ton2 = ton2*(1-edge_pig[:,:,None]) + np.array([0.30,0.085,0.095])[None,None,:]*edge_pig[:,:,None]
# richer mucosa with subtle mottling
muc_mask = np.clip(m_inner*0.60 + m_min*0.22, 0, 1)
muc_var = 0.5+0.5*np.sin(X*1700.0 + 2.0*np.sin(Z*1100.0)+0.8)*np.sin(Z*1500.0+1.3)
ton2 = ton2*(1-muc_mask[:,:,None]*0.19) + np.array([0.50,0.12,0.14])[None,None,:]*(muc_mask[:,:,None]*0.19)
ton2 *= (1.0 + 0.09*(muc_var-0.5)*muc_mask)[:,:,None]
patch_var = 0.5+0.5*np.sin(X*520.0 + 1.1*np.sin(Z*390.0)+0.4)*np.sin(Z*430.0 + 0.7)
pale_m = np.clip((patch_var-0.55)*1.6, 0, 1) * muc_mask
ton2 = ton2*(1-pale_m[:,:,None]*0.32) + np.array([0.62,0.22,0.23])[None,None,:]*(pale_m[:,:,None]*0.32)
# small pink urethral meatus, not black
um = np.clip(m_ure*0.80, 0, 1)
ton2 = ton2*(1-um[:,:,None]) + np.array([0.62,0.22,0.24])[None,None,:]*um[:,:,None]
# warm rose introitus rim
rim = np.clip(np.exp(-((r_int-0.82)/0.30)**2)*0.42, 0, 1)
ton2 = ton2*(1-rim[:,:,None]) + np.array([0.42,0.095,0.12])[None,None,:]*rim[:,:,None]
# a few Fordyce-like pale papules on inner minora/vestibule
rng2 = np.random.default_rng(20261216)
ford = np.zeros_like(X)
for _ in range(22):
    fx = rng2.uniform(-0.0060, 0.0060); fz = rng2.uniform(0.0115, 0.0410); sr = rng2.uniform(0.00016, 0.00030)
    ford += np.exp(-(((X-fx)/sr)**2 + ((Z-fz)/sr)**2))
ford = np.clip(ford, 0, 1) * (0.35 + 0.65*m_min)
fm = np.clip(ford*0.55, 0, 1)
ton2 = ton2*(1-fm[:,:,None]) + np.array([0.62,0.30,0.25])[None,None,:]*fm[:,:,None]
# rose/brown hood pigmentation instead of a pale bulbous tube
hood_m = np.exp(-((Z-0.0458)/0.0032)**2) * (1.0 - smooth(0.0028, 0.0055, np.abs(X)))
hood_m = np.clip(hood_m*0.42, 0, 1)
ton2 = ton2*(1-hood_m[:,:,None]) + np.array([0.52,0.155,0.17])[None,None,:]*hood_m[:,:,None]
# a few small asymmetric moles/freckles on outer labia/mons
for mx,mz,mr,mh in [(-0.0112,0.0455,0.00075,0.72),(0.0108,0.0335,0.00062,0.62),(-0.0078,0.0125,0.00055,0.55),(0.0128,0.0560,0.00070,0.60)]:
    mm = np.exp(-(((X-mx)/mr)**2 + ((Z-mz)/mr)**2))
    ton2 = ton2*(1-mm[:,:,None]*mh) + np.array([0.16,0.075,0.055])[None,None,:]*(mm[:,:,None]*mh)
# subtle follicular/stubble mottling
foll = 0.5+0.5*np.sin(X*2600.0+1.7*np.sin(Z*2200.0))*np.sin(Z*2400.0+0.4)
outer = sstep(0.0045,0.009, np.abs(X)) * sstep(0.004,0.010,Z)
ton2 *= (1.0 - 0.07*foll*outer)[:,:,None]
# pass 3: pale rose resting mucosa instead of deep red leaf; lift + desaturate pink areas
muc_all = np.clip(m_inner*0.50 + m_min*0.32 + m_int*0.40 + m_edge*0.28, 0, 1)
_l = ton2.mean(axis=2, keepdims=True)
_desat = _l + (ton2 - _l) * 0.80
_lift = np.clip(_desat * 1.08 + 0.012, 0, 1)
ton2 = ton2*(1-muc_all[:,:,None]*0.42) + _lift*(muc_all[:,:,None]*0.42)
# pass 5 test tone: subtle crease shadow + baked stubble/follicle dots on outer hair zone
crease = 0.5 + 0.5*np.sin(Z2*150.0 + Ax2*95.0 + 0.6)
ton2 *= (1.0 - 0.07*(crease*m_outer))[:,:,None]
rng3 = np.random.default_rng(7)
dots = np.zeros_like(X)
for _ in range(190):
    sx = rng3.uniform(-0.0110, 0.0110); sz = rng3.uniform(0.003, 0.056); sr = rng3.uniform(0.00013, 0.00028)
    if abs(sx) < 0.0055:
        sx = (0.0062 + 0.004*rng3.random()) * (1 if sx >= 0 else -1)
    dots += np.exp(-(((X2 - sx)/sr)**2 + ((Z2 - sz)/sr)**2))
dots = np.clip(dots, 0, 1)
ton2 *= (1.0 - 0.20*dots[:,:,None])
# pass 6: muted dark brown anal/perineal tone instead of bright red rosette
m_anal_t = np.clip(smooth(-0.012, -0.023, Z) * (1.0 - smooth(0.004, 0.010, np.abs(X))), 0, 1)
ton2 = ton2*(1.0 - 0.68*m_anal_t[:,:,None]) + np.array([0.22, 0.10, 0.085])[None,None,:]*(0.68*m_anal_t[:,:,None])
# pass 16 test tone: rose free-edge tint on minora
Xe=np.abs(P[:,:,0]); Ze=P[:,:,2]
m_et = np.exp(-((Xe-0.0026)/0.0017)**2) * smooth(0.011, 0.016, Ze) * (1.0 - smooth(0.036, 0.043, Ze))
ton2 = ton2*(1.0 - 0.16*m_et[:,:,None]) + np.array([0.76, 0.40, 0.39])[None,None,:]*(0.16*m_et[:,:,None])
# pass 15 test tone: soft sulcus and outer groin-crease shading for depth
X3=np.abs(P[:,:,0]); Z3=P[:,:,2]
m_sul = np.exp(-((X3-0.0064)/0.0015)**2) * smooth(0.008, 0.013, Z3) * (1.0 - smooth(0.038, 0.047, Z3))
m_oc = np.exp(-((X3-0.0134)/0.0013)**2) * smooth(0.002, 0.008, Z3) * (1.0 - smooth(0.040, 0.050, Z3))
ton2 *= (1.0 - 0.10*m_sul - 0.09*m_oc)[:,:,None]
# pass 23 test: sparse small moles/freckles on outer skin
for mx, mz, mr, mh in [(0.0118, 0.0315, 0.00075, 0.38), (-0.0102, 0.0465, 0.00065, 0.32), (0.0141, 0.0112, 0.00090, 0.30), (-0.0132, 0.0205, 0.00058, 0.26), (0.0068, 0.0512, 0.00060, 0.24), (-0.0078, 0.0085, 0.00070, 0.28)]:
    ton2 *= (1.0 - mh * np.exp(-(((X - mx) / mr) ** 2 + ((Z - mz) / mr) ** 2)))[:,:,None]
wet2=np.clip(wet*0.95 + 0.08*m_int + 0.07*m_inner, 0, 1)
rough2=np.clip(rough + 0.02 - 0.06*wet2, 0.11, 0.65)

doc=dict(d)
doc['positions']=P.reshape(-1,3).tolist()
doc['normals']=N.reshape(-1,3).tolist()
doc['tones']=np.clip(ton2,0,1).reshape(-1,3).tolist()
doc['wet']=wet2.reshape(-1).tolist()
doc['rough']=rough2.reshape(-1).tolist()
doc['source']='female_pelvic 129x193 grid -> pass 3 resting vulva: adducted/flattened minora, softer relief, narrower hood, pale rose mucosa, folds/sulcus/raphe, Fordyce/moles'
json.dump(doc,open(OUT,'w'))
print('wrote',OUT,len(doc['positions']))
