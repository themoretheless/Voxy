"""Generate the three CC0 example sets with Python 3, without external assets.

Run from this checkout with python3 tools/reference_games/models.py. Each mesh
is a normal GLB file importable through Voxy's public project asset pipeline.
"""
from math import cos, pi, sin, tau
from random import Random
from pathlib import Path

from geometry import Mesh, add, scale

RACE = "3d-action"
GROVE = "voxel-destruction"
SHOWROOM = "interactive-scene"


def courier(project, name, shell, accent, trim):
    m = Mesh()
    # Boots, segmented knees and torso. The origin is the collider center.
    for s in (-1, 1):
        x = 0.153 * s
        m.box((x, -.42, -.012), (.226, .15, .37), "16223A", .04)
        m.box((x, -.399, .026), (.241, .10, .31), shell, .033)
        m.box((x, -.288, 0), (.153, .17, .18), "34415C", .03)
        m.box((.326*s, -.059, .006), (.148, .23, .22), shell, .055)
        m.box((.329*s, -.181, 0), (.14, .118, .17), "263147", .043)
    m.box((0, -.102, 0), (.49, .32, .34), trim, .057)
    m.box((0, -.113, .17), (.33, .17, .105), "19233D", .034)
    m.box((0, -.111, .226), (.203, .046, .02), accent, .008, False)
    m.box((0, .038, 0), (.28, .12, .24), "252C45", .03)
    m.box((0, .247, .01), (.625, .384, .5), shell, .104)
    for s in (-1, 1):
        m.box((0, .227, .237*s), (.546, .249, .095), "102034", .04)
        for x in (-.122, .122):
            m.box((x, .234, .288*s), (.047, .104, .024), accent, .011, False)
        m.box((.316*s, .226, 0), (.07, .16, .156), trim, .028)
        m.box((.355*s, .226, 0), (.018, .079, .083), accent, .007, False)
    m.box((-.166, .479, -.02), (.027, .165, .027), "233153")
    m.box((-.166, .575, -.02), (.092, .092, .092), accent, .032, False)
    m.save(project, name)


def backdrop(m, colors, depth=52):
    levels = [-14, 1, 5, 11, 35]
    for i in range(4):
        a, b = levels[i:i+2]
        palette = [colors[i]]*2 + [colors[i+1]]*2
        for d in (-depth, depth):
            m.face([(-depth, a, d), (depth, a, d), (depth, b, d), (-depth, b, d)], palette)
            m.face([(d, a, depth), (d, a, -depth), (d, b, -depth), (d, b, depth)], palette)


def race():
    courier(RACE, "runner", "4DFAED", "E3FFFF", "0CC1C5")
    courier(RACE, "scout", "FF9C45", "FFE18B", "E3523C")
    m = Mesh()
    rng = Random(419)
    backdrop(m, ["151429", "905784", "935F93", "564582", "131434"])
    m.box((0,-9.9,0),(104,.2,104),"17182F",lit=False)
    for x in range(-6, 7):
        for z in range(-6, 7):
            if abs(x) < 4 and abs(z) < 4:
                continue
            m.box((x*3,-8.75,z*3),(2.85,.45+(x*x+z*z)%4,2.86),"252544",.042)
    # A sunset skyline with stepped roofs, lit floors and rooftop antennae.
    for x in range(-22, 23):
        h = rng.uniform(.7, 9) + (x % 6 == 0) * 4
        m.box((x*1.9, h/2-1.75, -32), (1.87, h+4, 2), "644678", lit=False)
    for i in range(64):
        x, y = rng.uniform(-33, 33), rng.uniform(8, 24)
        m.face([(x-.04,y,-29), (x,y-.06,-29), (x+.04,y,-29), (x,y+.06,-29)], "FBE4DA")
    for i in range(17):
        t0, t1 = i/17, (i+1)/17
        a, b = 3 + 7*t0, 3 + 7*t1 - .03 - (1-t0)**3 * .21
        r, s = (max(0, 12.25-(y-6.5)**2)**.5 for y in (a, b))
        corners = [(10-r,a,-28), (10+r,a,-28), (10+s,b,-28), (10-s,b,-28)]
        if not r:
            corners.pop(0)
        m.face(corners, ["FE927B", "FFB480", "FFD28A", "FFE5A4"][min(3, i//5)])
    for i in range(37):
        if i < 17:
            x, z = (i-8)*2.25, rng.uniform(-22, -12)
        else:
            x, z = (-1 if i < 27 else 1)*rng.uniform(10, 15), (i % 10-5)*2.45
        h = rng.uniform(.2, 6.6) + (i % 7 == 0)*2.4
        w = rng.uniform(1.05, 2.25)
        tint = rng.choice(["342C59", "2E2A56", "27254B", "43325F", "263152"])
        m.box((x, h/2-4, z), (w, h+8, w), tint)
        m.box((x, h+.23, z), (.68*w, .46, .65*w), tint)
        glow = rng.choice(["E97D87", "8261BA", "7FD8F4", "E994B2"])
        for j in range(9):
            if rng.random() < .28:
                continue
            a = x - w*.39 + rng.randrange(3)*w*.21
            b = min(x + w*.39, a + w*rng.uniform(.2,.65))
            y = h-.37-j*.48
            v = z+w/2+.004
            m.face([(a,y,v),(b,y,v),(b,y+.065,v),(a,y+.065,v)], glow)
        if i % 4 == 0:
            m.box((x, h+1, z), (.053, 1.5, .053), "353057")
            m.box((x, h+1.8, z), (.1,.1,.1), "FF907F", lit=False)
    m.save(RACE, "skyport")
    m = Mesh()
    m.box((0,-.25,0), (16,.475,16), "182742", .17)
    for x in range(-4,4):
        for z in range(-4,4):
            m.box((2*x+1,-.055,2*z+1), (1.974,.11,1.974),
                  "303D5A" if (x+z) % 2 else "334260", .017, False)
    for s in (-1,1):
        for i in range(-3,4):
            m.box((s*7.73,.1,2*i),(.32,.20,1.91),"364B75",.045)
            m.box((s*7.73,.209,2*i),(.09,.02,1.61),"6CD7F5",lit=False)
            m.box((2*i,.10,s*7.73),(1.91,.20,.32),"364B75",.045)
            m.box((2*i,.209,s*7.73),(1.61,.02,.09),"6CD7F5",lit=False)
        for z in range(-6,7,3):
            m.box((s*6.8, .6, z), (.28,1.2,.28), "202944", .04)
            m.box((s*6.8, 1.22, z), (.23,.125,.23), "E387AB", .02, False)
            m.box((s*6.8, .7, z), (.10,.71,.30), "84CBF3", lit=False)
        m.box((s*6.8, .77, 0), (.085,.06,12), "977CD3", lit=False)
        m.box((s*6.8, .49, 0), (.085,.03,12), "776FB3", lit=False)
    # Follow the broken circuit from the start pad to the three relay stations.
    for x,z in [(0,4), (0,0), (3,-3), (-2.75,-3)]:
        m.disc((x,.006,z),.92,"1C2949")
        m.ring((x,.011,z),.92,.055,"5D7495")
        for i in range(4):
            m.ring((x,.013,z),1.04,.05,"ABC2DF",sides=6,start=.25*i,end=.25*i+.07)
    for z in (1.3,1.68,2.52,2.9):
        for s in (-1,1):
            m.box((.172*s,.009,z),(.4,.015,.071),"55D3DD",lit=False,yaw=.48*s)
    for i in range(6):
        v = .82+i*.266
        m.box((v,.007,-v),(.143,.012,.084),"8FA5DB",lit=False,yaw=-pi/4)
    for i in range(11):
        m.box((1.78-i*.33,.007,-3),(.15,.012,.074),"8FA5DB",lit=False)
    for x in (-5.2, 5.2):
        for z in (-5.6, 4.8):
            m.box((x,.39,z), (1.14,.78,1.14), "253452",.12)
            m.box((x,.43,z), (1.18,.11,1.18), "9161CB",.05,False)
            m.box((x,.82,z), (.78,.09,.78), "435A82",.04)
    m.save(RACE, "circuit")
    m = Mesh()
    m.box((0,0,0), (.755,1.97,.755), "33264E", .073)
    for s in (-1,1):
        m.box((0,.85*s,0),(.79,.115,.79),"F6786D",.04,False)
        m.box((0,.65*s,0),(.783,.19,.783),"564175",.04)
        m.box((.23*s,0,.379),(.074,.93,.018),"FFBF9F",lit=False)
    m.box((0,.972,0),(.61,.052,.61),"9976AD",.02)
    m.save(RACE, "relay-post")
    m = Mesh()
    m.box((0,0,0), (2.5,.46,.31), "243056", .06)
    m.box((0,.19,0), (2.56,.074,.34), "FEB175", .029,False)
    for i in range(8):
        x = -.99 + .29*i
        m.face([(x-.1,-.113,.157), (x+.04,-.113,.157), (x+.16,.108,.157), (x+.02,.108,.157)],"F79169")
    m.save(RACE,"hurdle")
    m = Mesh()
    m.box((0,0,0), (2.4,.3,2.4), "43F5D5", .105)
    m.box((0,.14,0), (2.19,.074,2.19), "1F3F5B",.026)
    m.ring((0,.181,0),.67,.06,"8CF8ED")
    m.save(RACE,"shuttle")
    m = Mesh()
    for s in (-1,1):
        m.box((s*.78,0,0),(.16,1.82,.21),"252346",.044)
        m.box((s*.78,.19,.108),(.062,1.03,.024),"59F3E5",.009,False)
        m.box((s*.78,.922,0),(.16,.103,.2),"FBDE76",.025,False)
    m.ring((0,.03,0),.657,.071,"FDCA50",vertical=True)
    m.ring((0,.03,0),.706,.014,"FFF0BC",vertical=True)
    m.ring((0,-.892,0),.85,.08,"FDCA50")
    m.save(RACE, "relay")
    m = Mesh()
    for s in (-1,1):
        for i in range(4):
            x,z = cos(i*pi/2)*.286,sin(i*pi/2)*.286
            m.face([(0,s*.45,0),(x,0,z),(-z,0,x)],["FFB244","FFDD5C","FFF598","FF8D39"][i if s==1 else (i+2)%4])
    m.save(RACE,"prism")
    m = Mesh()
    m.disc((0,0,0), .43, "192944", ratio=.68)
    m.ring((0,.002,0), .443,.019,"55FBED")
    m.save(RACE,"runner-pad")


def pine(m, x, y, z, h, tint):
    m.box((x,y+.24*h,z),(.104*h,.48*h,.104*h),"995435",.028)
    for i, shade in enumerate(tint):
        m.lathe((x,y,z),[(h*(.21+.193*i),h*(.27-.044*i)), (h*(.67+.18*i),.018*h)],
                shade, sides=7)


def grove():
    courier(GROVE, "keeper", "FFD369", "EEFFF9", "FA7639")
    m = Mesh()
    rng = Random(33)
    backdrop(m, ["9EBFA5", "FFE0AD", "FFEEBD", "8BD8EF", "588ACC"])
    m.box((0,-1.72,0),(92,.16,92),"669487",lit=False)
    for i in range(20):
        x = i * 4 - 38
        h = rng.uniform(3,13)
        m.lathe((x,0,-28),[(-3,9),(h*.96,.5),(h,.22)],"8AB4AA",6,False)
        m.lathe((x-1,0,-20),[(-3,6),(h*.53,.22)],"679FA1",6,False)
    # Split banks and river bed. Gap is filled by the player's voxel bridge.
    for z, depth in [(3.5,9),(-6,6)]:
        m.box((0,-.78,z),(23.9,1.46,depth-.02),"A65B36",.11)
        m.box((0,-.18,z),(24,.35,depth),"9AC353",.11)
        for x in (-8.3,8.3):
            m.box((x,.19,z),(7.8,.51,depth-.02),"84AF48",.11)
            m.box((x,.49,z-1),(6.1,.49,depth-.6),"67A154",.11)
    m.box((0,-.68,-2),(37,.63,2.07),"38AFC2",.07,False)
    for i in range(82):
        x, z = rng.uniform(-9.6,9.6),rng.uniform(-2.89,-1.11)
        m.box((x,-.357,z),(rng.uniform(.12,.86),.012,.058),
              rng.choice(["79DADE","60CBD4","298FAA","B4E9D5"]),lit=False)
    for x in range(-10,11):
        for z in (-2.9,-1.1):
            m.box((x,-.323,z),(.78,.048,.06),"CDF6D2",lit=False)
    for z, count in [(1.27,9),(-3.21,5)]:
        for k in range(count):
            a = (z+k*.54) if z > 0 else (z-k*.54)
            m.box((rng.uniform(-.12,.12),-.016,a),(rng.uniform(1.22,1.64),.04,.49),
                  rng.choice(["E4BD73","F7D794","F0CE81"]),.019,False)
    forest = [
        ["15594E","20745B","359361"], ["186761","288572","67A65F"],
        ["2F7D55","66A450","B6C548"], ["BF581F","ED7936","FFAE48"]]
    for s in (-1,1):
        for j in range(8):
            z = -9+j*1.9 + rng.uniform(-.23,.23)
            if -3 < z < -1:
                continue
            pine(m,s*rng.uniform(5.4,7.4),.62,z,rng.uniform(2.7,5.6),rng.choice(forest))
        for j in range(8):
            pine(m,s*(.52+j*1.45),-.1,-8.1+rng.uniform(-.6,.6),rng.uniform(2.8,6.4),rng.choice(forest))
        for z in [-5.4,-3.95,.3,2,4,5.8]:
            x = s*(rng.uniform(3.7,4.2) + (1.35 if z < -3 else 0))
            pine(m,x,0,z,rng.uniform(2.,3.38),rng.choice(forest))
            m.disc((x,.008,z),.81,"79A535",sides=9,ratio=.62)
        for z in [-6.4,-4,.5,2.8,4.6,6.4]:
            x = s*2.94
            m.box((x,.335,z),(.15,.67,.15),"8D4D30",.026)
            m.box((x,.658,z),(.17,.138,.17),"F7C966",.03)
        for z, length in [(-5.2,2.4),(3.45,5.9)]:
            m.box((s*2.94,.45,z),(.09,.096,length),"B27542",.021)
    for _ in range(77):
        z = rng.uniform(-7,6.6)
        if -3.1 < z < 1.25:
            continue
        x = rng.choice([-1,1])*rng.uniform(1.04,3.6)
        w = rng.uniform(.08,.26)
        m.box((x,w*.31,z),(w,w*.71,w),"87AC42" if w<.2 else "629349",.022)
        if rng.random() < .35:
            m.box((x,w*.76,z),(.087,.09,.087),rng.choice(["F95F4C","FFF4B4","FFFAD6"]),lit=False)
    m.save(GROVE,"valley")
    m = Mesh()
    m.box((0,0,0),(.996,.996,.996),"E69754",.036)
    m.box((0,.388,0),(.999,.139,.998),"FDB55D",.025)
    for x,y,w,h in [(-.24,.18,.35,.17), (.34,-.1,.17,.18), (-.07,-.32,.19,.14),(.14,.12,.14,.09)]:
        m.box((x,y,.498),(w,h,.004),"BB7042",lit=False)
    m.save(GROVE,"sandstone")
    m = Mesh()
    m.box((0,-.04,0),(.999,.91,.999),"824124",.03)
    for z in (-.32,0,.32):
        m.box((0,.436,z),(.994,.123,.303),"DCA261",.021)
        for x in (-.363,.363):
            m.box((x,.497,z),(.056,.01,.057),"734337",lit=False)
    m.save(GROVE,"planks")
    m = Mesh()
    for x in (-1,1):
        m.box((x,1.1,0),(.185,2.2,.185),"A06B3D",.04)
        m.box((x,1.85,0),(.25,.28,.25),"F4BE5E",.04)
        m.box((x,1.17,0),(.26,.54,.26),"FFDEA2",.06,False)
        m.box((x,1.52,0),(.40,.15,.4),"3C5850",.051)
        m.box((x,.45,0),(.32,.9,.32),"775642",.045)
    m.box((0,2.22,0),(2.9,.24,.43),"784738",.047)
    m.box((0,2.4,0),(3.05,.17,.57),"258885",.06)
    for k in range(7):
        x = (k-3)*.266
        m.face([(x-.11,2.1,.15),(x,1.79,.15),(x+.11,2.1,.15)],["FFD36B","FF7441","FAF2AB"][k%3])
    m.ring((0,.024,0),.75,.073,"FFF2A0")
    m.save(GROVE,"finish")
    m=Mesh()
    m.box((0,0,0),(.435,.435,.435),"BB5925",.048)
    m.box((0,0,0),(.453,.119,.457),"FFD086",.03)
    m.box((0,0,0),(.103,.456,.463),"FFC477",.031)
    m.save(GROVE,"parcel")
    m=Mesh()
    m.disc((0,0,0),.455,"897C45",ratio=.65)
    m.save(GROVE,"keeper-pad")


def studio():
    # Brass, plaster and dark-stained timber, with a curved gallery wall.
    m = Mesh()
    backdrop(m, ["B67452", "EDA070", "F2B377", "C7896A", "7F5144"])
    m.box((0,-.13,0),(22,.23,20),"72605A",lit=False)
    for x in range(-6,6):
        for z in range(-4,4):
            m.box((x*1.35+.675,-.038,z*1.5+.75), (1.345,.076,1.495),
                  "B5A08B" if (x+z)%2 else "BBA58E",lit=False)
    m.disc((0,.005,0),2.26,"927965",sides=64)
    m.ring((0,.008,0),2.22,.046,"EABB79",sides=80)
    m.ring((0,.009,0),2.09,.012,"EABB79",sides=80)
    m.disc((.21,.013,-.13),1.39,"765D51",ratio=.9)
    m.disc((.12,.015,-.086),1.11,"533F39")
    for s in (-1,1):
        m.box((s*5.91,3,-2.8),(7.07,6.1,.38),"47444A",lit=False)
        m.box((s*4.84,3,1),(.19,7.,8.4),"39333A",lit=False)
        for i in range(28):
            x = s*(2.425+i*.113)
            m.box((x,3,-2.56),(.074,6,.14),"A06540",.014)
        for i in range(8):
            x = s*4.7
            m.box((x,2.7,-2.03+i*.74),(.16,5.4,.1),"64524C")
        m.box((s*2.345,3,-2.59),(.048,6,.21),"FFD78B",lit=False)
        m.box((s*3.6,.12,-2.44),(2.46,.24,.27),"493832")
        m.box((s*3.6,.25,-2.44),(2.46,.027,.25),"FFC77A",lit=False)
    # A backlit arch with a recessed inset and separate warm reveal.
    m.box((0,3,-3.12),(4.83,6.7,.15),"E9CCAD",lit=False)
    m.box((0,1.15,-3.),(2.99,2.31,.15),"C8815E",lit=False)
    m.box((0,1.15,-2.87),(2.77,2.31,.12),"33393C",lit=False)
    for r,z,color in [(1.496,-2.92,"C8815E"), (1.42,-2.88,"FFDD98"), (1.385,-2.79,"33393C")]:
        m.face([(r*cos(pi*i/43.),2.3+r*sin(pi*i/43.),z) for i in range(44)],color)
    for s in (-1,1):
        m.box((s*1.404,1.15,-2.87),(.034,2.3,.04),"FFDC98",lit=False)
    for x in (-2.95,3.12):
        m.lathe((x,0,-1.6),[(0,.23),(.12,.28),(.48,.33),(.72,.205),(.8,.19)],"BF8665",18)
        m.lathe((x,0,-1.6),[(.61,.26),(.64,.243)],"FFBA67",18,False)
        for j in range(16):
            a = j*2.399
            w, h = .38+.16*cos(j*7.3), .64+.28*sin(j*3.69)
            start = (x,.74,-1.6)
            end = add(start,(w*cos(a),h,w*sin(a)))
            mid = add(start,(w*.48*cos(a),h*.66,w*.48*sin(a)))
            side = (.131*sin(a),.02,-.131*cos(a))
            m.face([start,add(mid,side),end],["22403B","275247","406252"][j%3])
            m.face([start,sub_point(mid,side),end],["3B5B46","42715A","718353"][j%3])
    m.save(SHOWROOM,"gallery")
    m=Mesh()
    for color,profile in [
        ("342C2B",[(-.32,1.08),(-.252,1.13),(-.161,1.13),(-.14,1.07)]),
        ("E3AB56",[(-.14,1.07),(-.118,1.07)]),
        ("353E42",[(-.118,.899),(.122,.899),(.18,.942)]),
        ("DBAB62",[(.18,.959),(.212,1.036)]),
        ("F5D5AE",[(.212,1.045),(.286,1.045),(.32,1.016)]),
    ]:
        m.lathe((0,0,0),profile,color,64,lit=color not in ("E3AB56","DBAB62"))
    for j in range(36):
        a=tau*j/36
        m.box((.902*cos(a),.02,.902*sin(a)),(.017,.19,.022),"98704D",yaw=a)
    m.ring((0,.321,0),.91,.014,"B58B55",sides=64)
    m.ring((0,.322,0),.846,.006,"B58B55",sides=64)
    m.lathe((0,0,0),[(.32,.33),(.375,.35),(.42,.28)],"45494C",36)
    m.save(SHOWROOM,"plinth")
    m = Mesh()
    m.tube([(.31*(sin(t)+2*sin(2*t)), .31*(cos(t)-2*cos(2*t)), -.315*sin(3*t))
            for t in [tau*i/192 for i in range(192)]], .146, "FFFFFF", 14, (0,0,1))
    m.save(SHOWROOM,"trefoil")
    m = Mesh()
    m.lathe((0,0,0),[(-.09,.54),(-.055,.59),(.05,.59),(.079,.51)],"A87948",48)
    m.lathe((0,0,0),[(-.112,.52),(-.09,.54)],"FFF2BE",48,False)
    m.lathe((0,0,0),[(.047,.069),(3,.014)],"573A2E",12)
    m.save(SHOWROOM,"pendant")


def sub_point(a,b):
    return add(a,scale(b,-1))


def editor_cube():
    """A CC0 unit cube for a blank scene. Bevels make edges visible without textures."""
    cube = Mesh()
    cube.box((0, 0, 0), (1, 1, 1), "69E6C4", bevel=.045)
    output = Path(__file__).resolve().parents[2] / "crates/voxy_editor/src/app/cube.glb"
    cube.save_glb(output, "Cube")


if __name__ == "__main__":
    editor_cube()
    race()
    grove()
    studio()
