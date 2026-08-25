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

## Start the Server

<!-- @include: ../.fragments/tooling/lsp-start-server.md -->

The server communicates over stdio. Editor integrations should launch `tyrus lsp` and rely on shared compiler diagnostics instead of duplicating language rules in each editor client.

## Diagnostics and Fixes

Compiler and linter diagnostics should preserve stable codes, accurate ranges, related information, and concrete help. When the compiler or linter has a deterministic edit, the Language Server should expose it as a code action.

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

Kate uses XML-based syntax definitions. Install the Tyrus definition by copying `tyrus.xml` to the syntax directory for your platform:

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
