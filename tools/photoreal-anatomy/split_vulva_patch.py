"""Split the FemaleDemo pelvic manifold patch (24,897 vertices) out of the
prepared pelvis mesh so it can be re-sculpted and rendered on its own."""
import json
import numpy as np

SRC = '/private/tmp/voxy-photoreal/mesh/female_pelvis.json'
OUT = '/private/tmp/voxy-photoreal/mesh/female_vulva_patch.json'
d = json.load(open(SRC))
p = np.array(d['positions'])
idx = np.array(d['indices']).reshape(-1, 3)
patch = np.array(d['patch']) > 0.5
faces = idx[patch[idx].all(1)]
used = np.unique(faces)
remap = -np.ones(len(p), dtype=np.int64)
remap[used] = np.arange(len(used))
doc = {k: np.array(v)[used].tolist() for k, v in d.items() if k in ('positions', 'normals', 'tones', 'wet', 'rough', 'patch')}
doc['indices'] = remap[faces].astype(np.uint32).reshape(-1).tolist()
json.dump(doc, open(OUT, 'w'))
print('vulva patch split:', len(used), 'vertices,', len(faces), 'triangles ->', OUT)
