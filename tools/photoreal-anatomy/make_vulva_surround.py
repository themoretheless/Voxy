"""Procedurally extend the vulva patch into a plausible pelvis/thigh surround:
inner thighs bulge outward/forward at the sides, mons pubis at the top, perineum below.
Single continuous mesh (no body mesh, no overlay): body-context look-dev."""
import json, numpy as np
NAT='/private/tmp/voxy-photoreal/mesh/female_vulva_natural.json'
OUT='/private/tmp/voxy-photoreal/mesh/female_vulva_surround.json'
R0,C0=193,129
PX=220; PZB=90; PZT=120
R=R0+PZB+PZT; C=C0+2*PX

def smooth(a,b,x):
    t=np.clip((x-a)/(b-a),0,1); return t*t*(3-2*t)

nat=json.load(open(NAT))
P=np.array(nat['positions'],dtype=np.float64).reshape(R0,C0,3)
T=np.array(nat['tones'],dtype=np.float64).reshape(R0,C0,3)
W=np.array(nat['wet'],dtype=np.float64).reshape(R0,C0)
Rg=np.array(nat['rough'],dtype=np.float64).reshape(R0,C0)
X=P[:,:,0]; Z=P[:,:,2]; Y=P[:,:,1]
# patch footprint (true min/max)
xmin,xmax=float(X.min()),float(X.max()); zmin,zmax=float(Z.min()),float(Z.max())
dx=float((X[0,-1]-X[0,0])/(C0-1)); dz=float((Z[-1,0]-Z[0,0])/(R0-1))
print('patch footprint',xmin,xmax,zmin,zmax,'step',dx,dz)

rr,cc=np.mgrid[0:R,0:C]
rin=np.clip(rr-PZB,0,R0-1); cin=np.clip(cc-PX,0,C0-1)
# edge coordinates with linear extrapolation of the rectangular patch grid
dxo=np.where(cc<PX,-(PX-cc)*dx,np.where(cc>=PX+C0,(cc-(PX+C0-1))*dx,0.0))
dzo=np.where(rr<PZB,-(PZB-rr)*dz,np.where(rr>=PZB+R0,(rr-(PZB+R0-1))*dz,0.0))
Xg=X[rin,cin]+dxo; Zg=Z[rin,cin]+dzo
Yedge=Y[rin,cin]
inpatch=(rr>=PZB)&(rr<PZB+R0)&(cc>=PX)&(cc<PX+C0)

dxp=np.maximum(0.0,np.abs(Xg)-xmax)  # side extension distance
dzt=np.maximum(0.0,Zg-zmax)          # top (mons) extension
dzb=np.maximum(0.0,zmin-Zg)          # bottom (perineum) extension
# thigh drop: outward (-Y) with |x|, strongest around vulva level
zf=0.40+0.60*np.exp(-((Zg-0.012)/0.042)**2)
thigh=(0.070*smooth(0.002,0.050,dxp)+0.020*smooth(0.0,0.012,dxp))*zf
# soft groove between outer labia and inner thigh (recessed toward body, +Y)
groove=0.0045*np.exp(-((dxp-0.0085)/0.0048)**2)*zf
# mons pubis / lower belly mound (outward, -Y), centered
mons=0.013*smooth(0.0,0.045,dzt)*(0.45+0.55*np.exp(-(Xg/0.042)**2))
# gentle perineum slope
peri=0.0035*smooth(0.0,0.030,dzb)*(0.5+0.5*np.exp(-(Xg/0.035)**2))
Yext=Yedge-thigh+groove-mons-peri

# body tone for the surround, blended from patch edge tone near the boundary
bt=np.array([0.695,0.462,0.345])
# subtle variation: slightly lighter on thigh convexity, cooler/darker in the groove
tone_ext=np.tile(bt,(R,C,1))
tone_ext*= (1.0+0.015*smooth(0.01,0.05,dxp))[...,None]
tone_ext*= (1.0-0.06*np.exp(-((dxp-0.0085)/0.0050)**2)*zf)[...,None]
edgeT=T[rin,cin]
dist_out=np.sqrt(dxp*dxp+dzt*dzt+dzb*dzb)
we=1.0-smooth(0.0,0.007,dist_out)
Text=edgeT*(1-we[...,None])+tone_ext*we[...,None]
Wext=np.zeros((R,C)); Rext=np.full((R,C),0.55)

# assemble full grid
Pnew=np.stack([Xg,Yext,Zg],axis=-1)
Tnew=Text; Wnew=Wext; Rnew=Rext
Pnew[inpatch]=P.reshape(-1,3); Tnew[inpatch]=T.reshape(-1,3); Wnew[inpatch]=W.reshape(-1); Rnew[inpatch]=Rg.reshape(-1)
# normals from grid (outward -Y)
dv=np.zeros_like(Pnew); dv[1:-1,:,:]=Pnew[2:,:,:]-Pnew[:-2,:,:]; dv[0,:,:]=Pnew[1,:,:]-Pnew[0,:,:]; dv[-1,:,:]=Pnew[-1,:,:]-Pnew[-2,:,:]
du=np.roll(Pnew,-1,axis=1)-np.roll(Pnew,1,axis=1)
N=np.cross(dv,du); N/=np.maximum(np.linalg.norm(N,axis=2,keepdims=True),1e-12)
# orient outward: use patch interior reference old normals flipped outward
natN=np.array(nat['normals'],dtype=np.float64).reshape(R0,C0,3)
if natN[:,:,1].mean()>0: natN=-natN
ref=N[PZB:PZB+R0,PX:PX+C0]
if np.mean(np.sum(ref*natN,axis=2))<0: N=-N
for _ in range(2):
    k=N.copy()
    # 3x3 box smooth
    acc=np.zeros_like(k); cnt=0
    for dy in (-1,0,1):
        for dxx in (-1,0,1):
            acc+=np.roll(np.roll(k,dy,axis=0),dxx,axis=1); cnt+=1
    N=acc/cnt; N/=np.maximum(np.linalg.norm(N,axis=2,keepdims=True),1e-12)

idx=[]
for r in range(R-1):
    for c in range(C-1):
        a=r*C+c; b=a+1; d0=(r+1)*C+c; e=d0+1
        idx += [a,b,d0,b,e,d0]
idx=np.array(idx,dtype=np.uint32)
doc={'source':'procedural pelvis/thigh surround around sculpted vulva patch (single continuous grid; body-context look-dev)',
     'units':'metres','positions':Pnew.reshape(-1,3).tolist(),'normals':N.reshape(-1,3).tolist(),'indices':idx.tolist(),
     'tones':np.clip(Tnew.reshape(-1,3),0,1).tolist(),'wet':Wnew.reshape(-1).tolist(),'rough':Rnew.reshape(-1).tolist(),
     'patch':np.ones(R*C).tolist()}
json.dump(doc,open(OUT,'w'))
print('wrote',OUT,len(Pnew.reshape(-1,3)),'verts',len(idx)//3,'tris; bounds x',float(Xg.min()),float(Xg.max()),'z',float(Zg.min()),float(Zg.max()),'y',float(Yext.min()),float(Yext.max()))
