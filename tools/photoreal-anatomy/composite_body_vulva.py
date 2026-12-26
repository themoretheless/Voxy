"""Composite the transparent vulva overlay pass over the full-body pass with a feathered
elliptical mask, using camera projection to place the mask. Purely procedural renders."""
import argparse, math, numpy as np
from PIL import Image

def smooth(a,b,x):
    t=np.clip((x-a)/(b-a),0,1); return t*t*(3-2*t)

def parse():
    p=argparse.ArgumentParser()
    p.add_argument('body'); p.add_argument('overlay'); p.add_argument('out')
    p.add_argument('--eye', nargs=3, type=float, default=(0.028,-0.300,0.045))
    p.add_argument('--target', nargs=3, type=float, default=(0.0,-0.055,0.010))
    p.add_argument('--lens', type=float, default=35.0)
    p.add_argument('--resx', type=int, default=1200); p.add_argument('--resy', type=int, default=1800)
    p.add_argument('--center', nargs=3, type=float, default=(0.0,-0.055,0.007))
    p.add_argument('--rx', type=float, default=0.034); p.add_argument('--rz', type=float, default=0.082)
    p.add_argument('--feather', nargs=2, type=float, default=(0.72,1.0))
    p.add_argument('--exposure', type=float, default=1.0)
    p.add_argument('--match', nargs=2, type=float, default=None, help='ring r0 r1 for color matching overlay to body')
    p.add_argument('--ring-dark', type=float, default=0.0)
    p.add_argument('--ring-range', nargs=2, type=float, default=(0.70,1.18))
    p.add_argument('--edge-dark', type=float, default=0.0)
    p.add_argument('--edge-range', nargs=2, type=float, default=(0.45,1.0))
    return p.parse_args()

def main():
    a=parse()
    body=np.asarray(Image.open(a.body).convert('RGB')).astype(np.float32)/255.0
    ov_im=Image.open(a.overlay).convert('RGBA'); ov=np.asarray(ov_im).astype(np.float32)/255.0
    H,W,_=body.shape
    if ov.shape[:2]!=(H,W):
        ov=np.asarray(ov_im.resize((W,H),Image.LANCZOS)).astype(np.float32)/255.0
    # camera basis (matches aim_camera: up=(0,0,1))
    E=np.array(a.eye,dtype=np.float64); T=np.array(a.target,dtype=np.float64); upw=np.array([0.0,0.0,1.0])
    f=(T-E); f/=np.linalg.norm(f); r=np.cross(f,upw); r/=np.linalg.norm(r); u=np.cross(r,f)
    sh=24.0; sw=sh*W/H
    def project(P):
        d=np.asarray(P,dtype=np.float64)-E; z=float(d@f)
        xn=(d@r)/z; yn=(d@u)/z
        xndc=xn/((sw/2)/a.lens); yndc=yn/((sh/2)/a.lens)
        return ((xndc+1)*0.5*W, (1-(yndc+1)*0.5)*H)
    C=np.array(a.center); cx,cy=project(C)
    px,_=project(C+np.array([a.rx,0,0])); _,py=project(C+np.array([0,0,a.rz]))
    rxp=abs(px-cx); ryp=abs(py-cy)
    print(f'MASK center=({cx:.1f},{cy:.1f}) radii=({rxp:.1f},{ryp:.1f}) px')
    yy,xx=np.mgrid[0:H,0:W].astype(np.float32)
    rr=np.sqrt(((xx-cx)/max(rxp,1))**2+((yy-cy)/max(ryp,1))**2)
    mask=1.0-smooth(a.feather[0],a.feather[1],rr)
    ov_rgb=np.clip(ov[...,:3]*a.exposure,0,1)
    gain=np.ones(3,dtype=np.float32)
    if a.match is not None:
        ring=(rr>=a.match[0])&(rr<=a.match[1])&(ov[...,3]>0.95)
        if ring.sum()>50:
            mb=body[ring].mean(axis=0); mo=ov_rgb[ring].mean(axis=0)
            gain=np.clip(mb/np.maximum(mo,1e-4),0.45,2.2)
            ov_rgb=np.clip(ov_rgb*gain,0,1)
            print('MATCH gain',gain.round(3).tolist(),'body ring',mb.round(3).tolist(),'overlay ring',mo.round(3).tolist())
    alpha=np.clip(mask*ov[...,3],0,1)[...,None]
    body_l=body.copy(); ov_l=ov_rgb.copy()
    rr2=np.sqrt(((xx-cx)/max(rxp,1))**2+((yy-cy)/max(ryp,1))**2)
    if a.ring_dark>0:
        shade=1.0-a.ring_dark*smooth(a.ring_range[0],a.ring_range[1],rr2)
        body_l=body_l*shade[...,None]; ov_l=ov_l*shade[...,None]
    if a.edge_dark>0:
        eg=1.0-a.edge_dark*smooth(a.edge_range[0],a.edge_range[1],rr2)
        ov_l=ov_l*eg[...,None]
    out=body_l*(1-alpha)+ov_l*alpha
    out=np.clip(out,0,1)
    Image.fromarray((out*255+0.5).astype(np.uint8)).save(a.out)
    print('COMPOSITE',a.out,'alpha mean',float(alpha.mean()),'coverage',float((alpha[...,0]>0.5).mean()))

if __name__=='__main__':
    main()
