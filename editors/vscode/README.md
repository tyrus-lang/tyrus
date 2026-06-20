# rsts Language Support

Official Visual Studio Code extension for the **rsts** language.

## Features

- syntax highlighting and editing configuration for `.rsts`;
- diagnostics for parser errors, ownership, unknown identifiers, and imports;
- hover information for variables, parameters, and functions;
- go to definition within a file and across modules;
- completion for local symbols with function call snippets;
- parameter name Inlay Hints at call sites;
- automatic imports for symbols exported by the project;
- Quick Fix actions for identifiers that can be imported.

## Development

The `rsts` executable must be up to date and available in `PATH`. From the
repository root:

```bash
./scripts/rsts
cd editors/vscode
npm install
npm run check
npm run build
```

Open `editors/vscode` in VS Code and press `F5`. To use a different executable,
configure `rsts.server.path`.

## Packaging

From the repository root, run the complete packaging and installation process
with:

```bash
./scripts/code
```

Or run it manually from `editors/vscode`:

```bash
npm run package
code --install-extension rsts-language-support-0.2.0.vsix --force
```
