from PIL import Image, ImageDraw, ImageFont
import os
FONT='/System/Library/Fonts/Supplemental/Arial.ttf'

def fit(im, h):
    w=round(im.width*h/im.height)
    return im.resize((w,h), Image.LANCZOS)

def sheet(before_path, after_path, out, title_before, title_after, height=1200):
    b=Image.open(before_path).convert('RGB'); a=Image.open(after_path).convert('RGB')
    b=fit(b,height); a=fit(a,height)
    pad=24; head=64; gap=24
    W=b.width+a.width+pad*2+gap; H=height+head+pad*2
    canvas=Image.new('RGB',(W,H),(18,18,20)); d=ImageDraw.Draw(canvas)
    try: font=ImageFont.truetype(FONT, 30); small=ImageFont.truetype(FONT, 22)
    except Exception: font=ImageFont.load_default(); small=font
    d.text((pad, 18), title_before, fill=(235,235,235), font=font)
    d.text((pad+b.width+gap, 18), title_after, fill=(235,235,235), font=font)
    canvas.paste(b,(pad,head)); canvas.paste(a,(pad+b.width+gap,head))
    d.text((pad, head+height+10), 'in-engine prototype (Voxy, 1 pass, 1024x768 / 576x768)', fill=(160,160,165), font=small)
    d.text((pad+b.width+gap, head+height+10), 'offline look-dev (Cycles path trace, SSS, HDRI/softboxes, DOF, film post; not real-time)', fill=(160,160,165), font=small)
    canvas.save(out)
    print('SHEET', out, canvas.size)

sheet('/private/tmp/voxy-anatomy-before/voxy-female-pelvic-vulva.png', '/private/tmp/voxy-photoreal/renders/labia_cycles.png', '/private/tmp/voxy-photoreal/renders/comparison_labia.png', 'BEFORE - in-engine prototype', 'AFTER - Cycles look-dev (offline)')
sheet('/private/tmp/voxy-anatomy-before/female-chest-cold.png', '/private/tmp/voxy-photoreal/renders/breasts_cold.png', '/private/tmp/voxy-photoreal/renders/comparison_breasts.png', 'BEFORE - in-engine prototype', 'AFTER - Cycles look-dev (offline)')
