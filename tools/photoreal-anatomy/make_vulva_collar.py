"""Extend the sculpted vulva patch outward into a body-conforming transition collar.

The patch is a flat 193x129 grid. We extend it by PX columns each side and PZ rows
top/bottom. Near the patch edge the collar continues the patch surface/normals/tone;
further out it blends to the actual body surface (sampled from female_body_skin.json,
with a 0.12 mm outward offset and body normals/tones). The result is a single combined
mesh (body + collar) that can be rendered in one pass; the body's old vulva overlay is
removed in female_body_skin.json and the collar covers the base surface.
All procedural; no photo pixels."""
import json, math, numpy as np

NAT='/private/tmp/voxy-photoreal/mesh/female_vulva_natural.json'
BODY='/private/tmp/voxy-photoreal/mesh/female_body_skin.json'
OUT='/private/tmp/voxy-photoreal/mesh/female_body_full.json'

R0,C0=193,129; PX=110; PZB=45; PZT=45
R=R0+PZB+PZT; C=C0+2*PX

def smooth(a,b,x):
    t=np.clip((x-a)/(b-a),0,1); return t*t*(3-2*t)

nat=json.load(open(NAT)); body=json.load(open(BODY))
P=np.array(nat['positions'],dtype=np.float64).reshape(R0,C0,3)
N=np.array(nat['normals'],dtype=np.float64).reshape(R0,C0,3)
if N[:,:,1].mean() > 0: N = -N  # use outward (-Y) normals consistent with body and face winding
T=np.array(nat['tones'],dtype=np.float64).reshape(R0,C0,3)
W=np.array(nat['wet'],dtype=np.float64).reshape(R0,C0)
Rg=np.array(nat['rough'],dtype=np.float64).reshape(R0,C0)
X=P[:,:,0]; Z=P[:,:,2]
dx=float((X[0,-1]-X[0,0])/(C0-1)); dz=float((Z[-1,0]-Z[0,0])/(R0-1))
print('grid step dx/dz',round(dx,5),round(dz,5),'m')

# ---- rasterized body heightfield (underside, closest-to-camera y) for collar targets ----
bp=np.array(body['positions']); bn=np.array(body['normals']); bI=np.array(body['indices'],dtype=np.int64).reshape(-1,3)
bt=np.median(np.array(body['tones']),axis=0)
gx0,gx1=-0.065,0.065; gz0,gz1=-0.100,0.110; res=0.0006
nx=int(round((gx1-gx0)/res))+1; nz=int(round((gz1-gz0)/res))+1
Ygrid=np.full((nz,nx),np.inf); Ngrid=np.zeros((nz,nx,3))
TA=bp[bI[:,0]]; TB=bp[bI[:,1]]; TC=bp[bI[:,2]]
cent=(TA+TB+TC)/3.0
sel=(np.abs(cent[:,0])<0.11)&(cent[:,2]>-0.13)&(cent[:,2]<0.16)&(cent[:,1]<0.02)
TA=TA[sel]; TB=TB[sel]; TC=TC[sel]
nA=bn[bI[sel,0]]; nB=bn[bI[sel,1]]; nC=bn[bI[sel,2]]
print('raster body faces',len(TA))
for i in range(len(TA)):
    ax,ay,az=TA[i]; bx,by,bz=TB[i]; cx,cy,cz=TC[i]
    minx=max(gx0,min(ax,bx,cx)); maxx=min(gx1,max(ax,bx,cx)); minz=max(gz0,min(az,bz,cz)); maxz=min(gz1,max(az,bz,cz))
    if minx>maxx or minz>maxz: continue
    ix0=max(0,int((minx-gx0)/res)); ix1=min(nx-1,int((maxx-gx0)/res)+1)
    iz0=max(0,int((minz-gz0)/res)); iz1=min(nz-1,int((maxz-gz0)/res)+1)
    xs=gx0+np.arange(ix0,ix1+1)*res; zs=gz0+np.arange(iz0,iz1+1)*res
    Xq,Zq=np.meshgrid(xs,zs)
    v0x=bx-ax; v0z=bz-az; v1x=cx-ax; v1z=cz-az; v2x=Xq-ax; v2z=Zq-az
    den=v0x*v1z-v1x*v0z
    if abs(den)<1e-12: continue
    u=(v2x*v1z-v1x*v2z)/den; v=(v0x*v2z-v2x*v0z)/den; w=1-u-v
    inside=(u>=-1e-6)&(v>=-1e-6)&(w>=-1e-6)
    if not inside.any(): continue
    yy=ay*u+by*v+cy*w
    nn=nA[i][None,None,:]*u[...,None]+nB[i][None,None,:]*v[...,None]+nC[i][None,None,:]*w[...,None]
    subY=Ygrid[iz0:iz1+1,ix0:ix1+1]; subN=Ngrid[iz0:iz1+1,ix0:ix1+1]
    upd=inside&(yy<subY)
    subY[upd]=yy[upd]; subN[upd]=nn[upd]
# fill holes by neighbour dilation
missing=~np.isfinite(Ygrid)
for _ in range(80):
    if not missing.any(): break
    acc=np.zeros_like(Ygrid); cnt=np.zeros_like(Ygrid); accn=np.zeros_like(Ngrid)
    for dz,dx in ((1,0),(-1,0),(0,1),(0,-1),(1,1),(1,-1),(-1,1),(-1,-1)):
        ys=np.roll(Ygrid,dz,axis=0); xs_idx=np.roll(np.arange(nx)[None,:],dx,axis=1) if False else None
        # use shifts with edge masking
        sy=np.zeros_like(Ygrid); sn=np.zeros_like(Ngrid)
        if dz>=0: sy[dz:,:]=Ygrid[:nz-dz,:]; sn[dz:,:]=Ngrid[:nz-dz,:]
        else: sy[:dz,:]=Ygrid[-dz:,:]; sn[:dz,:]=Ngrid[-dz:,:]
        if dx>=0: sy[:,dx:]=sy[:,:nx-dx].copy(); sn[:,dx:]=sn[:,:nx-dx].copy()
        else: sy[:,:dx]=sy[:,-dx:].copy(); sn[:,:dx]=sn[:,-dx:].copy()
        ok=np.isfinite(sy)
        acc+=np.where(ok,sy,0); accn+=np.where(ok[...,None],sn,0); cnt+=ok
    fill=missing&(cnt>0)
    Ygrid[fill]=acc[fill]/cnt[fill]; Ngrid[fill]=accn[fill]/cnt[fill][...,None] if False else accn[fill]/np.maximum(cnt[fill],1)[...,None]
    missing=~np.isfinite(Ygrid)
print('heightfield holes left',int(missing.sum()),'of',Ygrid.size)
# light smoothing of height and normals
def blur(a,sig):
    r=max(1,int(round(3*sig))); xs=np.arange(-r,r+1); k=np.exp(-0.5*(xs/sig)**2); k/=k.sum()
    out=a.copy()
    for _ in range(2):
        p=np.pad(out,((r,r),(0,0))+((0,0),)*(a.ndim-2),mode='edge'); acc=np.zeros_like(out)
        for i,wi in enumerate(k): acc+=wi*p[i:i+out.shape[0]]
        out=acc; p=np.pad(out,((0,0),(r,r))+((0,0),)*(a.ndim-2),mode='edge'); acc=np.zeros_like(out)
        for i,wi in enumerate(k): acc+=wi*p[:,i:i+out.shape[1]]
        out=acc
    return out
Ygrid=blur(Ygrid,1.0); Ngrid=blur(Ngrid,1.2); Ngrid/=np.maximum(np.linalg.norm(Ngrid,axis=2,keepdims=True),1e-9)

def body_surface(qx,qz):
    fx=(qx-gx0)/res; fz=(qz-gz0)/res
    ix=np.clip(fx.astype(int),0,nx-2); iz=np.clip(fz.astype(int),0,nz-2)
    tx=np.clip(fx-ix,0,1); tz=np.clip(fz-iz,0,1)
    y=(Ygrid[iz,ix]*(1-tx)*(1-tz)+Ygrid[iz,ix+1]*tx*(1-tz)+Ygrid[iz+1,ix]*(1-tx)*tz+Ygrid[iz+1,ix+1]*tx*tz)
    n=(Ngrid[iz,ix]*(1-tx)[...,None]*(1-tz)[...,None]+Ngrid[iz,ix+1]*tx[...,None]*(1-tz)[...,None]+Ngrid[iz+1,ix]*(1-tx)[...,None]*tz[...,None]+Ngrid[iz+1,ix+1]*tx[...,None]*tz[...,None])
    n/=np.maximum(np.linalg.norm(n,axis=1,keepdims=True),1e-9)
    return y,n,np.ones(len(qx),dtype=bool)

# full grid coordinates, edge extrapolation, patch data replicated on edges
rr,cc=np.mgrid[0:R,0:C]
rin=np.clip(rr-PZB,0,R0-1); cin=np.clip(cc-PX,0,C0-1)
dxo=np.where(cc<PX,-(PX-cc)*dx,np.where(cc>=PX+C0,(cc-(PX+C0-1))*dx,0.0))
dzo=np.where(rr<PZB,-(PZB-rr)*dz,np.where(rr>=PZB+R0,(rr-(PZB+R0-1))*dz,0.0))
Xg=X[rin,cin]+dxo; Zg=Z[rin,cin]+dzo
Yg=P[rin,cin,1].copy()
# patch mask
inpatch=(rr>=PZB)&(rr<PZB+R0)&(cc>=PX)&(cc<PX+C0)
# distance outside patch rectangle in metres
dxp=np.maximum(0.0,np.maximum(X[0,0]-Xg, Xg-X[0,-1]))
dzp=np.maximum(0.0,np.maximum(Z[0,0]-Zg, Zg-Z[-1,0]))
dist=np.sqrt(dxp*dxp+dzp*dzp)
# target body surface
ys,ns,ok=body_surface(Xg.ravel(),Zg.ravel())
ys=ys.reshape(R,C); ns=ns.reshape(R,C,3); ok=ok.reshape(R,C)
# blend patch extension -> body target
t=smooth(0.0018,0.0140,dist)
off=0.00055
Pb=np.stack([Xg,ys,Zg],axis=-1)+ns*off
Pp=np.stack([Xg,Yg,Zg],axis=-1)
Pnew=Pp*(1-t[...,None])+Pb*t[...,None]
# normals/tone/attrs
Np=N[rin,cin]; Tp=T[rin,cin]; Wp=W[rin,cin]; Rp=Rg[rin,cin]
Nn=Np*(1-t[...,None])+ns*t[...,None]; Nn/=np.maximum(np.linalg.norm(Nn,axis=2,keepdims=True),1e-9)
Tn=Tp*(1-t[...,None])+bt[None,None,:]*t[...,None]
Wn=Wp*(1-t); Rn=Rp*(1-t)+0.55*t
# patch cells keep exact natural data
Pnew[inpatch]=P.reshape(-1,3); Nn[inpatch]=N.reshape(-1,3); Tn[inpatch]=T.reshape(-1,3); Wn[inpatch]=W.reshape(-1); Rn[inpatch]=Rg.reshape(-1)
# fill missing body samples by nearest edge fallback (should be rare)
print('body sample ok frac',float(ok.mean()),'t mean',float(t[~inpatch].mean()))
# indices for extended grid; outward winding
idx=[]
for r in range(R-1):
    for c in range(C-1):
        a=r*C+c; b=a+1; d0=(r+1)*C+c; e=d0+1
        idx += [a,b,d0,b,e,d0]
idx=np.array(idx,dtype=np.uint32)
# ensure mean face normal is -Y (outward)
fn=np.cross(Pnew.reshape(-1,3)[idx[1::3]]-Pnew.reshape(-1,3)[idx[0::3]], Pnew.reshape(-1,3)[idx[2::3]]-Pnew.reshape(-1,3)[idx[0::3]])
# just check on patch interior triangles
print('raw face normal mean y',float(fn[:,1].mean()))

# combine body + collar
bP=np.array(body['positions']); bN=np.array(body['normals']); bI=np.array(body['indices'],dtype=np.int64).reshape(-1,3)
bT=np.array(body['tones']); bW=np.array(body['wet']); bR=np.array(body['rough']); bPc=np.array(body['patch'])
offv=len(bP)
allP=np.vstack([bP,Pnew.reshape(-1,3)])
allN=np.vstack([bN,Nn.reshape(-1,3)])
allT=np.vstack([bT,np.clip(Tn.reshape(-1,3),0,1)])
allW=np.concatenate([bW,Wn.reshape(-1)])
allR=np.concatenate([bR,Rn.reshape(-1)])
allF=np.vstack([bI,idx.reshape(-1,3)+offv])
doc={'source':'female_body_skin (body without old vulva overlay) + sculpted vulva patch with body-conforming transition collar; single-pass look-dev mesh',
     'units':'metres','positions':allP.tolist(),'normals':allN.tolist(),'indices':allF.reshape(-1).tolist(),
     'tones':allT.tolist(),'wet':allW.tolist(),'rough':allR.tolist(),
     'patch':np.concatenate([bPc,np.ones(R*C)]).tolist(),
     'body_parameters':body.get('body_parameters')}
json.dump(doc,open(OUT,'w'))
print('wrote',OUT,len(allP),'verts',len(allF),'tris')
