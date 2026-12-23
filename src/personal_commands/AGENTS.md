# Voinc Custom Transformations

<!-- Voinc writes this file and replaces it when it changes. -->

This folder configures custom text transformations for Voinc. Edit `voinc.config.ts` (or `voinc.config.js`; keep only one). `voinc.d.ts` types `@voinc/commands` and is managed by Voinc.

Voinc runs the config in an embedded QuickJS engine and hot-reloads after local `.ts`/`.js`/`.json` edits (type annotations are erased in place; enums, namespaces, parameter properties, and `import x = require()` are unsupported). No Node, Bun, or npm packages are used.

- Allowed imports: `@voinc/commands`, `node:child_process` (`exec`, `execFile`), `node:util` (`promisify`), and relative files (`./lib.ts`, `./data.json`).
- `fetch` and `node:child_process` run only after you approve the config in Voinc's Output pane (pass dictated text via `execFile` args/`input`, never a shell string).
- Check types locally with `npx -y -p typescript tsc`. Full contract, limits, and examples: https://anoma.ly/hex/docs/transforms

```ts
import { defineVoincConfig } from "@voinc/commands"

export default defineVoincConfig({
  transformations: {
    "trim-whitespace": {
      name: "Trim whitespace",
      description: "Remove leading and trailing whitespace",
      transform: (text) => text.trim(),
    },
  },
})
```

Do not reuse built-in IDs (`lowercase`, `spongebob-case`, `no-trailing-punctuation`).
