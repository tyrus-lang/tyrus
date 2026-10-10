---
title: Language Server Protocol
description: Overview of Tyrus editor support through the Language Server Protocol.
---

# Language Server Protocol

The Tyrus Language Server provides shared editor intelligence for VS Code, Neovim, Zed, Kate, and IntelliJ/WebStorm integrations.

## Features

- Diagnostics
- Hover
- Completion
- Signature help
- Code actions
- Semantic tokens

Inside a test file, completion and hover cover the `tyrus:test` surface: the matchers after `expect(...)`, the `.not`, `.rejects` and `.resolves` modifiers, and the modifiers after `test.`, `it.` or `describe.`.

Inside a `db.query` SQL string literal, completion suggests tables and columns from the local schema snapshot. Hover on a table or column shows its schema information, including optionality introduced by an outer join. The compiler and Language Server use the same snapshot for SQL diagnostics.

## Start the Server

<!-- @include: ../.fragments/tooling/lsp-start-server.md -->

The server communicates over stdio. Editor integrations should launch `tyrus lsp` and rely on shared compiler diagnostics instead of duplicating language rules in each editor client.

## Diagnostics and Fixes

Compiler and linter diagnostics should preserve stable codes, accurate ranges, related information, and concrete help. When the compiler or linter has a deterministic edit, the Language Server should expose it as a code action.

## Performance Diagnostics

Set `TYRUS_LSP_TRACE=1` in the server process to write stage timings to stderr. Trace output contains stage names and durations only, including separate process request, `initialize`, root setup, initialization options, capability construction, watcher registration, environment reload, lexing and parsing timings, retained token counts, project configuration, import map, and database schema cache/load timing, workspace analysis cache events, and code action counts by diagnostic code; it does not include document text or paths. LSP messages continue to use stdio.

Run the protocol benchmark from the repository root. `--fixture-lines` generates a temporary source fixture; `--fixture-profile` selects flat, nested, comment-dense, or multi-import source; `--fixture-imports` sets the module count for the imports profile; `--open-documents` opens multiple generated documents concurrently; and `--trace` enables server timings during the run. `--enforce-budget` requires a generated fixture and fails when a provider, diagnostics, cold completion, or hover after change exceeds its initial p95 budget. Generated fixtures include a deterministic unused binding so code actions are measured against published diagnostics; the output reports their diagnostic and action counts. The output also separates process spawn from the initialize request, reports first, p50, and p95 request latency, includes full semantic token payload bytes and token count, and samples child-process CPU, peak RSS, and physical read/write bytes from `/proc` when supported; these counters do not measure allocations or filesystem reads served from cache:

```sh
python3 scripts/bench-lsp.py --workspace . --iterations 30
python3 scripts/bench-lsp.py --fixture-lines 1000 --iterations 10 --trace
python3 scripts/bench-lsp.py --fixture-lines 1000 --fixture-profile imports --fixture-imports 32 --iterations 10
python3 scripts/bench-lsp.py --fixture-lines 300 --fixture-profile imports --fixture-imports 8 --open-documents 16 --iterations 10
python3 scripts/bench-lsp.py --fixture-lines 300 --fixture-profile imports --fixture-imports 8 --iterations 30 --enforce-budget
```

Clients may set `initializationOptions.diagnosticDebounceMs` to a value from 0 to 1000 milliseconds; the default is 120 milliseconds.

Clients may also set `initializationOptions.workspaceMaxFiles` (1 to 100000, default 10000), `workspaceMaxDepth` (1 to 256, default 64), and `workspaceExcludeDirectories` (an array of directory names to skip). Built-in exclusions remain active. The VS Code extension exposes these options as `tyrus.workspace.maxFiles`, `tyrus.workspace.maxDepth`, and `tyrus.workspace.excludeDirectories`; scan settings apply after restarting the language server. When a scan reaches a file or depth limit, the server warns that workspace-wide results may omit files.

## Navigation and Quick Fixes

Use your editor's Go to Definition command on an identifier to navigate to local or imported declarations. To apply a deterministic repair, invoke Quick Fix on a diagnostic through the editor's code action command or lightbulb. The server publishes edits through LSP code actions, while keybindings depend on the editor.

## Performance Tracing

Set `TYRUS_LSP_TRACE=1` when starting `tyrus lsp`, or pass `--trace` to the benchmark below. Trace output goes to stderr and reports stage and provider timings without source text, environment values, or secrets. The benchmark reports p50/p95 request latency, edit-to-diagnostic latency, and sampled process CPU, peak RSS, and physical read/write bytes; `--enforce-budget` checks the current latency budgets.

```sh
python3 scripts/bench-lsp.py --binary target/release/tyrus --iterations 30 --fixture-lines 300 --fixture-profile imports --fixture-imports 8 --trace --enforce-budget
```

## Kate

Kate supports the Language Server Protocol through its built-in LSP Client plugin. Tyrus integrates with Kate via the same `tyrus lsp` server used by every other editor.

### Prerequisites

- Tyrus installed and `tyrus` available in `PATH`.
- Kate with the LSP Client plugin (bundled by default on most distributions).

### LSP Configuration

Open Kate and enable **Settings > Configure Kate > Plugins > LSP Client**. Then go to **Settings > Configure Kate > LSP Client > User Server Settings** and set **Settings File** to the configuration file. Creating the JSON file alone does not make Kate load it.

Use the path for your installation:

| Installation | Settings file |
|---|---|
| Linux (native) | `$HOME/.config/kate/lspclient/settings.json` |
| Snap (`classic`) | `$HOME/.config/kate/lspclient/settings.json` |
| Snap (strict confinement) | `$HOME/snap/kate/current/.config/kate/lspclient/settings.json` |

Run `snap list kate` and check the **Notes** column to distinguish the two Snap modes. The official Kate Snap currently uses `classic`, so it reads the same user directories as a native installation.

Add a Tyrus entry:

<!-- @include: ../.fragments/tooling/lsp-kate-settings.md -->

| Field | Purpose |
|---|---|
| `command` | Binary and subcommand that start the LSP. |
| `path` | Additional executable search paths. This makes GUI-launched Kate find the Tyrus binary installed by Cargo even when its inherited `PATH` omits `$HOME/.cargo/bin`. |
| `highlightingModeRegex` | Must match the name of the Tyrus syntax highlighting definition installed in Kate. |
| `rootIndicationFileNames` | Files that signal the project root. Kate walks up the directory tree looking for one of them. |

### Syntax Highlighting

Kate uses XML-based syntax definitions. The Tyrus definition is generated by the xtask crate from the same keyword source as the other editors. On a native Linux installation, run the helper from the repository to copy the generated file:

<!-- @include: ../.fragments/tooling/kate-install-syntax.md -->

Set `KATE_SYNTAX_DIR` when using another Kate data directory. The supported paths are:

| Platform | Path |
|---|---|
| Linux (native) | `$HOME/.local/share/org.kde.syntax-highlighting/syntax/` |
| Flatpak | `$HOME/.var/app/*package-name*/data/org.kde.syntax-highlighting/syntax/` |
| Snap (`classic`) | `$HOME/.local/share/org.kde.syntax-highlighting/syntax/` |
| Snap (strict confinement) | `$HOME/snap/kate/current/.local/share/org.kde.syntax-highlighting/syntax/` |
| Windows | `%USERPROFILE%\AppData\Local\org.kde.syntax-highlighting\syntax\` |
| macOS | `$HOME/Library/Application Support/org.kde.syntax-highlighting/syntax/` |

Restart Kate after installing or updating the file. If a `.tyr` file is already open, go to **Tools > Editing Tools > Refresh Syntax Highlighting** and confirm that its highlighting mode is **Tyrus**. The `highlightingModeRegex` entry activates the server only for documents using that exact mode.

### Verify

Open a `.tyr` file inside a directory containing `tyrus.json`. The LSP starts automatically and provides diagnostics, completion, hover, and other features. Kate does not show a persistent connected indicator, and a valid file can leave the diagnostics panel empty. Test the connection with hover or completion, and use **View > Tool Views > Diagnostics** and **Symbol Outline** for visible results. After changing the JSON, use **Tools > LSP Client > Restart LSP Server** or restart Kate.
