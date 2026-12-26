"""Transfer the sculpted vulva relief onto the locally refined body mesh.

Body vertices inside the vulva patch footprint take the patch surface height/normals/
tone/wetness; a 22 mm ring blends back to the body base surface. The result is one
continuous body mesh (no overlay, no collar, no seam). Purely procedural geometry."""
import json, numpy as np

BODY='/private/tmp/voxy-photoreal/mesh/female_body_refined.json'
NAT='/private/tmp/voxy-photoreal/mesh/female_vulva_natural.json'
SKIN='/private/tmp/voxy-photoreal/mesh/female_body_skin.json'
OUT='/private/tmp/voxy-photoreal/mesh/female_body_relief.json'
TRANS=0.055

def smooth(a,b,x):
    t=np.clip((x-a)/(b-a),0,1); return t*t*(3-2*t)

body=json.load(open(BODY)); skin=json.load(open(SKIN)); nat=json.load(open(NAT))
P=np.array(body['positions'],dtype=np.float64); F=np.array(body['indices'],dtype=np.int64).reshape(-1,3)
bt=np.median(np.array(skin['tones']),axis=0)
# body vertex normals (area weighted)
a=P[F[:,0]]; b=P[F[:,1]]; c=P[F[:,2]]; fn=np.cross(b-a,c-a)
vn=np.zeros_like(P)
for k in range(3): np.add.at(vn,F[:,k],fn)
vn/=np.maximum(np.linalg.norm(vn,axis=1,keepdims=True),1e-9)
# patch grid
R0,C0=193,129
PP=np.array(nat['positions'],dtype=np.float64).reshape(R0,C0,3)
PN=np.array(nat['normals'],dtype=np.float64).reshape(R0,C0,3)
if PN[:,:,1].mean()>0: PN=-PN
PT=np.array(nat['tones'],dtype=np.float64).reshape(R0,C0,3)
PW=np.array(nat['wet'],dtype=np.float64).reshape(R0,C0)
PR=np.array(nat['rough'],dtype=np.float64).reshape(R0,C0)
PX=PP[:,:,0]; PZ=PP[:,:,2]
xmin,xmax=float(PX.min()),float(PX.max()); zmin,zmax=float(PZ.min()),float(PZ.max())
print('patch footprint',xmin,xmax,zmin,zmax)

# region: only move vertices within patch + transition
dx=np.maximum(0.0,np.maximum(xmin-P[:,0],P[:,0]-xmax))
dz=np.maximum(0.0,np.maximum(zmin-P[:,2],P[:,2]-zmax))
dist=np.sqrt(dx*dx+dz*dz)
# spatial-hash nearest search on the warped patch grid (exact nearest patch vertex)
flatX=PX.reshape(-1); flatZ=PZ.reshape(-1)
flatY=PP[:,:,1].reshape(-1); flatN=PN.reshape(-1,3); flatT=PT.reshape(-1,3); flatW=PW.reshape(-1); flatR=PR.reshape(-1)
bin=0.0015
grid={}
for i in range(len(flatX)):
    key=(int(np.floor(flatX[i]/bin)),int(np.floor(flatZ[i]/bin)))
    grid.setdefault(key,[]).append(i)
def sample_patch(x,z):
    out_y=np.empty(len(x)); out_n=np.empty((len(x),3)); out_t=np.empty((len(x),3)); out_w=np.empty(len(x)); out_r=np.empty(len(x)); out_d=np.empty(len(x))
    for i in range(len(x)):
        bx=int(np.floor(x[i]/bin)); bz=int(np.floor(z[i]/bin))
        best=None; bestd=1e9
        for rad in (1,2,3,4,5,7,9):
            cand=[]
            for ix in range(bx-rad,bx+rad+1):
                for iz in range(bz-rad,bz+rad+1):
                    v=grid.get((ix,iz))
                    if v: cand.extend(v)
            if cand:
                ca=np.array(cand); d=(flatX[ca]-x[i])**2+(flatZ[ca]-z[i])**2
                k=int(d.argmin())
                if d[k] < bestd: bestd=float(d[k]); best=int(ca[k])
                if bestd < (rad*bin)**2: break
        out_y[i]=flatY[best]; out_n[i]=flatN[best]; out_t[i]=flatT[best]; out_w[i]=flatW[best]; out_r[i]=flatR[best]; out_d[i]=np.sqrt(bestd)
    return out_y,out_n,out_t,out_w,out_r,out_d

# 3D-distance weighting: only body vertices close to the patch surface in 3D are pulled;
# steep inner-thigh columns at the same (x,z) but far in y stay untouched (prevents cliffs).
qx_all=np.clip(P[:,0],xmin,xmax); qz_all=np.clip(P[:,2],zmin,zmax)
py_all,pn_all,pt_all,pw_all,pr_all,pd_all=sample_patch(qx_all,qz_all)
dy_all=P[:,1]-py_all
d3=np.sqrt(dx*dx+dz*dz+dy_all*dy_all)
RING=0.050
w=1.0-smooth(0.0,RING,d3)
sel=np.where(w>0.002)[0]
print('vertices moved',len(sel),'full patch',int((w>0.9).sum()),'d3 max',float(d3[sel].max()) if len(sel) else 0)
if len(sel):
    py=py_all[sel]; pn=pn_all[sel]; pt=pt_all[sel]; pw=pw_all[sel]; pr=pr_all[sel]
    ww=w[sel]
    Pnew=P.copy(); Nnew=vn.copy(); Tnew=np.tile(bt,(len(P),1)); Wnew=np.zeros(len(P)); Rnew=np.full(len(P),0.55); Pat=np.zeros(len(P))
    Pnew[sel,1]=(1-ww)*P[sel,1]+ww*py
    nn=(1-ww)[:,None]*vn[sel]+ww[:,None]*pn; nn/=np.maximum(np.linalg.norm(nn,axis=1,keepdims=True),1e-9)
    Nnew[sel]=nn
    Tnew[sel]=np.clip((1-ww)[:,None]*bt[None,:]+ww[:,None]*pt,0,1)
    Wnew[sel]=ww*pw; Rnew[sel]=(1-ww)*0.55+ww*pr; Pat[sel]=ww
else:
    Pnew=P.copy(); Nnew=vn.copy(); Tnew=np.tile(bt,(len(P),1)); Wnew=np.zeros(len(P)); Rnew=np.full(len(P),0.55); Pat=np.zeros(len(P))
doc={'source':'female_body_skin locally refined 3x around pelvis + vulva patch relief transferred by heightfield/surface sampling (single continuous mesh)',
     'units':'metres','positions':Pnew.tolist(),'normals':Nnew.tolist(),'indices':F.reshape(-1).tolist(),
     'tones':Tnew.tolist(),'wet':Wnew.tolist(),'rough':Rnew.tolist(),'patch':Pat.tolist(),
     'body_parameters':skin.get('body_parameters')}
json.dump(doc,open(OUT,'w'))
print('wrote',OUT,len(Pnew),'verts',len(F),'tris')
