// A corner bracket for a shelf, with countersunk screw holes and a brace.

let width = size("width", 40, 20, 120)
let depth = size("depth", 80, 40, 300)
let height = size("height", 60, 40, 300)
let wall = size("wall", 5, 3, 12)
let screw = size("screw", 4, 2, 8)

// A screw hole that opens upwards, with its top at the ground.
let hole = join([
    cylinder(screw / 2 + 0.2, wall * 4) | move(0, 0, 0 - wall * 2),
    cone(screw / 2 + 0.2, screw, screw / 2 - 0.2) | move(0, 0, 0.2 - screw / 2),
    cylinder(screw, wall * 2)
])

let base = rounded(depth, width, wall, 4) | move(depth / 2, 0, 0)
let back = rounded(height, width, wall, 4)
    | move(0 - height / 2, 0, 0)
    | turn("y", 90)

// The plates are rounded all around, so the bend gets its corners back.
let bend = join([
    block(wall + 4, width, wall) | move((wall + 4) / 2, 0, 0),
    block(wall, width, wall + 4) | move(wall / 2, 0, 0)
])

let brace = outline([vec2(0, 0), vec2(depth * 0.75, 0), vec2(0, height * 0.75)])
    | extrude(wall)
    | turn("x", 90)
    | move(0, wall / 2, 0)

let side = width / 2 - screw * 1.6
let far = depth - screw * 2.5
let top = height - screw * 2.5
let holes = [
    hole | move(far, side, wall),
    hole | move(far, 0 - side, wall),
    hole | turn("y", 90) | move(wall, side, top),
    hole | turn("y", 90) | move(wall, 0 - side, top)
]

part("bracket", "#4a90d9", join([base, back, bend, brace]) | cut(holes))
