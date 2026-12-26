import json, numpy as np, sys, math

def grid_normals(g):
    # g: (NR, NS, 3), periodic around s; row r from canal center to outside
    du=np.zeros_like(g); dv=np.zeros_like(g)
    dv[1:-1,:,:]=g[2:,:,:]-g[:-2,:,:]
    dv[0,:,:]=g[1,:,:]-g[0,:,:]; dv[-1,:,:]=g[-1,:,:]-g[-2,:,:]
    du[:,:,:]=np.roll(g,-1,axis=1)-np.roll(g,1,axis=1)
    n=np.cross(dv,du)
    n/=np.maximum(np.linalg.norm(n,axis=2,keepdims=True),1e-12)
    return n

def process(src, out, tube_start=None, with_tube=False):
    d=json.load(open(src))
    p=np.array(d['positions'],dtype=np.float64); n0=np.array(d['normals'],dtype=np.float64)
    skin_n=36000
    g=p[:skin_n].reshape(180,200,3)
    ng=n0[:skin_n].reshape(180,200,3)
    X=g[:,:,0]; Y=g[:,:,1]; Z=g[:,:,2]
    # normal-ish from original grid
    n=grid_normals(g)
    if np.mean(np.sum(n*ng,axis=2))<0: n=-n

    # deterministic organic low-frequency displacement (mm)
    # amplitudes: stronger on outer labia majora, gentler on mucosa
    rad=np.sqrt((X/9.0)**2+((Y+1.0)/12.0)**2)
    outer=1.0/(1.0+np.exp(-(rad-0.85)*6.0))  # 0 inside -> 1 outside
    rng=np.random.default_rng(20261216)
    disp=np.zeros((180,200))
    for freq, amp in [(18.0, 0.22), (37.0, 0.11), (71.0, 0.055), (120.0, 0.025)]:
        ph=rng.uniform(0,2*math.pi,4)
        f=(0.65+0.35*outer)
        disp += amp * (np.sin(X*freq*0.55+ph[0])*np.cos(Y*freq*0.42+ph[1]) + 0.6*np.sin(Y*freq*0.7+ph[2])*np.cos(X*freq*0.31+ph[3]))
    disp *= (0.55 + 0.65*outer)
    # tiny Fordyce-like papules on inner labia minora / vestibule: sparse low bumps
    for cx,cy,amp,r in [(-2.2,3.5,0.10,0.55),(2.35,4.8,0.08,0.5),(-1.9,-1.8,0.07,0.45),(2.1,-2.7,0.08,0.5),(0.7,5.4,0.07,0.4)]:
        disp += amp*np.exp(-(((X-cx)/r)**2+((Y-cy)/r)**2))

    # asymmetry: slightly fuller right labium majora and shifted clitoral hood
    asym = 0.35*np.exp(-(((X-7.2)/3.0)**2+((Y-1.5)/6.0)**2)) * np.clip(X/7.2,0,1)
    asym += 0.28*np.exp(-(((X+0.6)/1.6)**2+((Y-8.0)/1.6)**2))
    asym -= 0.22*np.exp(-(((X+7.4)/3.0)**2+((Y+0.5)/5.5)**2)) * np.clip(-X/7.4,0,1)
    # subtle organic shear along Y
    shear = 0.20*np.sin(Y*0.33+0.7) + 0.10*np.sin(Y*0.9+2.1)

    G2=g.copy()
    G2[:,:,0] += n[:,:,0]*disp + asym + shear*0.25
    G2[:,:,1] += n[:,:,1]*disp
    G2[:,:,2] += n[:,:,2]*disp

    # recompute normals
    n2=grid_normals(G2)
    if np.mean(np.sum(n2*ng,axis=2))<0: n2=-n2
    # mild normal smoothing
    for _ in range(2):
        pad=np.pad(n2,((1,1),(0,0),(0,0)),mode='edge')
        # periodic x
        nb=(np.roll(n2,-1,axis=1)+np.roll(n2,1,axis=1)+pad[:-2]+pad[2:]+4*n2)/8.0
        n2=nb/np.maximum(np.linalg.norm(nb,axis=2,keepdims=True),1e-12)

    P2=p.copy(); N2=n0.copy()
    P2[:skin_n]=G2.reshape(-1,3); N2[:skin_n]=n2.reshape(-1,3)
    doc=dict(d); doc['positions']=P2.tolist(); doc['normals']=N2.tolist()
    doc['source']='labia_tube_insertion simulation surface + deterministic organic relief/asymmetry look-dev'
    json.dump(doc,open(out,'w'))
    print('wrote',out,len(P2))

if __name__=='__main__':
    for name in ['labia_rest','labia_inserted','labia_prolapse']:
        process(f'/private/tmp/voxy-photoreal/mesh/{name}.json', f'/private/tmp/voxy-photoreal/mesh/{name}_sculpt.json')
