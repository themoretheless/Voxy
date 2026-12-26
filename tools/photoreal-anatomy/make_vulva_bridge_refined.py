"""Pass 65: integrate the sculpted vulva patch into the REFINED body mesh (58k verts near
pelvis) — band fit to refined body surface, body-like outer normals, body tone with freckles/
mottling, stray hair support. Single combined mesh (refined body + patch)."""
import json, numpy as np, math
NAT='/private/tmp/voxy-photoreal/mesh/female_vulva_natural.json'
REF='/private/tmp/voxy-photoreal/mesh/female_body_refined.json'
OUT='/private/tmp/voxy-photoreal/mesh/female_body_bridge.json'
R0,C0=193,129

def smooth(a,b,x):
    t=np.clip((x-a)/(b-a),0,1); return t*t*(3-2*t)

def closest_on_tris(q,A,B,C):
    ab=B-A; ac=C-A; ap=q-A
    d1=(ab*ap).sum(-1); d2=(ac*ap).sum(-1)
    bp=q-B; d3=(ab*bp).sum(-1); d4=(ac*bp).sum(-1)
    cp=q-C; d5=(ab*cp).sum(-1); d6=(ac*cp).sum(-1)
    vc=d1*d4-d3*d2; vb=d5*d2-d1*d6; va=d3*d6-d5*d4
    denom=va+vb+vc; denom=np.where(np.abs(denom)<1e-18,1e-18,denom)
    v=vb/denom; w=vc/denom
    cpd=A+ab*v[:,None]+ac*w[:,None]
    m1=(d1<=0)&(d2<=0); cpd[m1]=A[m1]
    m2=(d3>=0)&(d4<=d3); cpd[m2]=B[m2]
    m3=(d6>=0)&(d5<=d6); cpd[m3]=C[m3]
    m4=(vc<=0)&(d1>=0)&(d3<=0); t=(d1/(d1-d3+1e-18))[m4]; cpd[m4]=A[m4]+ab[m4]*t[:,None]
    m5=(vb<=0)&(d2>=0)&(d6<=0); t=(d2/(d2-d6+1e-18))[m5]; cpd[m5]=A[m5]+ac[m5]*t[:,None]
    m6=(va<=0)&((d4-d3)>=0)&((d5-d6)>=0); t=((d4-d3)/((d4-d3)+(d5-d6)+1e-18))[m6]; cpd[m6]=B[m6]+(C[m6]-B[m6])*t[:,None]
    return cpd

nat=json.load(open(NAT)); ref=json.load(open(REF))
P=np.array(nat['positions'],dtype=np.float64).reshape(R0,C0,3)
N=np.array(nat['normals'],dtype=np.float64).reshape(R0,C0,3)
if N[:,:,1].mean()>0: N=-N
T=np.array(nat['tones'],dtype=np.float64).reshape(R0,C0,3); W=np.array(nat['wet'],dtype=np.float64).reshape(R0,C0); Rg=np.array(nat['rough'],dtype=np.float64).reshape(R0,C0)
BP=np.array(ref['positions'],dtype=np.float64); BI=np.array(ref['indices'],dtype=np.int64).reshape(-1,3)
bt=np.array([0.683,0.454,0.342])
print('refined body',BP.shape,'tris',len(BI))
# pass 67: soft labia-majora / inner-thigh crease on the body in the right band
# (breaks the flat pale zone; mirrored, slightly stronger on the right)
def _ss(a,b,x):
    t=np.clip((x-a)/(b-a),0,1); return t*t*(3-2*t)
xb0=BP[:,0]; zb0=BP[:,2]
_side=np.where(xb0>=0,1.0,0.78)
_line_x=0.0245+0.0030*np.sin((zb0-0.005)*85.0)
_zenv=_ss(0.000,0.008,zb0)*(1.0-_ss(0.050,0.064,zb0))
_cre=1.0-_ss(0.000,0.008,zb0)*(1.0-0.0)  # placeholder for clarity
_g=np.exp(-((np.abs(xb0)-_line_x)/0.0035)**2)*_zenv*_side
_gb=np.exp(-((np.abs(xb0)-(_line_x+0.006))/0.0040)**2)*_zenv*_side
BP[:,1]+=0.0018*_g-0.0006*_gb
# ---- body vertex normals (area-weighted, consistent winding) ----
a=BP[BI[:,0]]; b=BP[BI[:,1]]; c=BP[BI[:,2]]; fn=np.cross(b-a,c-a)
BN=np.zeros_like(BP)
for k in range(3): np.add.at(BN,BI[:,k],fn)
ln=np.linalg.norm(BN,axis=1,keepdims=True); BN/=np.maximum(ln,1e-12)
# orientation check near vulva: should point roughly -Y
m=(np.abs(BP[:,0])<0.03)&(np.abs(BP[:,2]-0.02)<0.05)&(BP[:,1]<0.02)&(BP[:,1]>-0.18)
print('mean normal y near vulva', round(float(BN[m,1].mean()),3))
if BN[m,1].mean()>0: BN=-BN

# ---- patch outer tone matched to body, as in pass 38 ----
m_out=1.0-np.exp(-(((np.abs(P[:,:,0])/0.0075)**6)+((np.abs(P[:,:,2]-0.025)/0.020)**6)))
m_out=np.clip(m_out,0.0,1.0)
T=np.clip(T+(bt-np.median(T[np.abs(P[:,:,0])>0.012],axis=0))[None,None,:]*m_out[:,:,None],0.0,1.0)

# ---- body tone: rosy/mottled near vulva, right band darker, freckles/blemishes ----
xb=BP[:,0]; zb=BP[:,2]
near=np.exp(-((np.abs(xb)-0.026)/0.018)**2)*smooth(-0.020,0.000,zb)*(1.0-smooth(0.070,0.090,zb))
mottle=0.018*np.sin(2*np.pi*(xb*61+0.37*np.sin(zb*137)))+0.010*np.sin(2*np.pi*(xb*127+zb*67+0.3))
mottle2=0.028*np.sin(2*np.pi*(xb*43+0.5*np.sin(zb*91)))+0.020*np.sin(2*np.pi*(xb*139+zb*79+0.4))+0.013*np.sin(2*np.pi*(xb*277+zb*151+0.9))
rb=smooth(0.014,0.019,xb)*(1.0-smooth(0.038,0.050,xb))*smooth(0.000,0.009,zb)*(1.0-smooth(0.056,0.072,zb))
bmottle=0.026*np.sin(2*np.pi*(xb*71+0.4*np.sin(zb*93)))+0.015*np.sin(2*np.pi*(xb*149+zb*59+0.7))
Tb=np.tile(bt,(len(BP),1))
Tb[:,0]+=near*(0.012+mottle)+mottle2*near-0.036*rb+bmottle*rb
Tb[:,1]+=near*(-0.006+0.5*mottle)+0.8*mottle2*near-0.032*rb+0.8*bmottle*rb
Tb[:,2]+=near*(-0.012+0.3*mottle)+0.6*mottle2*near-0.034*rb+0.6*bmottle*rb
# freckles / small blemishes on body around vulva (refined density allows 2-4 mm spots)
rng=np.random.default_rng(20261217)
for _ in range(34):
    sx=rng.uniform(-0.062,0.062); sz=rng.uniform(-0.008,0.082); sr=rng.uniform(0.0012,0.0032)
    if abs(sx)<0.017 and -0.05<sz<0.066: continue
    g=np.exp(-(((xb-sx)/sr)**2+((zb-sz)/sr)**2))
    dark=rng.uniform(0.05,0.12); warm=rng.uniform(0.0,0.035)
    Tb[:,0]*=1-0.75*dark*g; Tb[:,1]*=1-dark*g; Tb[:,2]*=1-(dark+0.01)*g
    Tb[:,0]+=warm*g*Tb[:,0]
for _ in range(10):
    sx=rng.uniform(-0.05,0.05); sz=rng.uniform(0.0,0.075); sr=rng.uniform(0.0018,0.0035)
    if abs(sx)<0.016: continue
    g=np.exp(-(((xb-sx)/sr)**2+((zb-sz)/sr)**2))
    Tb[:,0]+=0.045*g; Tb[:,1]-=0.012*g; Tb[:,2]-=0.016*g
# crease shading along the soft body fold (darker + slightly rosier)
_gc=np.exp(-((np.abs(xb)-_line_x)/0.0042)**2)*_zenv*_side
Tb[:,0]*=1.0-0.085*_gc; Tb[:,1]*=1.0-0.105*_gc; Tb[:,2]*=1.0-0.115*_gc
Tb[:,0]+=0.010*_gc
Tb=np.clip(Tb,0,1)

# ---- patch band fit to refined body surface (grid-accelerated nearest triangle) ----
Xp=P[:,:,0]; Zp=P[:,:,2]; x0,x1=float(Xp.min()),float(Xp.max()); z0,z1=float(Zp.min()),float(Zp.max())
de=np.minimum(np.minimum(Xp-x0,x1-Xp),np.minimum(Zp-z0,z1-Zp)); band=0.0120
w=1.0-smooth(0.0,band,de)
sel=np.where((w>0.001).reshape(-1))[0]
tri=BP[BI]; cent=tri.mean(1)
tsel=(np.abs(cent[:,0])<0.070)&(cent[:,1]>-0.200)&(cent[:,1]<0.035)&(cent[:,2]>-0.090)&(cent[:,2]<0.100)
tris=tri[tsel]; tis=BI[tsel]; print('candidate refined tris',len(tris),'band verts',len(sel))
# spatial grid of candidate triangle centroids
cell=0.006; key=lambda x,y,z: (int(math.floor(x/cell)),int(math.floor(y/cell)),int(math.floor(z/cell)))
from collections import defaultdict
grid=defaultdict(list)
tc=tris.mean(1)
for i,(cx,cy,cz) in enumerate(tc): grid[key(cx,cy,cz)].append(i)
def nearest_tri(q,rad=2):
    kx,ky,kz=key(*q); cand=[]
    for dx in range(-rad,rad+1):
        for dy in range(-rad,rad+1):
            for dz in range(-rad,rad+1):
                cand+=grid.get((kx+dx,ky+dy,kz+dz),[])
    if not cand:
        for dx in range(-4,5):
            for dy in range(-4,5):
                for dz in range(-4,5):
                    cand+=grid.get((kx+dx,ky+dy,kz+dz),[])
        if not cand: return None
    cand=np.array(cand,dtype=np.int64)
    cpd=closest_on_tris(q,tris[cand,0],tris[cand,1],tris[cand,2])
    dd=np.linalg.norm(cpd-q,axis=1); k=int(dd.argmin())
    return cand[k],cpd[k],float(dd[k])
Pflat=P.reshape(-1,3); Nflat=N.reshape(-1,3); Tflat=T.reshape(-1,3); Wflat=W.reshape(-1); Rflat=Rg.reshape(-1)
Pnew=Pflat.copy(); Nnew=Nflat.copy(); Tnew=Tflat.copy(); Wnew=Wflat.copy(); Rnew=Rflat.copy()
D=[]
for i in sel:
    res=nearest_tri(Pflat[i])
    if res is None: continue
    k,cpt,dist=res; A,B,C=tris[k]; v0=B-A; v1=C-A; v2=cpt-A
    d00=v0@v0; d01=v0@v1; d11=v1@v1; d20=v2@v0; d21=v2@v1; den=d00*d11-d01*d01; den=den if abs(den)>1e-18 else 1e-18
    vv=(d11*d20-d01*d21)/den; ww=(d00*d21-d01*d20)/den; uu=1-vv-ww
    nn=BN[tis[k,0]]*uu+BN[tis[k,1]]*vv+BN[tis[k,2]]*ww; nn/=max(np.linalg.norm(nn),1e-9)
    if nn[1]>0: nn=-nn
    ww_=float(w.reshape(-1)[i]); target=cpt-nn*0.0015
    Pnew[i]=(1-ww_)*Pflat[i]+ww_*target
    nn2=(1-ww_)*Nflat[i]+ww_*nn; nn2/=max(np.linalg.norm(nn2),1e-9); Nnew[i]=nn2
    Tnew[i]=(1-ww_)*Tflat[i]+ww_*bt
    Rnew[i]=(1-ww_)*Rflat[i]+ww_*0.55
    D.append(dist)
D=np.array(D); print('band->refined body dist mm: median',round(float(np.median(D))*1000,2),'p90',round(float(np.quantile(D,.9))*1000,2),'max',round(float(D.max())*1000,2))
P=Pnew.reshape(R0,C0,3); N=Nnew.reshape(R0,C0,3); T=Tnew.reshape(R0,C0,3); Rg=Rnew.reshape(R0,C0)
# outer patch normals to body normals (grid nearest body vertex, k=6)
m_on=1.0-np.exp(-(((np.abs(P[:,:,0])/0.0075)**6)+((np.abs(P[:,:,2]-0.025)/0.020)**6)))
m_on=np.clip(m_on,0.0,1.0).reshape(-1); sel2=np.where(m_on>0.02)[0]
bv=(np.abs(BP[:,0])<0.085)&(BP[:,2]>-0.095)&(BP[:,2]<0.110)&(BP[:,1]<0.02); BV=BP[bv]; BVN=BN[bv]
Nflat2=N.reshape(-1,3).copy()
for s0 in range(0,len(sel2),400):
    idxs=sel2[s0:s0+400]; qs=Pflat[idxs]
    d2=((qs[:,None,:]-BV[None,:,:])**2).sum(2); k=6; near_=np.argpartition(d2,k,axis=1)[:,:k]
    dd=np.take_along_axis(d2,near_,axis=1); ww=np.exp(-dd/(2*0.0045**2)); ww/=ww.sum(1,keepdims=True)
    nn=(BVN[near_]*ww[...,None]).sum(1); nn/=np.maximum(np.linalg.norm(nn,axis=1,keepdims=True),1e-9)
    wm=m_on[idxs][:,None]; n2=(1-wm)*Nflat2[idxs]+wm*nn; n2/=np.maximum(np.linalg.norm(n2,axis=1,keepdims=True),1e-9); Nflat2[idxs]=n2
N=Nflat2.reshape(R0,C0,3); print('outer normals blended for',len(sel2),'verts')

# ---- patch grid indices ----
pidx=[]
for r in range(R0-1):
    for ci in range(C0-1):
        a=r*C0+ci; b=a+1; d0=(r+1)*C0+ci; e=d0+1; pidx += [a,b,d0,b,e,d0]
pidx=np.array(pidx,dtype=np.int64).reshape(-1,3)
def face_ny(Pall,F):
    aa=Pall[F[:,0]]; bb=Pall[F[:,1]]; cc=Pall[F[:,2]]; n=np.cross(bb-aa,cc-aa); return n[:,1].mean()
Pall_patch=P.reshape(-1,3)
if face_ny(Pall_patch,pidx)>0: pidx=pidx[:,::-1]
# ---- combine refined body + patch ----
offp=len(BP)
allP=np.vstack([BP,Pall_patch]); allN=np.vstack([BN,N.reshape(-1,3)])
allT=np.vstack([Tb,np.clip(T.reshape(-1,3),0,1)])
allW=np.concatenate([np.zeros(len(BP)),W.reshape(-1)])
allR=np.concatenate([np.full(len(BP),0.55),Rg.reshape(-1)])
# soft groin crease shading along the patch side boundaries (both body and patch)
axall=np.abs(allP[:,0]); zall=allP[:,2]
crease=np.exp(-((axall-0.0125)/0.0048)**2)*smooth(0.000,0.008,zall)*(1.0-smooth(0.048,0.064,zall))
allT=np.clip(allT*(1.0-0.16*crease)[:,None],0,1); allR=np.clip(allR+0.06*crease,0,1)
allF=np.vstack([BI,pidx+offp])
doc={'source':'female_body_refined (58k verts) + sculpted vulva patch with 12mm outer band fitted to refined body surface, body-like outer normals, body tone/mottle/freckles, stray hair support',
     'units':'metres','positions':allP.tolist(),'normals':allN.tolist(),'indices':allF.reshape(-1).tolist(),
     'tones':np.clip(allT,0,1).tolist(),'wet':allW.tolist(),'rough':allR.tolist(),
     'patch':np.concatenate([np.zeros(len(BP)),np.ones(len(Pall_patch))]).tolist()}
json.dump(doc,open(OUT,'w'))
print('wrote',OUT,len(allP),'verts',len(allF),'tris')
