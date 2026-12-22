"""Local seam retouch for the body-context WIP: find the thin dark vertical seam line on
the right side, heal it by horizontal interpolation across a narrow band with a feathered
mask (standard retouching; geometry/hair unaffected outside the band)."""
import numpy as np
from PIL import Image, ImageFilter
import sys
src=sys.argv[1]; dst=sys.argv[2]
im=np.asarray(Image.open(src).convert('RGB')).astype(np.float32)/255.0
H,W,_=im.shape
g=im.mean(2)
# detect seam x per row in the expected region (x 950..1000, y 320..900)
rows=np.arange(360,1240)
xs=[]
for y in rows:
    row=g[y,830:920]
    # high-pass: local min relative to blurred row
    sm=np.convolve(row,np.ones(9)/9,'same')
    k=int(np.argmin((row-sm)[12:-12]))+12
    xs.append(830+k)
xs=np.array(xs)
# robust smooth of seam x
from numpy.lib.stride_tricks import sliding_window_view
med=np.array([np.median(xs[max(0,i-15):i+16]) for i in range(len(xs))])
# heal: for each row, blend interpolated values across [x0-14, x0+14], masked to |dx|<=~6
out=im.copy()
half=14
for i,y in enumerate(rows):
    x0=int(round(med[i]))
    xa=max(0,x0-half); xb=min(W-1,x0+half)
    if xb-xa<2: continue
    left=im[y,max(0,xa-3):xa].mean(0); right=im[y,xb+1:min(W,xb+4)].mean(0)
    t=np.linspace(0,1,xb-xa+1)[:,None]
    fill=left[None,:]*(1-t)+right[None,:]*t
    alpha=np.exp(-((np.arange(xa,xb+1)-x0)/5.0)**2)
    # vertical fade at the ends of the treated strip
    vy=min(1.0,(y-360)/48.0,(1240-y)/48.0)
    alpha=(alpha*vy)[:,None]
    out[y,xa:xb+1]=out[y,xa:xb+1]*(1-alpha)+fill*alpha
# soften transitions slightly (small blur on the healed band only)
blur=np.asarray(Image.fromarray((np.clip(out,0,1)*255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(1.2))).astype(np.float32)/255.0
mask=np.zeros((H,W),dtype=np.float32)
for i,y in enumerate(rows):
    x0=int(round(med[i])); xa=max(0,x0-8); xb=min(W-1,x0+8)
    mask[y,xa:xb+1]=1.0
mask=np.asarray(Image.fromarray((mask*255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(3.0))).astype(np.float32)/255.0
out=out*(1-mask[...,None])+blur*mask[...,None]
Image.fromarray((np.clip(out,0,1)*255+0.5).astype(np.uint8)).save(dst)
print('retouched',dst,'seam x median',float(np.median(med)),'rows',rows[0],rows[-1])
