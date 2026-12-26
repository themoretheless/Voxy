#!/usr/bin/env python3
"""Verify the photoreal-anatomy deliverable state:
- all files referenced by report.json / BEST-OF.md / reference_stats exist;
- artifact hashes in report.json match disk;
- no third-party reference photos or nyash imports in our docs/tools;
- no binaries under tools/photoreal-anatomy except scripts/README;
- py_compile of all tools/photoreal-anatomy/*.py.
Exit code 0 if no hard errors (warnings allowed)."""
import json, os, sys, hashlib, py_compile, glob
ROOT='docs/photoreal-anatomy-2026-12-16'
TOOLS='tools/photoreal-anatomy'
errs=[]; warns=[]
def err(m): errs.append(m); print('ERROR:',m)
def warn(m): warns.append(m); print('WARN :',m)
r=json.load(open(os.path.join(ROOT,'report.json')))
rs=json.load(open(os.path.join(ROOT,'reference_stats.json')))
arts=r.get('artifacts',{})
disk=sorted(n for n in os.listdir(ROOT) if os.path.isfile(os.path.join(ROOT,n)) and n!='report.json')
missing=[n for n in arts if not os.path.exists(os.path.join(ROOT,n))]
if missing: err(f'artifacts listed in report but missing on disk: {missing[:5]}')
untracked=[n for n in disk if n not in arts]
if untracked: warn(f'files on disk not in report.artifacts: {untracked[:8]}')
badh=[]
for n in disk:
    if n in arts:
        h=hashlib.sha256(open(os.path.join(ROOT,n),'rb').read()).hexdigest()
        if h!=arts[n].get('sha256'): badh.append(n)
if badh: err(f'artifact sha256 mismatch: {badh[:8]}')
def find_stats(obj, out):
    if isinstance(obj,dict):
        if 'median_rgb_srgb' in obj: out.append(obj)
        for vv in obj.values(): find_stats(vv,out)
    elif isinstance(obj,list):
        for vv in obj: find_stats(vv,out)
s_rep=[]; s_ref=[]
find_stats(r,s_rep); find_stats(rs,s_ref)
def key_stats(lst):
    d={}
    for x in lst:
        for k,v in x.items():
            if isinstance(v,dict) and 'median_rgb_srgb' in v: d[k]=v
    return d
kr=key_stats(s_rep); kf=key_stats(s_ref); mism=[]
for k,v in kr.items():
    if k in kf and kf[k]!=v: mism.append(k)
if mism: warn(f'stats differ between report and reference_stats for: {mism[:5]}')
print(f'stats: report={len(kr)} reference_stats={len(kf)} common={len(set(kr)&set(kf))}')
# reference provenance path may be mentioned in docs; scripts must never read from it
for f in glob.glob(os.path.join(TOOLS,'*.py')):
    txt=open(f,encoding='utf-8',errors='ignore').read()
    if ('pCloud Drive/nyash' in txt or '/nyash/' in txt) and os.path.basename(f)!='verify.py':
        err(f'{f}: script references nyash path')
for d in (ROOT,TOOLS):
    for f in glob.glob(os.path.join(d,'*')):
        if os.path.isfile(f) and f.endswith(('.md','.json')):
            txt=open(f,encoding='utf-8',errors='ignore').read()
            if 'pCloud Drive/nyash' in txt: warns.append(f'{f}: mentions reference path (documentation only)')
for f in disk:
    if f.startswith(('V1','V2','V3','V4','B1','B2')) and f.lower().endswith(('.jpg','.jpeg','.png')):
        err(f'possible reference image in repo: {f}')
for f in glob.glob(os.path.join(TOOLS,'*')):
    if os.path.isfile(f) and os.path.splitext(f)[1] not in ('.py','.md','.json','.txt'):
        warn(f'non-script file in tools: {f}')
pyfiles=glob.glob(os.path.join(TOOLS,'*.py'))
for f in pyfiles:
    try: py_compile.compile(f,doraise=True)
    except Exception as e: err(f'py_compile {f}: {e}')
for n in ['BLOCKER.md','BEST-OF.md','README.md','report.json','reference_stats.json','VERIFY.md','current-best-set_pass69.png','best-of_pass70.png','body_context_pass67_crease.png','labia_photoreal_pass58_current_soft.png','labia_photoreal_pass59_side_current.png','breasts_photoreal_pass69_soft_current.png','breasts_photoreal_pass61_areola_texture.png']:
    if not os.path.exists(os.path.join(ROOT,n)): err(f'required file missing: {n}')
for n in r.get('current_best_set',[]):
    if not os.path.exists(os.path.join(ROOT,n)): err(f'best-set file missing: {n}')
print(f'--- summary: passes={len(r.get("passes",{}))} artifacts={len(disk)} tools_py={len(pyfiles)} errors={len(errs)} warnings={len(warns)}')
sys.exit(1 if errs else 0)
