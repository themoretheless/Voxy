import json, numpy as np

SRC='/private/tmp/voxy-photoreal/mesh/female_vulva_natural.json'
OUT='/private/tmp/voxy-photoreal/mesh/female_vulva_full.json'
R0=193; C0=129
PX=40   # extra columns each side (~10mm)
PZ0=18  # bottom rows (z below -0.052)
PZ1=18  # top rows (z above 0.066)
d=json.load(open(SRC))
P=np.array(d['positions'],dtype=np.float64).reshape(R0,C0,3)
N=np.array(d['normals'],dtype=np.float64).reshape(R0,C0,3)
T=np.array(d['tones'],dtype=np.float64).reshape(R0,C0,3)
W=np.array(d['wet'],dtype=np.float64).reshape(R0,C0)
Rg=np.array(d['rough'],dtype=np.float64).reshape(R0,C0)

R=R0+PZ0+PZ1; C=C0+2*PX
P2=np.zeros((R,C,3)); N2=np.zeros((R,C,3)); T2=np.zeros((R,C,3)); W2=np.zeros((R,C)); R2=np.zeros((R,C))
# interior
P2[PZ0:PZ0+R0, PX:PX+C0]=P
N2[PZ0:PZ0+R0, PX:PX+C0]=N
T2[PZ0:PZ0+R0, PX:PX+C0]=T
W2[PZ0:PZ0+R0, PX:PX+C0]=W
R2[PZ0:PZ0+R0, PX:PX+C0]=Rg

# left/right extension: x extends outward, y follows gentle slope, normals/tones from edge
for side, src_col, sign in [(0,0,-1.0),(1,C0-1,1.0)]:
    step=abs(P[0,1,0]-P[0,0,0])
    inward = 1 if side==0 else C0-2
    yb=P[:,src_col,1]; zb=P[:,src_col,2]
    sn = 1.0 if side==0 else -1.0
    yslope=(P[:,inward,1]-yb)/max(step,1e-9)  # derivative toward outside (approx)
    for k in range(1,PX+1):
        ci = PX-k if side==0 else PX+C0+(k-1)
        dist=k*step
        P2[PZ0:PZ0+R0, ci, 0]=P[:,src_col,0] + sign*dist
        P2[PZ0:PZ0+R0, ci, 1]=yb + np.clip(yslope,-0.9,0.9)*dist*0.35
        P2[PZ0:PZ0+R0, ci, 2]=zb
        N2[PZ0:PZ0+R0, ci]=N[:,src_col]
        T2[PZ0:PZ0+R0, ci]=T[:,src_col]
        W2[PZ0:PZ0+R0, ci]=0.0
        R2[PZ0:PZ0+R0, ci]=0.55

# top/bottom extension (rows): z extends, x constant, y follows slope
for k in range(1,PZ1+1):
    ri=PZ0+R0+(k-1)
    src=R0-1
    dz=P[src,1,2]-P[src,0,2]
    zlo=P[0,:,2]; zhi=P[-1,:,2]
    P2[ri, PX:PX+C0, 0]=P[-1,:,0]
    P2[ri, PX:PX+C0, 1]=P[-1,:,1] + 0.0
    P2[ri, PX:PX+C0, 2]=zhi + k*dz
    N2[ri, PX:PX+C0]=N[-1,:]
    T2[ri, PX:PX+C0]=T[-1,:]
    W2[ri, PX:PX+C0]=0.0; R2[ri, PX:PX+C0]=0.55
for k in range(1,PZ0+1):
    ri=PZ0-k
    src=0
    dz=P[1,0,2]-P[0,0,2]
    P2[ri, PX:PX+C0, 0]=P[0,:,0]
    P2[ri, PX:PX+C0, 1]=P[0,:,1]
    P2[ri, PX:PX+C0, 2]=zlo - k*dz
    N2[ri, PX:PX+C0]=N[0,:]
    T2[ri, PX:PX+C0]=T[0,:]
    W2[ri, PX:PX+C0]=0.0; R2[ri, PX:PX+C0]=0.55

# fill corners using nearest edge values
for ri in range(R):
    for ci in range(C):
        if (ri < PZ0 or ri >= PZ0+R0) and (ci < PX or ci >= PX+C0):
            # nearest interior row/col
            ir = min(max(ri-PZ0,0),R0-1); ic = min(max(ci-PX,0),C0-1)
            P2[ri,ci,0]=P2[PZ0+ir, ci, 0]
            P2[ri,ci,1]=P2[PZ0+ir, ci, 1]
            P2[ri,ci,2]=P2[ri, PX+ic, 2]
            N2[ri,ci]=N2[PZ0+ir, ci]
            T2[ri,ci]=T[ir,ic]
            W2[ri,ci]=0.0; R2[ri,ci]=0.55

# consistent outward (-Y) grid normals for the whole patch + skirt
du=np.roll(P2,-1,axis=1)-np.roll(P2,1,axis=1)
dv=np.zeros_like(P2); dv[1:-1]=P2[2:]-P2[:-2]; dv[0]=P2[1]-P2[0]; dv[-1]=P2[-1]-P2[-2]
N2=np.cross(dv,du); N2/=np.maximum(np.linalg.norm(N2,axis=2,keepdims=True),1e-12)
if N2[:,:,1].mean()>0: N2=-N2
# smooth normals on regular grid
for _ in range(3):
    pad=np.pad(N2,((1,1),(1,1),(0,0)),mode='edge')
    N2=(pad[:-2,1:-1]+pad[2:,1:-1]+pad[1:-1,:-2]+pad[1:-1,2:]+4*N2)/8.0
    N2/=np.maximum(np.linalg.norm(N2,axis=2,keepdims=True),1e-12)
# build indices with winding whose face normal is outward (-Y)
idx=[]
for r in range(R-1):
    for c in range(C-1):
        a=r*C+c; b=a+1; d0=(r+1)*C+c; e=d0+1
        idx += [a,b,d0, b,e,d0]
idx=np.array(idx,dtype=np.uint32)

doc=dict(d)
doc['positions']=P2.reshape(-1,3).tolist()
doc['normals']=N2.reshape(-1,3).tolist()
doc['tones']=np.clip(T2,0,1).reshape(-1,3).tolist()
doc['wet']=W2.reshape(-1).tolist()
doc['rough']=R2.reshape(-1).tolist()
doc['patch']=np.ones(R*C,dtype=np.float32).tolist()
doc['indices']=idx.tolist()
json.dump(doc,open(OUT,'w'))
print('wrote',OUT,R*C,'verts',len(idx)//3,'tris')
