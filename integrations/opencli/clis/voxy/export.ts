import { defineOpenCliAdapter, runVoxyJson } from "./_adapter.ts";

export default defineOpenCliAdapter({
  site: "voxy",
  name: "export",
  description: "Export a .voxypkg game package or render an offscreen Metal viewport .png",
  browser: false,
  args: [
    { name: "project", positional: true, required: true, help: "Project folder or project.voxy" },
    { name: "output", short: "o", required: true, help: "Output file (.voxypkg or .png)" },
    { name: "scene", required: false, help: "Optional project-relative scene path for .png render" },
    { name: "width", type: "int", default: 800, help: "PNG width (64..2048)" },
    { name: "height", type: "int", default: 600, help: "PNG height (64..2048)" },
  ],
  func: async ({ args }) => {
    const cliArgs = [
      "export",
      String(args.project),
      "-o",
      String(args.output),
      "--width",
      String(args.width ?? 800),
      "--height",
      String(args.height ?? 600),
    ];
    if (args.scene) cliArgs.push("--scene", String(args.scene));
    return runVoxyJson(cliArgs, 120_000);
  },
});
