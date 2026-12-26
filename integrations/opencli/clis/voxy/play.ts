import { defineOpenCliAdapter, runVoxyJson } from "./_adapter.ts";

export default defineOpenCliAdapter({
  site: "voxy",
  name: "play",
  description: "Step deterministic HeadlessGame Play simulation ticks and inspect world snapshot",
  browser: false,
  args: [
    { name: "project", positional: true, required: true, help: "Project folder, project.voxy, or .voxypkg" },
    { name: "ticks", type: "int", default: 60, help: "Fixed 60 Hz ticks to run" },
    { name: "key", required: false, help: "Optional KeyCode held during simulation (e.g. KeyD)" },
  ],
  func: async ({ args }) => {
    const cliArgs = ["play", String(args.project), "--ticks", String(args.ticks ?? 60)];
    if (args.key) cliArgs.push("--key", String(args.key));
    return runVoxyJson(cliArgs);
  },
});
