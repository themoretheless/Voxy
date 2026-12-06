import { defineOpenCliAdapter, runVoxyJson } from "./_adapter.ts";

export default defineOpenCliAdapter({
  site: "voxy",
  name: "editor",
  description: "Drive a live voxy_editor window (status, select, focus, reload, save, apply-prefab, profiler, undo, redo, play)",
  browser: false,
  args: [
    { name: "action", positional: true, required: true, help: "status | select | focus | reload | save | apply-prefab | profiler | undo | redo | play" },
    { name: "target", positional: true, required: false, help: "Object ID (for select) or on|off (for play)" },
    { name: "project", short: "p", required: true, help: "Project folder or project.voxy" },
  ],
  func: async ({ args }) => {
    const cliArgs = ["editor", String(args.action)];
    if (args.target) cliArgs.push(String(args.target));
    cliArgs.push("--project", String(args.project));
    return runVoxyJson(cliArgs);
  },
});
