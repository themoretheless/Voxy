// Run once per phase with an open project. The second run may be in a new process.
// All coordinates are in voxels except world_travel, which takes chunk X and Z.
const file = String(input.file ?? "terrain.vxt");
const phase = String(input.phase ?? "save");
const radius = Number(input.radius ?? 8);
const inspect = () => tools.world_inspect({
    cells: [[-1, 5, -1], [0, 5, 0], [-1, 6, -1]], columns: [[-1, -1]], verify: true,
});
if (phase === "restore") {
    const loaded = await tools.world_open({file});
    const far = await tools.world_inspect({verify: true});
    const near = await tools.world_travel({expected_revision: loaded.revision, center: [-1, 0]});
    const origin = await tools.world_travel({expected_revision: near.revision, center: [0, 0]});
    const restored = await inspect();
    return {loaded, far, near, origin, restored};
}
if (phase !== "save" || !Number.isInteger(radius) || radius < 1 || radius > 8) {
    throw new Error("Expected phase save or restore and integer radius 1..8");
}
const start = await tools.world_create({seed: 19, radius});
const before = await inspect();
const digs = [];
for (let i = 0; i < 2; ++i) {
    const view = await tools.world_inspect({columns: [[-1, -1]]});
    const surface = view.columns[0];
    if (!surface.sameBlock) throw new Error("Picking and collision disagree");
    const y = surface.ray[1];
    digs.push(await tools.world_edit({
        expected_revision: view.revision, min: [-3, y - 2, -3], max: [2, y, 2], block: "voxy:air",
    }));
}
const pit = await inspect();
const block = await tools.world_edit({
    expected_revision: pit.revision, min: [-1, 5, -1], max: [-1, 5, -1], block: "voxy:stone",
});
const placed = await inspect();
const left = await tools.world_travel({expected_revision: block.revision, center: [-1, 0]});
const away = await tools.world_travel({expected_revision: left.revision, center: [-radius - 3, 0]});
const far = await tools.world_inspect({verify: true});
const saved = await tools.world_save({expected_revision: away.revision, file});
return {start, before, digs, pit, block, placed, left, away, far, saved};
