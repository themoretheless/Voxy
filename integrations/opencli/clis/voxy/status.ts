import { defineOpenCliAdapter, runVoxyJson } from "./_adapter.ts";

export default defineOpenCliAdapter({
  site: "voxy",
  name: "status",
  description: "Inspect a Voxy project, validate scene/gameplay invariants, and check live editor window connectivity",
  browser: false,
  args: [
    { name: "project", positional: true, required: true, help: "Path to project.voxy or project folder" },
  ],
  columns: ["name", "valid", "objects", "assets", "live_window"],
  func: async ({ args }) => {
    const project = String(args.project);
    const [valRes, liveRes] = await Promise.all([
      runVoxyJson<Record<string, any>>(["call", "project_validate", "--project", project]),
      runVoxyJson<Record<string, any>>(["editor", "status", "--project", project]),
    ]);
    const v = valRes.data ?? {};
    const l = liveRes.data ?? {};
    return [
      {
        name: v.name ?? "-",
        valid: Boolean(v.valid),
        objects: v.objectCount ?? 0,
        assets: v.assetCount ?? 0,
        live_window: l.liveWindowConnected ? "connected" : "offline",
      },
    ];
  },
});
