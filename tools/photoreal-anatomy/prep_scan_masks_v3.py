#!/usr/bin/env python3
"""Pass 101: curvature-aware scan masks for the CC0 We Are Beautiful vulva probe.

On top of pass 100 (smoothed wet prior + base/mucosa tones) this adds a mesh
curvature term: concavities (negative Laplacian·normal) get more wet/pink and a
crease darkening; convex ridges stay lighter.  Also used with f/14 to keep the
scan's real microrelief sharp in the close probe.
Input:  /private/tmp/voxy-photoreal/mesh/scan_vulva_probe_from_script.json
Output: /private/tmp/voxy-photoreal/mesh/scan_vulva_pass101_curv.json
"""
import json
import numpy as np

IN='/private/tmp/voxy-photoreal/mesh/scan_vulva_probe_from_script.json'
OUT='/private/tmp/voxy-photoreal/mesh/scan_vulva_pass101_curv.json'
d=json.load(open(IN)); P=np.array(d['positions']); F=np.array(d['indices']).reshape(-1,3); N=np.array(d['normals']); n=len(P)
S=np.zeros((n,3)); C=np.zeros(n); Elen=np.zeros(n)
for a,b in ((0,1),(1,2),(2,0)):
    np.add.at(S,F[:,a],P[F[:,b]]); np.add.at(C,F[:,a],1); np.add.at(Elen,F[:,a],np.linalg.norm(P[F[:,b]]-P[F[:,a]],axis=1))
curv=np.sum((P-S/np.maximum(C,1)[:,None])*N,axis=1)/np.maximum(Elen/np.maximum(C,1),1e-6)  # + convex
for _ in range(3):
    s=np.zeros(n); c=np.zeros(n)
    for a,b in ((0,1),(1,2),(2,0)):
        np.add.at(s,F[:,a],curv[F[:,b]]); np.add.at(c,F[:,a],1)
    curv=0.5*curv+0.5*s/np.maximum(c,1)
W=np.array(d['wet'],dtype=np.float64)
for _ in range(25):
    s=np.zeros(n); c=np.zeros(n)
    for a,b in ((0,1),(1,2),(2,0)):
        np.add.at(s,F[:,a],W[F[:,b]]); np.add.at(c,F[:,a],1)
    W=0.5*W+0.5*s/np.maximum(c,1)
W=np.clip(W*1.8,0,0.75)
cc=np.clip((-curv-0.15)/0.9,0,1)             # concavity mask
wet=np.clip(W+0.45*cc,0,1.0)
base=np.array([0.67,0.44,0.35]); muc=np.array([0.60,0.27,0.21])
k=np.clip(wet*0.75,0,1)
tone=(base[None,:]*(1-k[:,None])+muc[None,:]*k[:,None])*(1.0-0.22*cc)[:,None]
d['wet']=wet.tolist(); d['tones']=np.clip(tone,0,1).tolist(); d['rough']=np.clip(0.46-0.10*wet-0.05*cc,0.22,0.6).tolist(); d['patch']=[0.0]*n
json.dump(d,open(OUT,'w')); print('wrote',OUT)
