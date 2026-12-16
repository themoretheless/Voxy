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
r_ure = np.sqrt((X/0.0026)**2 + ((Z-0.0365)/0.0032)**2)
r_clit = np.sqrt((X/0.0052)**2 + ((Z-0.0448)/0.0060)**2)
m_int = smooth(1.35, 0.72, r_int)
m_ure = smooth(1.30, 0.65, r_ure)
m_clit = smooth(1.35, 0.70, r_clit)
# flatten the exaggerated procedural relief toward a smooth anatomical base
P += (base - P) * (0.58*m_clit + 0.80*m_ure + 0.90*m_int)[:,:,None]
# gentle clitoral glans mound (outward = -Y)
P[:,:,1] -= 0.0010 * np.exp(-((X/0.0020)**2 + ((Z-0.0445)/0.0025)**2))
# soft vaginal introitus: shallow dimple with subtle radial mucosal folds
theta = np.arctan2(X/0.0042, (Z-0.0220)/0.0068)
dimple = 0.0024 * np.exp(-(r_int/0.40)**2)
fold = 0.00035 * np.sin(12.0*theta + 1.7*np.sin(r_int*9.0)) * np.exp(-((r_int-0.62)/0.25)**2)
P[:,:,1] += dimple
P[:,:,1] += fold * (0.4+0.6*m_int)
# urethral meatus dimple
P[:,:,1] += 0.0009 * np.exp(-(r_ure/0.36)**2)
# subtle labia minora asymmetry and soft lower folds
asym = 0.00035 * np.sin((Z-0.018)*210.0 + 0.7) * np.exp(-((Z-0.028)/0.014)**2) * (X/0.004)
P[:,:,0] += asym * (1.0 + 0.4*np.tanh(X/0.003))
P[:,:,1] += 0.00028 * np.sin(Z*260.0 + 1.1) * np.exp(-((Z-0.030)/0.012)**2) * np.exp(-((np.abs(X)-0.0045)/0.0035)**2)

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

# tone: slightly desaturate, lift, keep mucosal hue
lum=ton.mean(axis=2,keepdims=True)
ton2=np.clip((lum + 0.88*(ton-lum))*1.06, 0, 1)
# slightly stronger mottling static variation
noise = 0.5+0.5*np.sin(X*900.0+1.3*np.sin(Z*700.0))*np.sin(Z*800.0+0.6)
ton2 *= (0.94 + 0.10*noise)[:,:,None]
# wetness slightly reduced; roughness lifted a touch on dry areas
wet2=np.clip(wet*0.9,0,1)
rough2=np.clip(rough + 0.02, 0.13, 0.65)

doc=dict(d)
doc['positions']=P.reshape(-1,3).tolist()
doc['normals']=N.reshape(-1,3).tolist()
doc['tones']=np.clip(ton2,0,1).reshape(-1,3).tolist()
doc['wet']=wet2.reshape(-1).tolist()
doc['rough']=rough2.reshape(-1).tolist()
doc['source']='female_pelvic 129x193 grid with procedural relief reinterpreted to a natural vulvar shape (look-dev)'
json.dump(doc,open(OUT,'w'))
print('wrote',OUT,len(doc['positions']))
