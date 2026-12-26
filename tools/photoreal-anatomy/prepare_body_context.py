"""Build a full-body context mesh for the vulva look-dev: take the posed FemaleDemo body
(female_orig_neutral.json), replace the UV-selected vulvar patch vertices with the sculpted
patch (female_vulva_natural.json), and give every vertex the tone/wet/rough attributes the
skin shader expects. All procedural, no photo pixels."""
import json, numpy as np

BODY='/private/tmp/voxy-photoreal/mesh/female_orig_neutral.json'
BASE='/private/tmp/voxy-photoreal/mesh/female_vulva_patch.json'      # unsculpted baseline patch
NAT='/private/tmp/voxy-photoreal/mesh/female_vulva_natural.json'      # sculpted patch (24,897)
OUT='/private/tmp/voxy-photoreal/mesh/female_body_vulva.json'

def srgb_to_lin(c):
    c=np.asarray(c,dtype=np.float64); return np.where(c<=0.04045,c/12.92,((c+0.055)/1.055)**2.4)

body=json.load(open(BODY))
base=json.load(open(BASE))
nat=json.load(open(NAT))
assert len(base['positions'])==len(nat['positions'])==24897
P=np.array(body['positions'],dtype=np.float64); UV=np.array(body['uv']); N=np.array(body['normals'],dtype=np.float64)
P_orig=P.copy(); N_orig=N.copy()
IDX=np.array(body['indices'],dtype=np.int64).reshape(-1,3)

# ---- locate the vulvar patch on the full body and map baseline -> body vertex indices ----
puv=(UV[:,0]>=-1.145)&(UV[:,0]<=-1.035)
body_patch_idx=np.where(puv)[0]
print('body patch verts',len(body_patch_idx))
# build a position -> body index lookup (positions are identical to the baseline patch)
key=lambda a: tuple(np.round(np.asarray(a,dtype=np.float64)/1e-6).astype(np.int64))
lookup={}
for i in body_patch_idx:
    lookup[key(P[i])]=int(i)
map_idx=[]; missing=0
for i,bp in enumerate(base['positions']):
    j=lookup.get(key(bp))
    if j is None:
        # nearest neighbour fallback within 0.1 mm
        d=np.linalg.norm(P[body_patch_idx]-np.array(bp),axis=1); j=int(body_patch_idx[np.argmin(d)])
        missing+=1
    map_idx.append(j)
map_idx=np.array(map_idx,dtype=np.int64)
print('mapped',len(map_idx),'patch verts; fallback',missing)

# ---- choose body default skin tone matching the sculpted patch's outer skin ----
natT=np.array(nat['tones']); natP=np.array(nat['positions']); natN=np.array(nat['normals'])
natW=np.array(nat['wet']); natR=np.array(nat['rough'])
outer=(np.abs(natP[:,0])>0.0115)&(natP[:,2]>0.004)&(natP[:,2]<0.058)
body_tone=np.median(natT[outer],axis=0)
print('body default tone (linear)',np.round(body_tone,3),'patch outer tone',np.round(body_tone,3))

# ---- replace patch vertices' positions / normals / attributes ----
P[map_idx]=natP; N[map_idx]=natN
tones=np.tile(body_tone,(len(P),1)); wet=np.zeros(len(P)); rough=np.full(len(P),0.55); patch=np.zeros(len(P),dtype=np.float32)
tones[map_idx]=natT; wet[map_idx]=natW; rough[map_idx]=natR; patch[map_idx]=1.0

# ---- keep the lower torso / pelvis / upper thighs context, drop outliers and far geometry ----
cent=P[IDX].mean(axis=1)
valid=(np.abs(P[IDX]).max(axis=(1,2))<1.0)  # drop z~100 outliers
keep=(np.abs(cent[:,0])<0.36)&(cent[:,1]>-0.62)&(cent[:,1]<0.38)&(cent[:,2]>-0.20)&(cent[:,2]<0.26)&valid
F=IDX[keep]
used=np.unique(F); remap=-np.ones(len(P),dtype=np.int64); remap[used]=np.arange(len(used))
P=P[used]; N=N[used]; tones=tones[used]; wet=wet[used]; rough=rough[used]; patch=patch[used]
Pbody=P_orig[used]; Nbody=N_orig[used]
F=remap[F]
print('context mesh',len(P),'verts',len(F),'tris; bounds',np.round(P.min(0),3),np.round(P.max(0),3))
# weld normals only where identical? keep authored body normals; patch normals are authored sculpt normals.
doc={
 'source':'full FemaleDemo body (female_orig_neutral) + sculpted 24,897-vertex vulvar patch; lower torso/upper thighs context for look-dev',
 'units':'metres',
 'positions':P.tolist(),'normals':N.tolist(),'indices':F.reshape(-1).tolist(),
 'tones':np.clip(tones,0,1).tolist(),'wet':wet.tolist(),'rough':rough.tolist(),'patch':patch.tolist(),
 'body_parameters':body.get('body_parameters'),
}
json.dump(doc,open(OUT,'w'))
print('wrote',OUT)
# body-only pass (original body geometry WITHOUT the old vulva overlay faces; the sculpted patch covers it)
puv_used=puv[used]
patch_face=puv_used[F].all(axis=1)
Fbody=F[~patch_face]
used_b=np.unique(Fbody); remap_b=-np.ones(len(used),dtype=np.int64); remap_b[used_b]=np.arange(len(used_b))
Fbody=remap_b[Fbody]
Pbody=Pbody[used_b]; Nbody=Nbody[used_b]
print('body-only mesh (no old patch faces)',len(Pbody),'verts',len(Fbody),'tris')
skin={
 'source':'full FemaleDemo body (female_orig_neutral), default skin tone, for compositing under the sculpted vulva overlay',
 'units':'metres','positions':Pbody.tolist(),'normals':Nbody.tolist(),'indices':Fbody.reshape(-1).tolist(),
 'tones':np.clip(np.tile(body_tone,(len(Pbody),1)),0,1).tolist(),'wet':np.zeros(len(Pbody)).tolist(),
 'rough':np.full(len(Pbody),0.55).tolist(),'patch':np.zeros(len(Pbody)).tolist(),
 'body_parameters':body.get('body_parameters'),
}
json.dump(skin,open('/private/tmp/voxy-photoreal/mesh/female_body_skin.json','w'))
print('wrote body skin mesh',len(Pbody),'verts')
