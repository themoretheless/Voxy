import { defineOpenCliAdapter, runVoxyJson } from "./_adapter.ts";

export default defineOpenCliAdapter({
  site: "voxy",
  name: "check",
  description: "Validate a Voxy project, .scene.json, .voxypkg, 3D model (.gltf/.glb/.obj), or .r Rush script",
  browser: false,
  args: [
    { name: "target", positional: true, required: true, help: "Path to check" },
  ],
  func: async ({ args }) => runVoxyJson(["check", String(args.target)]),
});
