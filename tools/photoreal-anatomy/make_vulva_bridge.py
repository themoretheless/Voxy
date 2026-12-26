"""Integrate the sculpted vulva patch into the actual body mesh with a short bridge:
for every patch boundary vertex find the closest point on the body surface (3D), then
connect patch boundary -> mid ring -> body surface with a thin skin bridge (<= ~12 mm).
Single combined mesh (body + patch + bridge); body-context look-dev."""
import json, numpy as np
NAT='/private/tmp/voxy-photoreal/mesh/female_vulva_natural.json'
BODY='/private/tmp/voxy-photoreal/mesh/female_body_skin.json'
OUT='/private/tmp/voxy-photoreal/mesh/female_body_bridge.json'
R0,C0=193,129

def smooth(a,b,x):
    t=np.clip((x-a)/(b-a),0,1); return t*t*(3-2*t)

nat=json.load(open(NAT)); body=json.load(open(BODY))
P=np.array(nat['positions'],dtype=np.float64).reshape(R0,C0,3)
N=np.array(nat['normals'],dtype=np.float64).reshape(R0,C0,3)
if N[:,:,1].mean()>0: N=-N
T=np.array(nat['tones'],dtype=np.float64).reshape(R0,C0,3)
W=np.array(nat['wet'],dtype=np.float64).reshape(R0,C0)
Rg=np.array(nat['rough'],dtype=np.float64).reshape(R0,C0)
BP=np.array(body['positions'],dtype=np.float64); BN=np.array(body['normals'],dtype=np.float64)
BT=np.array(body['tones'],dtype=np.float64); BI=np.array(body['indices'],dtype=np.int64).reshape(-1,3)
bt=np.median(BT,axis=0)
# pass 35: match patch outer-skin tone to the body base tone; keep central vulva/mucosa tones
m_out = 1.0 - np.exp(-(((np.abs(P[:,:,0])/0.0075)**6) + ((np.abs(P[:,:,2]-0.025)/0.020)**6)))
m_out = np.clip(m_out, 0.0, 1.0)
patch_outer_tone=np.median(T[np.abs(P[:,:,0])>0.012],axis=0)
T = np.clip(T + (bt - patch_outer_tone)[None,None,:] * m_out[:,:,None], 0.0, 1.0)
print('patch',P.shape,'body',BP.shape,'patch_outer_tone',patch_outer_tone.round(3),'body_tone',bt.round(3))

# ---- pass 35: blend the outer 4 mm band of the patch onto the body surface ----
# edge distance in metres (grid is near-rectangular in x,z)
Xp=P[:,:,0]; Zp=P[:,:,2]
x0,x1=float(Xp.min()),float(Xp.max()); z0,z1=float(Zp.min()),float(Zp.max())
de=np.minimum(np.minimum(Xp-x0,x1-Xp),np.minimum(Zp-z0,z1-Zp))
band=0.0120
w=1.0-smooth(0.0,band,de)  # 1 at boundary, 0 at 4 mm inside
sel=np.where((w>0.001).reshape(-1))[0]
print('band vertices',len(sel))
# candidate body triangles near pelvis
tri=BP[BI]; cent=tri.mean(1)
tsel=(np.abs(cent[:,0])<0.085)&(cent[:,2]>-0.095)&(cent[:,2]<0.110)&(cent[:,1]<0.02)
tris=tri[tsel]; tis=BI[tsel]
print('candidate body tris',len(tris))
def closest_on_tris(q, A, B, C):
    ab=B-A; ac=C-A; ap=q-A
    d1=(ab*ap).sum(-1); d2=(ac*ap).sum(-1)
    bp=q-B; d3=(ab*bp).sum(-1); d4=(ac*bp).sum(-1)
    cp=q-C; d5=(ab*cp).sum(-1); d6=(ac*cp).sum(-1)
    vc=d1*d4-d3*d2; vb=d5*d2-d1*d6; va=d3*d6-d5*d4
    denom=va+vb+vc; denom=np.where(np.abs(denom)<1e-18,1e-18,denom)
    v=vb/denom; ww=vc/denom
    cp_=A+ab*v[:,None]+ac*ww[:,None]
    m1=(d1<=0)&(d2<=0); cp_[m1]=A[m1]
    m2=(d3>=0)&(d4<=d3); cp_[m2]=B[m2]
    m3=(d6>=0)&(d5<=d6); cp_[m3]=C[m3]
    m4=(vc<=0)&(d1>=0)&(d3<=0); t=(d1/(d1-d3+1e-18))[m4]; cp_[m4]=A[m4]+ab[m4]*t[:,None]
    m5=(vb<=0)&(d2>=0)&(d6<=0); t=(d2/(d2-d6+1e-18))[m5]; cp_[m5]=A[m5]+ac[m5]*t[:,None]
    m6=(va<=0)&((d4-d3)>=0)&((d5-d6)>=0); t=((d4-d3)/((d4-d3)+(d5-d6)+1e-18))[m6]; cp_[m6]=B[m6]+(C[m6]-B[m6])*t[:,None]
    return cp_
Pflat=P.reshape(-1,3); Nflat=N.reshape(-1,3); Tflat=T.reshape(-1,3); Wflat=W.reshape(-1); Rflat=Rg.reshape(-1)
Pnew=Pflat.copy(); Nnew=Nflat.copy(); Tnew=Tflat.copy(); Wnew=Wflat.copy(); Rnew=Rflat.copy()
D=[]
for s0 in range(0,len(sel),200):
    idxs=sel[s0:s0+200]; qs=Pflat[idxs]
    for i,q in zip(idxs,qs):
        cp=closest_on_tris(q,tris[:,0],tris[:,1],tris[:,2])
        dd=np.linalg.norm(cp-q,axis=1); k=int(dd.argmin()); cpt=cp[k]
        A,B,C=tris[k]; v0=B-A; v1=C-A; v2=cpt-A
        d00=v0@v0; d01=v0@v1; d11=v1@v1; d20=v2@v0; d21=v2@v1; den=d00*d11-d01*d01
        vv=(d11*d20-d01*d21)/den; ww=(d00*d21-d01*d20)/den; uu=1-vv-ww
        nn=BN[tis[k,0]]*uu+BN[tis[k,1]]*vv+BN[tis[k,2]]*ww; nn/=max(np.linalg.norm(nn),1e-9)
        if nn[1]>0: nn=-nn
        ww_=float(w.reshape(-1)[i])
        # target on body + 0.2mm offset
        target=cpt-nn*0.00150
        Pnew[i]=(1-ww_)*Pflat[i]+ww_*target
        nn2=(1-ww_)*Nflat[i]+ww_*nn; nn2/=max(np.linalg.norm(nn2),1e-9); Nnew[i]=nn2
        Tnew[i]=(1-ww_)*Tflat[i]+ww_*bt
        Wnew[i]=(1-ww_)*Wflat[i]
        Rnew[i]=(1-ww_)*Rflat[i]+ww_*0.55
        D.append(float(dd[k]))
D=np.array(D)
print('band->body dist mm: median',round(float(np.median(D))*1000,1),'p90',round(float(np.quantile(D,.9))*1000,1),'max',round(float(D.max())*1000,1))
P=Pnew.reshape(R0,C0,3); N=Nnew.reshape(R0,C0,3); T=Tnew.reshape(R0,C0,3); W=Wnew.reshape(R0,C0); Rg=Rnew.reshape(R0,C0)

# pass 36: blend outer-skin normals toward the body normal field (lit as part of the body)
m_on = 1.0 - np.exp(-(((np.abs(P[:,:,0])/0.0075)**6) + ((np.abs(P[:,:,2]-0.025)/0.020)**6)))
m_on = np.clip(m_on, 0.0, 1.0).reshape(-1)
sel2 = np.where(m_on > 0.02)[0]
# candidate body vertices near pelvis for nearest-surface-normal approximation
bv = (np.abs(BP[:,0])<0.085)&(BP[:,2]>-0.095)&(BP[:,2]<0.110)&(BP[:,1]<0.02)
BV=BP[bv]; BVN=BN[bv]; BVN=np.where(BVN[:,1:2]>0, -BVN, BVN)
Nflat2=N.reshape(-1,3).copy()
for s0 in range(0,len(sel2),500):
    idxs=sel2[s0:s0+500]; qs=P.reshape(-1,3)[idxs]
    d2=((qs[:,None,:]-BV[None,:,:])**2).sum(2)
    k=6; near=np.argpartition(d2,k,axis=1)[:,:k]
    dd=np.take_along_axis(d2,near,axis=1); ww=np.exp(-dd/(2*0.006**2)); ww/=ww.sum(1,keepdims=True)
    nn=(BVN[near]*ww[...,None]).sum(1); nn/=np.maximum(np.linalg.norm(nn,axis=1,keepdims=True),1e-9)
    wm=m_on[idxs][:,None]
    n2=(1-wm)*Nflat2[idxs]+wm*nn
    n2/=np.maximum(np.linalg.norm(n2,axis=1,keepdims=True),1e-9)
    Nflat2[idxs]=n2
N=Nflat2.reshape(R0,C0,3)
print('outer normals blended to body for',len(sel2),'verts')

# patch grid indices
pidx=[]
for r in range(R0-1):
    for c in range(C0-1):
        a=r*C0+c; b=a+1; d0=(r+1)*C0+c; e=d0+1
        pidx += [a,b,d0,b,e,d0]
pidx=np.array(pidx,dtype=np.int64).reshape(-1,3)
# combine: body + fitted patch (patch band tucked slightly under the body surface)
offp=len(BP)
allP=np.vstack([BP,P.reshape(-1,3)])
allN=np.vstack([BN,N.reshape(-1,3)])
allT=np.vstack([BT,np.clip(T.reshape(-1,3),0,1)])
allW=np.concatenate([np.zeros(len(BP)),W.reshape(-1)])
allR=np.concatenate([np.full(len(BP),0.55),Rg.reshape(-1)])
allF=np.vstack([BI,pidx+offp])
# pass 38: body local tone matching near the vulva (rosier / gently mottled, slightly darker right band)
nbody=len(BP)
xb=allP[:nbody,0]; zb=allP[:nbody,2]
near=np.exp(-((np.abs(xb)-0.026)/0.018)**2)*smooth(-0.020,0.000,zb)*(1.0-smooth(0.070,0.090,zb))
mottle=0.018*np.sin(2*np.pi*(xb*61+0.37*np.sin(zb*137)))+0.010*np.sin(2*np.pi*(xb*127+zb*67+0.3))
rb=smooth(0.014,0.019,xb)*(1.0-smooth(0.038,0.050,xb))*smooth(0.000,0.009,zb)*(1.0-smooth(0.056,0.072,zb))
bmottle=0.026*np.sin(2*np.pi*(xb*71+0.4*np.sin(zb*93)))+0.015*np.sin(2*np.pi*(xb*149+zb*59+0.7))
allT[:nbody,0]+=near*(0.012+mottle)-0.036*rb+bmottle*rb
allT[:nbody,1]+=near*(-0.006+0.5*mottle)-0.032*rb+0.8*bmottle*rb
allT[:nbody,2]+=near*(-0.012+0.3*mottle)-0.034*rb+0.6*bmottle*rb
allT[:nbody]=np.clip(allT[:nbody],0,1)
# pass 36: soft natural groin-crease shading along the patch side boundaries (masks the
# remaining seam line as a skin fold; applied to both body and patch)
axall=np.abs(allP[:,0]); zall=allP[:,2]
crease=np.exp(-((axall-0.0125)/0.0048)**2)*smooth(0.000,0.008,zall)*(1.0-smooth(0.048,0.064,zall))
allT=np.clip(allT*(1.0-0.16*crease)[:,None],0,1)
allR=np.clip(allR+0.06*crease,0,1)
doc={'source':'female_body_skin + sculpted vulva patch with 12mm outer band fitted onto body+normals matched+groin crease shading (body-context look-dev)',
     'units':'metres','positions':allP.tolist(),'normals':allN.tolist(),'indices':allF.reshape(-1).tolist(),
     'tones':np.clip(allT,0,1).tolist(),'wet':allW.tolist(),'rough':allR.tolist(),
     'patch':np.concatenate([np.zeros(len(BP)),np.ones(len(P.reshape(-1,3)))]).tolist()}
json.dump(doc,open(OUT,'w'))
print('wrote',OUT,len(allP),'verts',len(allF),'tris')
