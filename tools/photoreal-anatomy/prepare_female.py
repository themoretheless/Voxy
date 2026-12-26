import json, numpy as np, math, os, sys

SRC_NEUTRAL = '/private/tmp/voxy-photoreal/mesh/female_orig_neutral.json'
SRC_COLD = '/private/tmp/voxy-photoreal/mesh/female_orig_cold.json'
OUT_DIR = '/private/tmp/voxy-photoreal/mesh'

def smooth(a, b, x):
    t = np.clip((x - a) / (b - a), 0.0, 1.0)
    return t * t * (3.0 - 2.0 * t)

def smoother(a, b, x):
    t = np.clip((x - a) / (b - a), 0.0, 1.0)
    return t * t * t * (t * (t * 6.0 - 15.0) + 10.0)

def srgb_to_lin(c):
    c = np.asarray(c, dtype=np.float64)
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)

def lin(c):
    return srgb_to_lin(np.array(c, dtype=np.float64))

def vertex_normals(P, faces, weld=True):
    fn = np.cross(P[faces[:,1]] - P[faces[:,0]], P[faces[:,2]] - P[faces[:,0]])
    vn = np.zeros_like(P)
    for k in range(3):
        np.add.at(vn, faces[:,k], fn)
    vn /= np.maximum(np.linalg.norm(vn, axis=1, keepdims=True), 1e-12)
    if weld:
        # body mesh has duplicated vertices along UV/normal seams; weld by position
        # so recomputed normals stay continuous across seams
        key = np.round(P / 2e-6).astype(np.int64)
        _, inv = np.unique(key, axis=0, return_inverse=True)
        acc = np.zeros((inv.max() + 1, 3), dtype=np.float64)
        np.add.at(acc, inv, vn)
        acc /= np.maximum(np.linalg.norm(acc, axis=1, keepdims=True), 1e-12)
        vn = acc[inv]
    return vn

def make_pelvis(src):
    d = json.load(open(src))
    p = np.array(d['positions'], dtype=np.float64)
    uv = np.array(d['uv'], dtype=np.float64)
    idx = np.array(d['indices'], dtype=np.uint32).reshape(-1, 3)
    n = np.array(d['normals'], dtype=np.float64)
    mc = np.array(d['material_coordinates'], dtype=np.float64)
    tri = p[idx]
    box = (np.abs(tri[:, :, 0]).max(1) < 0.20) & (tri[:, :, 1].min(1) > -0.24) & (tri[:, :, 1].max(1) < 0.03) & (tri[:, :, 2].min(1) > -0.15) & (tri[:, :, 2].max(1) < 0.12)
    faces = idx[box]
    used = np.unique(faces)
    remap = -np.ones(len(p), dtype=np.int64)
    remap[used] = np.arange(len(used))
    faces_r = remap[faces].astype(np.uint32)
    P = p[used]; UV = uv[used]; N = n[used]; MC = mc[used]
    V = len(P)

    patch = (UV[:, 0] >= -1.145) & (UV[:, 0] <= -1.035)
    x = P[:, 0]; y = P[:, 1]; z = P[:, 2]
    ax = np.abs(x)

    # ---------- exact wetness/roughness from UV metadata on the pelvic patch ----------
    wet = np.clip((-1.04 - UV[:, 0]) / 0.10, 0.0, 1.0)
    rough = np.clip(UV[:, 1], 0.13, 0.65)
    wet = np.where(patch, wet, 0.0)
    rough = np.where(patch, rough, 0.55)

    # ---------- tissue tone ported from female_pelvic.rs (sRGB -> linear) ----------
    skin_base = lin([0.86, 0.71, 0.63])
    labia_majora_tone = lin([0.80, 0.60, 0.52])
    minora_edge = lin([0.62, 0.37, 0.40])
    minora_inner = lin([0.81, 0.47, 0.51])
    clit_tone = lin([0.86, 0.46, 0.50])
    vest_tone = lin([0.82, 0.45, 0.50])
    urethra_tone = lin([0.86, 0.42, 0.48])
    vag_sph_tone = lin([0.78, 0.36, 0.43])
    vag_prol_crimson = lin([0.85, 0.25, 0.34])
    vag_rugae_crest = lin([0.92, 0.42, 0.49])
    perianal_tone = lin([0.60, 0.41, 0.37])
    anal_ext_tone = lin([0.55, 0.35, 0.33])
    anal_intersph_tone = lin([0.68, 0.40, 0.42])
    rectal_crimson = lin([0.83, 0.23, 0.31])
    rectal_crest = lin([0.90, 0.38, 0.45])

    tone = np.tile(skin_base, (V, 1))
    # patch perimeter fade
    def pelvic_half_width(zz):
        ant = smooth(0.036, 0.066, zz)
        post = 1.0 - smooth(-0.052, -0.022, zz)
        return 0.0136 + 0.0028 * ant + 0.0026 * post
    v_t = np.clip((z + 0.052) / 0.118, 0.0, 1.0)
    half_w = pelvic_half_width(z)
    u_norm = np.clip(x / np.maximum(half_w, 1e-6), -1.0, 1.0)
    v_fade = smoother(0.0, 0.14, v_t) * (1.0 - smoother(0.90, 1.0, v_t))
    u_fade = 1.0 - smoother(0.70, 1.0, np.abs(u_norm))
    perimeter = np.clip(u_fade * v_fade, 0.0, 1.0)
    perimeter = np.where(patch, perimeter, 0.0)

    # majora
    vulva_v = smooth(0.0, 0.012, z) * (1.0 - smoother(0.044, 0.056, z))
    vulva_phase = np.clip((z - 0.002) / 0.052, 0.0, 1.0)
    majora_arch = np.maximum(np.sin(np.pi * vulva_phase), 0.0)
    majora_center_x = 0.0062 + 0.0024 * majora_arch
    majora_sigma = 0.0024 + 0.0005 * majora_arch
    majora_profile = np.exp(-((ax - majora_center_x) / majora_sigma) ** 2) * vulva_v
    majora_tint = np.clip(majora_profile * 0.65, 0.0, 1.0)[:, None]

    # minora & vestibule
    minora_v = smooth(0.008, 0.014, z) * (1.0 - smooth(0.0392, 0.0430, z))
    minora_phase = np.clip((z - 0.008) / 0.035, 0.0, 1.0)
    minora_arch = np.maximum(np.sin(np.pi * minora_phase), 0.0) ** 1.05
    minora_center_x = 0.0013 + 0.0032 * minora_arch
    minora_sigma = 0.00095 + 0.00028 * minora_arch
    minora_dist = (ax - minora_center_x) / minora_sigma
    minora_profile = np.exp(-minora_dist * minora_dist) * minora_v
    inside_vestibule = (1.0 - smooth(minora_center_x - 0.0006, minora_center_x + 0.0006, ax)) * smooth(0.010, 0.015, z) * (1.0 - smooth(0.041, 0.0465, z))
    minora_color_mask = np.clip(minora_profile * 1.15, 0.0, 1.0)[:, None]
    minora_outer_edge = smooth(-0.2, 0.65, minora_dist)[:, None]
    minora_tone = minora_inner * (1.0 - minora_outer_edge) + minora_edge * minora_outer_edge

    # clitoris / hood
    clit_z = 0.0442; clit_rx = 0.0021; clit_rz = 0.0026
    clit_r = np.sqrt((x / clit_rx) ** 2 + ((z - clit_z) / clit_rz) ** 2)
    clit_glans_mask = ((1.0 - smooth(0.72, 1.02, clit_r)) * 0.9)[:, None]
    hood_r = np.sqrt((x / 0.0024) ** 2 + ((z - 0.0446) / 0.0028) ** 2)
    hood_ring = np.exp(-((hood_r - 1.36) / 0.38) ** 2)
    hood_arch = smooth(-0.75, -0.10, (z - 0.0446) / 0.0028) * (1.0 - smoother(0.0490, 0.0545, z))
    hood_mask = np.clip(hood_ring * hood_arch * (1.0 - 0.95 * (1.0 - smooth(0.72, 1.02, clit_r))) * 1.1, 0.0, 1.0)[:, None]
    fren_t = np.clip((clit_z - 0.0010 - z) / 0.0050, 0.0, 1.0)
    fren_axis_x = 0.00072 + 0.00160 * fren_t
    fren_mask = np.clip((np.exp(-((ax - fren_axis_x) / 0.00062) ** 2) * smooth(0.0382, 0.0398, z) * (1.0 - smooth(0.0426, 0.0438, z))) * 1.2, 0.0, 1.0)[:, None]

    # urethra
    ure_r = np.sqrt((x / 0.0020) ** 2 + ((z - 0.0365) / 0.0023) ** 2)
    ure_mask = (1.0 - smooth(0.65, 1.15, ure_r))[:, None]
    ure_slit = np.exp(-((x / 0.00038) ** 2 + ((z - 0.0365) / 0.00085) ** 2))

    # vagina
    vag_r = np.sqrt((x / 0.0041) ** 2 + ((z - 0.0220) / 0.0065) ** 2)
    vag_theta = np.arctan2(x / 0.0041, (z - 0.0220) / 0.0065)
    vag_sph_ring = np.exp(-((vag_r - 1.02) / 0.20) ** 2)
    vag_sph_mask = np.clip(vag_sph_ring * 1.1, 0.0, 1.0)[:, None]
    vag_lobe_wave = 0.5 + 0.5 * np.cos(12.0 * vag_theta + 0.25 * np.sin(vag_r * 10.0))
    vag_rugae_wave = 0.5 + 0.5 * np.cos(vag_r * 52.0 + 2.0 * np.cos(6.0 * vag_theta))
    vag_prol_mask = ((smooth(0.14, 0.26, vag_r) * (1.0 - smooth(0.70, 0.84, vag_r))) * 0.72)[:, None]
    vag_prol_tone = vag_prol_crimson * (1.0 - 0.48 * vag_lobe_wave * vag_rugae_wave)[:, None] + vag_rugae_crest * (0.48 * vag_lobe_wave * vag_rugae_wave)[:, None]
    vag_lumen = 1.0 - smooth(0.045, 0.185, vag_r)

    # anus / perianal
    anal_r = np.sqrt((x / 0.0066) ** 2 + ((z + 0.0315) / 0.0074) ** 2)
    anal_theta = np.arctan2(x / 0.0066, (z + 0.0315) / 0.0074)
    anal_ext_ring = np.exp(-((anal_r - 1.00) / 0.24) ** 2)
    anal_concentric = 0.5 + 0.5 * np.cos(anal_r * 36.0)
    plicae_env = smooth(0.45, 0.72, anal_r) * (1.0 - smooth(1.18, 1.62, anal_r))
    plicae_wave = 0.72 * (0.5 + 0.5 * np.cos(16.0 * anal_theta + 0.18 * np.sin(anal_r * 16.0))) + 0.28 * (0.5 + 0.5 * np.cos(32.0 * anal_theta - 0.4))
    perianal_mask = (1.0 - smooth(0.65, 1.65, anal_r))[:, None]
    anal_ext_mask = np.clip(anal_ext_ring * 1.1 + 0.5 * plicae_env, 0.0, 1.0)[:, None]
    anal_intersph = np.exp(-((anal_r - 0.72) / 0.095) ** 2)[:, None]
    anal_prol_mask = (smooth(0.14, 0.24, anal_r) * (1.0 - smooth(0.64, 0.75, anal_r)))[:, None]
    morgagni_wave = 0.5 + 0.5 * np.cos(10.0 * anal_theta + 0.20 * np.cos(anal_r * 12.0))
    rectal_valves = 0.5 + 0.5 * np.cos(anal_r * 48.0 + 1.5 * morgagni_wave)
    anal_prol_tone = rectal_crimson * (1.0 - 0.46 * morgagni_wave * rectal_valves)[:, None] + rectal_crest * (0.46 * morgagni_wave * rectal_valves)[:, None]
    anal_lumen = 1.0 - smooth(0.06, 0.21, anal_r)

    # sequential blends, same order as female_pelvic.rs
    def blend(t, col, a):
        a = np.clip(a, 0.0, 1.0)
        if a.ndim == 1:
            a = a[:, None]
        return t * (1.0 - a) + col * a

    tone = blend(tone, labia_majora_tone, majora_tint)
    tone = blend(tone, vest_tone, inside_vestibule * 0.92)
    tone = blend(tone, minora_tone, minora_color_mask)
    tone = blend(tone, minora_inner, hood_mask * 0.88)
    tone = blend(tone, clit_tone, fren_mask * 0.88)
    tone = blend(tone, clit_tone, clit_glans_mask)
    tone = blend(tone, urethra_tone, ure_mask * 0.90)
    tone = blend(tone, vag_sph_tone, vag_sph_mask * 0.85)
    tone = blend(tone, vag_prol_tone, vag_prol_mask)
    tone = blend(tone, perianal_tone, perianal_mask * 0.78)
    tone = blend(tone, anal_ext_tone, anal_ext_mask * (0.65 + 0.35 * (1.0 - plicae_wave))[:, None])
    tone = blend(tone, anal_intersph_tone, anal_intersph)
    tone = blend(tone, anal_prol_tone, anal_prol_mask)

    # darken deep lumen cavities (introitus/vagina, urethral slit, anal canal)
    lumen_dark = np.clip(0.38 * ure_slit + 0.86 * vag_lumen + 0.96 * anal_lumen, 0.0, 0.93)
    lumen_dark = lumen_dark * np.where(patch, 1.0, 0.0)
    tone = tone * (1.0 - lumen_dark[:, None] * 0.82) + np.array([0.070, 0.015, 0.021])[None, :] * (lumen_dark[:, None] * 0.82)

    # blend patch tint into base skin at perimeter; body stays base skin
    per = perimeter[:, None]
    tone = skin_base[None, :] * (1.0 - per) + tone * per

    return {
        'positions': P.tolist(),
        'normals': N.tolist(),
        'indices': faces_r.reshape(-1).tolist(),
        'tones': np.clip(tone, 0.0, 1.0).tolist(),
        'wet': wet.tolist(),
        'rough': rough.tolist(),
        'patch': patch.astype(np.float32).tolist(),
        'body_parameters': d['body_parameters'],
    }


def make_chest(src):
    d = json.load(open(src))
    p = np.array(d['positions'], dtype=np.float64)
    uv = np.array(d['uv'], dtype=np.float64)
    idx = np.array(d['indices'], dtype=np.uint32).reshape(-1, 3)
    n = np.array(d['normals'], dtype=np.float64)
    mc = np.array(d['material_coordinates'], dtype=np.float64)
    tri = p[idx]
    box = (np.abs(tri[:, :, 0]).max(1) < 0.32) & (tri[:, :, 1].min(1) > 0.10) & (tri[:, :, 1].max(1) < 0.62) & (tri[:, :, 2].min(1) > -0.08) & (tri[:, :, 2].max(1) < 0.25)
    faces = idx[box]
    used = np.unique(faces)
    remap = -np.ones(len(p), dtype=np.int64)
    remap[used] = np.arange(len(used))
    faces_r = remap[faces].astype(np.uint32)
    P = p[used]; N = n[used]; MC = mc[used]; UV = uv[used]
    params = d['body_parameters']
    x = MC[:, 0]; y = MC[:, 1]; z = MC[:, 2]; ax = np.abs(x)
    blend = np.clip((x + 0.04) / 0.08, 0.0, 1.0)
    blend = blend * blend * (3.0 - 2.0 * blend)
    # look-dev asymmetry: reference photos (B1/B2) show mildly asymmetric areolae/nipples
    areola_side = np.where(x < 0, params['left_areola_size'], params['right_areola_size'])
    areola_side = areola_side * np.where(x < 0, 1.035, 0.965)
    areola_radius = params['areola_radius_mm'] / 1000.0 * areola_side
    nip_side = np.where(x < 0, params['left_nipple_radius_scale'], params['right_nipple_radius_scale'])
    nip_side = nip_side * np.where(x < 0, 1.03, 0.97)
    nip_radius = params['nipple_radius_mm'] / 1000.0 * nip_side * (1.0 - 0.15 * params['nipple_cold_response'])
    d_areola = np.sqrt((ax - 0.08) ** 2 + (y - 0.36) ** 2)
    d_nipple = np.sqrt((ax - 0.08) ** 2 + (y - 0.36) ** 2)
    ang = np.arctan2(y - 0.36, ax - 0.08)
    # pass 45: warp the radial areola creases so they read as irregular skin folds, not a
    # regular radial sunburst; weaker near the nipple, stronger toward the areola rim
    r_n = np.clip(d_areola / np.maximum(areola_radius, 1e-6), 0.0, 1.6)
    warp = 0.46 * np.sin(4.0 * ang + 2.2 * r_n) + 0.28 * np.sin(7.0 * ang - 3.1 * r_n + 0.7) + 0.17 * np.sin(11.0 * ang + 5.0 * r_n + 1.9)
    ang_w = ang + warp
    streak_n = 0.5 * (np.cos(23.0 * ang_w) + np.cos(11.0 * ang_w + 0.8 * np.sin(3.0 * ang)))
    streak_n *= 0.50 + 0.50 * np.tanh((r_n - 0.32) / 0.34)
    irregular = 1.0 + 0.030 * np.sin(ang * 5.0 + 0.9) + 0.021 * np.sin(ang * 9.0 + 2.3) + 0.015 * np.sin(ang * 15.0 + 0.4) + 0.011 * np.sin(ang * 23.0 + 1.2) + 0.008 * np.sin(ang * 37.0 + 0.3) + 0.006 * np.sin(ang * 53.0 + 1.7)
    areola_edge = areola_radius * irregular
    gate = smooth(0.08, 0.12, z)
    areola = (1.0 - smooth(areola_edge - 0.0032, areola_edge + 0.0040, d_areola)) * gate * params['areola_pigmentation']
    nipple = (1.0 - smooth(nip_radius - 0.0008, nip_radius + 0.0012, d_nipple)) * gate
    # a handful of small asymmetric moles/freckles (reference B1/B2 have sparse chest moles)
    moles = np.zeros_like(x)
    for mx, my, mr, mh in [(-0.118, 0.428, 0.0019, 0.95), (0.052, 0.412, 0.0014, 0.78), (0.132, 0.318, 0.0015, 0.82), (-0.041, 0.462, 0.0011, 0.62), (0.031, 0.286, 0.0012, 0.68), (-0.064, 0.392, 0.0011, 0.58), (0.096, 0.448, 0.0010, 0.52)]:
        moles += mh * np.exp(-(((x - mx) / mr) ** 2 + ((y - my) / mr) ** 2))
    moles = np.clip(moles * gate, 0.0, 1.0)
    # sparse freckles across chest (reference B1 has faint freckling)
    rngf = np.random.default_rng(20261216)
    freckles = np.zeros_like(x)
    for _ in range(42):
        fx = rngf.uniform(-0.19, 0.19); fy = rngf.uniform(0.22, 0.52); fr = rngf.uniform(0.00035, 0.00085)
        freckles += rngf.uniform(0.20, 0.65) * np.exp(-(((x - fx) / fr) ** 2 + ((y - fy) / fr) ** 2))
    freckles = np.clip(freckles * gate, 0.0, 1.0)

    # soft stretch marks (striae) on lower/outer breast quadrants: gentle wavy pale bands
    m_st = np.exp(-(((ax - 0.122) / 0.058) ** 2)) * np.exp(-(((y - 0.308) / 0.048) ** 2)) * gate
    phase = 72.0 * ax + 16.0 * y + 0.95 * np.sin(y * 52.0 + ax * 12.0) + 0.45 * np.sin(ax * 88.0 - y * 34.0)
    lines = 0.5 + 0.5 * np.sin(phase)
    striae = smooth(0.40, 0.88, lines) * m_st * 1.0
    # second family, much fainter, crossing the lower breast
    phase2 = 95.0 * y - 38.0 * ax + 0.9 * np.sin(ax * 75.0 + 0.7)
    striae += smooth(0.50, 0.92, 0.5 + 0.5 * np.sin(phase2)) * np.exp(-(((ax - 0.100) / 0.050) ** 2)) * np.exp(-(((y - 0.272) / 0.030) ** 2)) * gate * 0.55
    striae = np.clip(striae, 0.0, 1.0)

    # ---- procedural areola geometry: subtle mound, Montgomery bumps, contraction ridges ----
    mont = np.zeros_like(x)
    for side in (-1, 1):
        for k in range(13):
            th = 2.0 * math.pi * k / 13.0 + 0.37 * side + 0.21
            rr = areola_radius * (0.48 + 0.34 * (0.5 + 0.5 * math.sin(k * 2.3 + side * 0.8)))
            xc = side * (0.08 + math.cos(th) * rr)
            yc = 0.36 + math.sin(th) * rr
            sig = 0.00050 + 0.00024 * ((k * 7) % 5) / 4.0
            mont += np.exp(-(((x - xc) / sig) ** 2 + ((y - yc) / sig) ** 2))
    mont = np.clip(mont * gate, 0.0, 1.0)
    a_m = (1.0 - smooth(areola_edge - 0.0020, areola_edge + 0.0060, d_areola)) * gate
    rad_ring = np.exp(-((d_areola - areola_radius * 0.82) / (areola_radius * 0.22)) ** 2) * gate
    ridges = (0.5 + 0.5 * np.cos(np.arctan2(y - 0.36, ax - 0.08) * 26.0 + 1.7 * np.sin(d_areola * 900.0))) * rad_ring
    # mesh resolution is ~5 mm, so sub-mm Montgomery bumps/ridges stay in the shader;
    # geometry only carries a broad, smooth areola mound
    a_nip = (1.0 - smooth(nip_radius * 0.85, nip_radius * 1.35, d_nipple)) * gate
    disp = 0.00110 * a_m + 0.00170 * a_nip
    # ---- pass 78: real sculpted nipple/areola geometry (not a smooth ellipsoid) ----
    # The chest mesh is ~0.7-1.2 mm near the areola/nipple, so folds, lobules and nodules
    # can be carried as actual geometry and shaded via recomputed normals.
    ncx = np.where(x < 0, -0.08, 0.08)
    sgn = np.where(x < 0, -1.0, 1.0)
    # slightly off-centre, tilted tip (asymmetry)
    tx = ncx + 0.00055 * sgn
    ty = 0.36 + 0.00045 * sgn
    rn = np.sqrt((x - tx) ** 2 + (y - ty) ** 2)
    ang_n = np.arctan2(y - ty, x - tx)
    r_nipn = rn / np.maximum(nip_radius, 1e-6)
    # 3 large tip lobules + deep intervening clefts (coherent, legible at macro scale)
    lob3 = np.cos(3.0 * ang_n + 0.95 * np.sin(2.0 * ang_n + 0.5 * sgn) + 0.7 * sgn + 0.45 * np.sin(rn * 320.0 + 0.4 * sgn))
    w_top = np.exp(-((rn - 0.40 * nip_radius) / (0.52 * nip_radius)) ** 2)
    disp += 0.00090 * a_nip * lob3 * w_top
    groove3 = np.maximum(-lob3, 0.0) ** 2
    w_g3 = np.exp(-((rn - 0.58 * nip_radius) / (0.36 * nip_radius)) ** 2)
    disp -= 0.00064 * a_nip * groove3 * w_g3
    # 7 radial/longitudinal folds around the nipple side, gently warped
    fold7 = np.cos(7.0 * ang_n + 1.0 * np.sin(2.0 * ang_n + 0.6 * sgn) + 1.1 * np.sin(rn * 430.0 + 0.4 * sgn) + 0.6 * sgn)
    w_f = np.exp(-((rn - 0.98 * nip_radius) / (0.36 * nip_radius)) ** 2)
    disp += 0.00044 * a_nip * fold7 * w_f
    # asymmetric silhouette bulge (breaks the circular outline)
    disp += 0.00022 * a_nip * np.cos(ang_n + 0.6 * sgn) * np.clip(r_nipn, 0.0, 1.5)
    # central cleft: elongated, off-centre depression with a soft raised rim
    th0 = 0.55 + 0.45 * sgn
    u = (x - ncx) * np.cos(th0) + (y - 0.36) * np.sin(th0)
    v = -(x - ncx) * np.sin(th0) + (y - 0.36) * np.cos(th0)
    cleft = np.exp(-((u / 0.0016) ** 2 + (v / 0.0034) ** 2))
    rim = np.exp(-((u / 0.0028) ** 2 + (v / 0.0054) ** 2))
    disp -= 0.00100 * a_nip * cleft
    disp += 0.00030 * a_nip * (rim - cleft)
    # irregular groove where the nipple meets the areola
    groove = np.exp(-((rn - nip_radius * 1.02) / 0.0017) ** 2) * (1.0 + 0.38 * np.sin(5.0 * ang_n + 0.4 * sgn))
    disp -= 0.00048 * a_nip * groove
    # a few large lobules and a handful of small papules on the nipple
    rngn = np.random.default_rng(781)
    for _ in range(5):
        thp = rngn.uniform(0, 2 * math.pi); rp = rngn.uniform(0.28, 0.74) * nip_radius; sp = rngn.uniform(0.0019, 0.0028)
        xc = ncx + math.cos(thp) * rp; yc = 0.36 + math.sin(thp) * rp
        disp += rngn.uniform(0.00034, 0.00055) * a_nip * np.exp(-(((x - xc) / sp) ** 2 + ((y - yc) / sp) ** 2))
    for _ in range(8):
        thp = rngn.uniform(0, 2 * math.pi); rp = rngn.uniform(0.12, 0.86) * nip_radius; sp = rngn.uniform(0.0010, 0.0016)
        xc = ncx + math.cos(thp) * rp; yc = 0.36 + math.sin(thp) * rp
        disp += rngn.uniform(0.00015, 0.00026) * a_nip * np.exp(-(((x - xc) / sp) ** 2 + ((y - yc) / sp) ** 2))
    # areola: irregular radial ridges as real geometry
    rr = d_areola / np.maximum(areola_radius, 1e-6)
    rid = np.cos(17.0 * ang + 1.7 * np.sin(3.0 * ang + 0.5 * sgn) + 2.2 * np.sin(rr * 6.0 + 0.3 * sgn) + 0.6 * sgn)
    w_rid = np.exp(-((rr - 0.80) / 0.24) ** 2)
    disp += 0.00030 * a_m * rid * w_rid
    # Montgomery nodules as real bumps (10 per side, larger, plus shader dots)
    rngm = np.random.default_rng(782)
    for side in (-1, 1):
        for k in range(10):
            thm = 2.0 * math.pi * k / 10.0 + 0.31 * side + rngm.uniform(-0.16, 0.16)
            rm = areola_radius * rngm.uniform(0.46, 0.86)
            xc = side * 0.08 + math.cos(thm) * rm; yc = 0.36 + math.sin(thm) * rm
            sp = rngm.uniform(0.0013, 0.0021)
            disp += rngm.uniform(0.00034, 0.00055) * a_m * np.exp(-(((x - xc) / sp) ** 2 + ((y - yc) / sp) ** 2))
    # pass 97: the right nipple at right-3/4 and soft-frontal angles read as a dark
    # crusted crater with the full tip micro-features (re-checking stale angles revealed it).
    # Keep the right nipple a gentle smooth mound (natural asymmetry: left is detailed and
    # lobulated, right smaller/smoother), while the left keeps the full feature set.
    _base_disp = 0.00110 * a_m + 0.00170 * a_nip
    disp = np.where(x > 0, _base_disp, disp)
    P2 = P + N * disp[:, None]
    # pass 31: mild natural breast asymmetry (left slightly fuller/lower, right slightly smaller/higher)
    g_br = np.exp(-(((y - 0.325) / 0.080) ** 2))
    sideL = smooth(0.015, 0.075, -x) * g_br
    sideR = smooth(0.015, 0.075, x) * g_br
    P2[:, 0] += (-0.0016 * sideL + 0.0008 * sideR)
    P2[:, 1] += (-0.0026 * sideL + 0.0012 * sideR)
    P2 += N * (0.0018 * sideL - 0.0008 * sideR)[:, None]
    # pass 78: recompute vertex normals from the sculpted geometry so folds/lobules/nodules
    # actually shade (previously normals were the untouched source normals -> smooth ball)
    _a = P2[faces_r[:, 0]]; _b = P2[faces_r[:, 1]]; _c = P2[faces_r[:, 2]]
    _fn = np.cross(_b - _a, _c - _a)
    _N = np.zeros_like(P2)
    for _k in range(3):
        np.add.at(_N, faces_r[:, _k], _fn)
    _N /= np.maximum(np.linalg.norm(_N, axis=1, keepdims=True), 1e-12)
    if np.mean(np.sum(_N * N, axis=1)) < 0:
        _N = -_N
    # one pass of gentle normal smoothing (softens sharp fold edges)
    _E = np.vstack([faces_r[:, [0, 1]], faces_r[:, [1, 2]], faces_r[:, [2, 0]]])
    _S = np.zeros_like(_N); _C = np.zeros(len(_N))
    np.add.at(_S, _E[:, 0], _N[_E[:, 1]]); np.add.at(_S, _E[:, 1], _N[_E[:, 0]])
    np.add.at(_C, _E[:, 0], 1.0); np.add.at(_C, _E[:, 1], 1.0)
    _S /= np.maximum(_C[:, None], 1.0)
    _N = 0.52 * _N + 0.48 * _S
    _N /= np.maximum(np.linalg.norm(_N, axis=1, keepdims=True), 1e-12)
    N2 = _N
    return {
        'positions': P2.tolist(),
        'normals': N2.tolist(),
        'material_coordinates': MC.tolist(),
        'indices': faces_r.reshape(-1).tolist(),
        'body_parameters': params,
        'areola': np.clip(areola, 0.0, 1.0).tolist(),
        'nipple': np.clip(nipple, 0.0, 1.0).tolist(),
        'areola_norm': np.clip(d_areola / np.maximum(areola_radius, 1e-6), 0.0, 3.0).tolist(),
        'nipple_norm': np.clip(d_nipple / np.maximum(nip_radius, 1e-6), 0.0, 3.0).tolist(),
        'areola_angle': np.arctan2(y - 0.36, ax - 0.08).tolist(),
        'areola_streak': streak_n.tolist(),
        'moles': moles.tolist(),
        'freckles': freckles.tolist(),
        'montgomery': mont.tolist(),
        'striae': striae.tolist(),
    }

if __name__ == '__main__':
    for name, src, fn in [('female_pelvis', SRC_NEUTRAL, make_pelvis), ('female_pelvis_cold', SRC_COLD, make_pelvis), ('female_chest', SRC_NEUTRAL, make_chest), ('female_chest_cold', SRC_COLD, make_chest)]:
        doc = fn(src)
        out = f'{OUT_DIR}/{name}.json'
        json.dump(doc, open(out, 'w'))
        print(name, len(doc['positions']), len(doc['indices']) // 3, '->', out)
