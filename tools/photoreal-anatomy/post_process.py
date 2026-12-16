import sys, argparse, numpy as np
from PIL import Image, ImageFilter

def smooth(a,b,x):
    t=np.clip((x-a)/(b-a),0,1); return t*t*(3-2*t)

def parse():
    p=argparse.ArgumentParser()
    p.add_argument('src'); p.add_argument('dst')
    p.add_argument('--exposure', type=float, default=1.0)
    p.add_argument('--contrast', type=float, default=1.06)
    p.add_argument('--saturation', type=float, default=1.05)
    p.add_argument('--warmth', type=float, default=0.0)
    p.add_argument('--lift', type=float, default=0.0)
    p.add_argument('--bloom', type=float, default=0.18)
    p.add_argument('--vignette', type=float, default=0.22)
    p.add_argument('--grain', type=float, default=0.010)
    p.add_argument('--sharpen', type=float, default=0.45)
    p.add_argument('--width', type=int, default=0)
    p.add_argument('--height', type=int, default=0)
    return p.parse_args()

def main():
    a=parse()
    im=Image.open(a.src).convert('RGB')
    if a.width and a.height:
        im=im.resize((a.width,a.height), Image.LANCZOS)
    arr=np.asarray(im).astype(np.float32)/255.0
    h,w,_=arr.shape
    # exposure + lift + contrast pivot 0.48
    x=arr*a.exposure
    x=np.clip(x,0,1)
    x=x*(1-a.lift)+a.lift*0.18
    x=(x-0.48)*a.contrast+0.48
    # saturation
    luma=(x*np.array([0.2126,0.7152,0.0722],dtype=np.float32)).sum(2,keepdims=True)
    x=luma+(x-luma)*a.saturation
    # warmth
    if a.warmth:
        x[:,:,0]*=1.0+a.warmth
        x[:,:,2]*=1.0-a.warmth
    x=np.clip(x,0,1)
    # bloom from highlights
    if a.bloom>0:
        luma=(x*np.array([0.2126,0.7152,0.0722],dtype=np.float32)).sum(2)
        hl=np.clip((luma-0.68)/0.32,0,1)[...,None]*x
        hl_im=Image.fromarray(np.clip(hl*255,0,255).astype(np.uint8))
        radius=max(2.0, min(w,h)*0.012)
        blur=np.asarray(hl_im.filter(ImageFilter.GaussianBlur(radius))).astype(np.float32)/255.0
        x=np.clip(x+blur*a.bloom,0,1)
    # vignette
    if a.vignette>0:
        yy,xx=np.mgrid[0:h,0:w].astype(np.float32)
        cx=(w-1)/2; cy=(h-1)/2
        r=np.sqrt(((xx-cx)/(w*0.5))**2+((yy-cy)/(h*0.5))**2)/1.4142
        v=1.0-a.vignette*smooth(0.35,1.0,r)
        x*=v[...,None]
    # grain (luminance noise, stronger in midtones)
    if a.grain>0:
        rng=np.random.default_rng(20261216)
        luma=(x*np.array([0.2126,0.7152,0.0722],dtype=np.float32)).sum(2)
        n=rng.normal(0.0,1.0,(h,w)).astype(np.float32)
        n*=a.grain*(0.55+0.45*(1.0-np.abs(luma*2-1)))
        x=np.clip(x+n[...,None],0,1)
    # sharpen (unsharp mask)
    out=np.clip(x*255,0,255).astype(np.uint8)
    out_im=Image.fromarray(out)
    if a.sharpen>0:
        out_im=out_im.filter(ImageFilter.UnsharpMask(radius=1.15, percent=int(a.sharpen*100), threshold=2))
    out_im.save(a.dst)
    print('POST', a.src, '->', a.dst, out_im.size)

if __name__=='__main__':
    main()
