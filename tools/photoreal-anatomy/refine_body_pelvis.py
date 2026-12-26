"""Locally refine the body base surface around the pelvis so vulva relief can be
transferred onto the actual body mesh (no separate patch overlay).

Uses Blender bmesh: subdivide all edges of faces in the target region (boundary-adjacent
faces become n-gons and are triangulated each round -> conforming mesh), 3 iterations."""
import bpy, bmesh, json, sys
from mathutils import Vector

SRC='/private/tmp/voxy-photoreal/mesh/female_body_skin.json'
OUT='/private/tmp/voxy-photoreal/mesh/female_body_refined.json'
d=json.load(open(SRC))
P=d['positions']; F=d['indices']
verts=[tuple(p) for p in P]; faces=[tuple(F[i:i+3]) for i in range(0,len(F),3)]
bm=bmesh.new()
bmverts=[bm.verts.new(v) for v in verts]
bm.verts.ensure_lookup_table()
for f in faces:
    try: bm.faces.new((bmverts[f[0]],bmverts[f[1]],bmverts[f[2]]))
    except ValueError: pass
bm.faces.ensure_lookup_table()
# target region: patch footprint (x +-0.0164, z -0.052..0.066) + 22 mm transition; y below pelvis
REGIONS=[(-0.080,0.080,-0.120,0.140),(-0.080,0.080,-0.120,0.140),(-0.040,0.040,-0.075,0.095),(-0.028,0.028,-0.062,0.080)]
def in_region(c,X0,X1,Z0,Z1): return X0<c.x<X1 and Z0<c.z<Z1 and c.y<0.01
for it,(X0,X1,Z0,Z1) in enumerate(REGIONS):
    sel=[f for f in bm.faces if in_region(f.calc_center_median(),X0,X1,Z0,Z1)]
    edges=set()
    for f in sel:
        for e in f.edges: edges.add(e)
    print(f'refine iter {it}: faces={len(sel)} edges={len(edges)} total_faces={len(bm.faces)}')
    bmesh.ops.subdivide_edges(bm, edges=list(edges), cuts=1, use_grid_fill=True, use_only_quads=False)
    bmesh.ops.triangulate(bm, faces=bm.faces[:])
    bm.faces.ensure_lookup_table(); bm.verts.ensure_lookup_table()
bm.verts.ensure_lookup_table(); bm.faces.ensure_lookup_table()
bm.verts.index_update(); bm.faces.index_update()
pos=[tuple(v.co) for v in bm.verts]
idx=[]
for f in bm.faces:
    idx += [v.index for v in f.verts]
print('refined mesh',len(pos),'verts',len(idx)//3,'tris')
# count region faces/edges near vulva
near=sum(1 for f in bm.faces if in_region(f.calc_center_median(),-0.028,0.028,-0.062,0.080))
print('region faces',near)
json.dump({'source':'locally refined female_body_skin for vulva relief transfer','units':'metres','positions':pos,'indices':idx}, open(OUT,'w'))
print('wrote',OUT)
