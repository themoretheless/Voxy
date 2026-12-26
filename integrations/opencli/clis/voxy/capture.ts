import { defineOpenCliAdapter, runVoxyJson } from "./_adapter.ts";

export default defineOpenCliAdapter({
  site: "voxy",
  name: "capture",
  description: "Capture a live PNG screenshot from a running voxy_editor window (or offscreen fallback)",
  browser: false,
  args: [
    { name: "project", positional: true, required: true, help: "Project folder or project.voxy" },
    { name: "output", short: "o", required: true, help: "Output PNG file path" },
    { name: "live", type: "bool", default: true, help: "Capture live voxy_editor window when running" },
  ],
  func: async ({ args }) => {
    const project = String(args.project);
    const out = String(args.output);
    if (args.live !== false) {
      const status = await runVoxyJson<Record<string, any>>(["editor", "status", "--project", project]);
      if (status.data?.liveWindowConnected) {
        return runVoxyJson(["editor", "capture", "--project", project, "-o", out]);
      }
    }
    return runVoxyJson(["export", project, "-o", out]);
  },
});
