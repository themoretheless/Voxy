// A bookcase of panels: the shelves sit in grooves of the sides.

let width = size("width", 800, 300, 1200)
let height = size("height", 1200, 400, 2200)
let depth = size("depth", 300, 150, 500)
let board = size("board", 18, 12, 30)
let shelves = count("shelves", 4, 2, 10)

let groove = board / 3
let step = (height - 60) / shelves
let inner = width - board * 2

fn level(i) { return 60 + step * i }

let shelf = block(inner + groove * 2, depth - 10, board)
let grooves = range(0, shelves) | map(i => shelf | move(0, 0, level(i))) | collect(20)

let side = block(board, depth, height) | move(width / 2 - board / 2, 0, 0)

part("left side", "#b98a5a", side | mirror("x") | cut(grooves))
part("right side", "#b98a5a", side | cut(grooves))
for i in range(0, shelves) {
    part("shelf " + ["1", "2", "3", "4", "5", "6", "7", "8", "9", "10"][i], "#e2c08d", shelf | move(0, 0, level(i)))
}
part("top", "#8a5a34", rounded(width + 40, depth + 20, board, 12) | move(0, 0, height))
