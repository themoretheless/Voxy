import { defineOpenCliAdapter, runVoxyJson } from "./_adapter.ts";

export default defineOpenCliAdapter({
  site: "voxy",
  name: "exec",
  description: "Execute a sandboxed Voxy Code Mode script (async TypeScript/JS or embedded Rush)",
  browser: false,
  args: [
    { name: "code", short: "e", required: false, help: "Inline TypeScript/JS or Rush script" },
    { name: "file", short: "f", required: false, help: "Script file path (.ts, .js, .r)" },
    { name: "project", short: "p", required: false, help: "Project path" },
    { name: "lang", default: "auto", help: "Language: auto | typescript | javascript | rush" },
    { name: "input", short: "i", required: false, help: "JSON object exposed as `input`" },
    { name: "read-only", type: "bool", default: false, help: "Block mutating tools and stash writes" },
    { name: "output", short: "o", required: false, help: "Save first returned image attachment to disk" },
  ],
  func: async ({ args }) => {
    const cliArgs = ["codemode", "--lang", String(args.lang ?? "auto")];
    if (args.code) cliArgs.push("-e", String(args.code));
    else if (args.file) cliArgs.push("-f", String(args.file));
    else throw new Error("Provide --code (-e) or --file (-f)");
    if (args.project) cliArgs.push("--project", String(args.project));
    if (args.input) cliArgs.push("--input", String(args.input));
    if (args["read-only"]) cliArgs.push("--read-only");
    if (args.output) cliArgs.push("-o", String(args.output));
    return runVoxyJson(cliArgs);
  },
});
