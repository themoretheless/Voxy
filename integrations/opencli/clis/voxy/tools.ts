import { defineOpenCliAdapter, runVoxyJson } from "./_adapter.ts";

export default defineOpenCliAdapter({
  site: "voxy",
  name: "tools",
  description: "Search Voxy MCP capabilities by keyword/domain or emit compact TypeScript/Rush SDK signatures",
  browser: false,
  args: [
    { name: "query", positional: true, required: false, help: "Space-separated search keywords" },
    { name: "domain", short: "d", required: false, help: "Domain filter (project, assets, scene, prefabs, play, ui, world, package, render)" },
    { name: "dts", type: "bool", default: false, help: "Return compact TypeScript .d.ts declarations" },
    { name: "rush", type: "bool", default: false, help: "Return Rush host SDK reference" },
    { name: "limit", type: "int", default: 25, help: "Maximum matches (1..100)" },
  ],
  columns: ["name", "domain", "read_only", "required_args", "description"],
  func: async ({ args }) => {
    const cliArgs = ["tools"];
    if (args.query) cliArgs.push(String(args.query));
    if (args.domain) cliArgs.push("--domain", String(args.domain));
    if (args.dts) cliArgs.push("--dts");
    if (args.rush) cliArgs.push("--rush");
    if (args.limit !== undefined) cliArgs.push("--limit", String(args.limit));
    const res = await runVoxyJson<Record<string, any>>(cliArgs);
    if (args.dts && res.typescript) {
      return [{ typescript: res.typescript }];
    }
    if (args.rush && res.rush_guide) {
      return [{ rush_guide: res.rush_guide }];
    }
    return (res.tools ?? []).map((t: Record<string, any>) => ({
      name: t.name,
      domain: t.domain,
      read_only: t.read_only,
      required_args: (t.required_args ?? []).join(", "),
      description: t.description,
    }));
  },
});
