import sys, argparse, numpy as np
from PIL import Image, ImageFilter

def smooth(a,b,x):
    t=np.clip((x-a)/(b-a),0,1); return t*t*(3-2*t)

def bilinear(img, xs, ys):
    h, w, _ = img.shape
    xs = np.clip(xs, 0, w - 1.001); ys = np.clip(ys, 0, h - 1.001)
    x0 = np.floor(xs).astype(np.int32); y0 = np.floor(ys).astype(np.int32)
    x1 = x0 + 1; y1 = y0 + 1
    wx = (xs - x0)[..., None]; wy = (ys - y0)[..., None]
    return (img[y0, x0] * (1 - wx) + img[y0, x1] * wx) * (1 - wy) + (img[y1, x0] * (1 - wx) + img[y1, x1] * wx) * wy

def lens_effect(x, distort, ca):
    # subtle barrel distortion + radial chromatic aberration (R out, B in)
    if abs(distort) < 1e-6 and abs(ca) < 1e-6:
        return x
    h, w, _ = x.shape
    yy, xx = np.mgrid[0:h, 0:w].astype(np.float32)
    cx = (w - 1) / 2.0; cy = (h - 1) / 2.0
    dx = (xx - cx) / (w * 0.5); dy = (yy - cy) / (h * 0.5)
    r2 = dx * dx + dy * dy
    out = np.empty_like(x)
    for ch, shift in ((1, 0.0), (0, ca), (2, -ca)):
        scale = (1.0 + distort * r2 + shift * r2)
        sx = cx + (xx - cx) * scale
        sy = cy + (yy - cy) * scale
        out[..., ch] = bilinear(x[..., ch:ch+1], sx, sy)[..., 0]
    return np.clip(out, 0, 1)

def parse():
    p=argparse.ArgumentParser()
    p.add_argument('src'); p.add_argument('dst')
    p.add_argument('--exposure', type=float, default=1.0)
    p.add_argument('--contrast', type=float, default=1.06)
    p.add_argument('--pivot', type=float, default=0.48)
    p.add_argument('--saturation', type=float, default=1.05)
    p.add_argument('--warmth', type=float, default=0.0)
    p.add_argument('--lift', type=float, default=0.0)
    p.add_argument('--bloom', type=float, default=0.18)
    p.add_argument('--vignette', type=float, default=0.22)
    p.add_argument('--grain', type=float, default=0.010)
    p.add_argument('--sharpen', type=float, default=0.45)
    p.add_argument('--ca', type=float, default=0.0)
    p.add_argument('--distort', type=float, default=0.0)
    p.add_argument('--halation', type=float, default=0.0)
    p.add_argument('--clarity', type=float, default=0.0)
    p.add_argument('--edge_blur', type=float, default=0.0)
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
    x=(x-a.pivot)*a.contrast+a.pivot
    # saturation
    luma=(x*np.array([0.2126,0.7152,0.0722],dtype=np.float32)).sum(2,keepdims=True)
    x=luma+(x-luma)*a.saturation
    # warmth
    if a.warmth:
        x[:,:,0]*=1.0+a.warmth
        x[:,:,2]*=1.0-a.warmth
    x=np.clip(x,0,1)
    # subtle lens distortion + chromatic aberration (before optical glow)
    if a.distort or a.ca:
        x=lens_effect(x, a.distort, a.ca)
    # bloom from highlights
    if a.bloom>0:
        luma=(x*np.array([0.2126,0.7152,0.0722],dtype=np.float32)).sum(2)
        hl=np.clip((luma-0.68)/0.32,0,1)[...,None]*x
        hl_im=Image.fromarray(np.clip(hl*255,0,255).astype(np.uint8))
        radius=max(2.0, min(w,h)*0.012)
        blur=np.asarray(hl_im.filter(ImageFilter.GaussianBlur(radius))).astype(np.float32)/255.0
        x=np.clip(x+blur*a.bloom,0,1)
    # halation: warm glow around bright highlights
    if a.halation>0:
        luma=(x*np.array([0.2126,0.7152,0.0722],dtype=np.float32)).sum(2)
        hl=np.clip((luma-0.72)/0.28,0,1)[...,None]*x
        hl_im=Image.fromarray(np.clip(hl*255,0,255).astype(np.uint8))
        radius=max(3.0, min(w,h)*0.022)
        blur=np.asarray(hl_im.filter(ImageFilter.GaussianBlur(radius))).astype(np.float32)/255.0
        tint=np.array([1.0,0.52,0.32],dtype=np.float32)[None,None,:]
        x=np.clip(x+blur*tint*a.halation,0,1)
    # clarity: gentle local contrast on luminance
    if a.clarity>0:
        luma=(x*np.array([0.2126,0.7152,0.0722],dtype=np.float32)).sum(2)
        l_im=Image.fromarray(np.clip(luma*255,0,255).astype(np.uint8))
        radius=max(4.0, min(w,h)*0.008)
        base=np.asarray(l_im.filter(ImageFilter.GaussianBlur(radius))).astype(np.float32)/255.0
        delta=(luma-base)*a.clarity
        x=np.clip(x+delta[...,None],0,1)
    # subtle macro-lens falloff: soften the far periphery, keep centre sharp
    if a.edge_blur>0:
        blur_im=Image.fromarray(np.clip(x*255,0,255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(a.edge_blur))
        b=np.asarray(blur_im).astype(np.float32)/255.0
        yy,xx=np.mgrid[0:h,0:w].astype(np.float32)
        cx=(w-1)/2; cy=(h-1)/2
        r=np.sqrt(((xx-cx)/(w*0.5))**2+((yy-cy)/(h*0.5))**2)/1.4142
        m=smooth(0.55,0.98,r)[...,None]
        x=np.clip(x*(1-m)+b*m,0,1)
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
