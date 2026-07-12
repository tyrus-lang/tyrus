# rsts Language Support

<p align="center"><img src="images/rsts-logo.png" alt="rsts logo" width="160"></p>

Official Visual Studio Code extension for the **rsts** language.

## Features

The extension currently provides:

- language registration for `.rsts` files;
- rsts branding for the installed extension and a language icon for `.rsts` files when the active file icon theme honors language-contributed icons;
- syntax highlighting through the bundled TextMate grammar;
- editor configuration for comments, brackets, auto-closing pairs, surrounding pairs, and indentation;
- Language Server startup through the `rsts lsp` command;
- parser, semantic, ownership, import, and type diagnostics from the native rsts analysis pipeline;
- translucent full-line highlighting for errors and warnings while preserving the standard diagnostic underline;
- hover information for variables, parameters, functions, imports, and inferred expression types;
- go to definition within the current file and across imported local modules;
- find all references to a symbol across the whole project;
- **Rename Symbol** (`F2`) across the project — updates the definition, every `import` (the imported name, keeping any `as` alias), and every use in one refactor. Typing over a name by hand only edits that spot; use `F2` (or right-click → "Rename Symbol") to propagate the rename to the imports;
- signature help showing parameter names while filling in a call;
- completion for local symbols, imported symbols, native exports, and function call snippets;
- member completion for arrays, strings, `RegExp`, `HttpRouter`, `HttpStatus`, and `HttpError`;
- hover, completion, signature help, and diagnostics for the declarative `rsts:http` API, including `HttpReply<T>`, `reply.status(HttpStatus.X).send(...)`, `reply.error(HttpError.X(...))`, and `HttpError.custom(status, errorCode, message)`;
- keyword, literal, primitive type, native type, interface, and type alias completions;
- syntax highlighting and completions for the full numeric type set: `i32`, `i64`, `i128`, `isize`, `u32`, `u64`, `u128`, `usize`, `f32`, `f64`, and `f128`;
- syntax highlighting and language server support for `as const` const assertions and `readonly` type annotations;
- syntax highlighting and LSP diagnostics for optional object properties, excess object properties, and immutable object updates;
- parameter name inlay hints at call sites;
- semantic highlighting for words reserved for future language features;
- automatic imports for project exports and native exports;
- Quick Fix code actions for identifiers that can be imported;
- document formatting through the language server (`rsts-fmt`), gated by `rsts.format.enable`;
- JSON Schema validation, hover, and completion for `rsts-fmt.json` and `rsts-lint.json`.

## Configuration

For `.rsts` files, the extension automatically provides these defaults without writing them to the user or workspace `settings.json`:

```json
"[rsts]": {
  "editor.defaultFormatter": "rsts.rsts-language-support",
  "editor.formatOnSave": true
}
```

User and workspace settings still take precedence. Open VS Code Settings with `Ctrl+,` and search for `rsts`, or use `@ext:rsts.rsts-language-support` to show only this extension's settings.

- `rsts.server.path`: path to the `rsts` executable used to start `rsts lsp`. Defaults to `rsts`.
- `rsts.format.enable`: enables the `.rsts` document formatter. Defaults to `true`.
- `rsts.diagnostics.highlightWholeLine`: highlights the full line behind errors and warnings while preserving the standard diagnostic underline. Defaults to `true`; set it to `false` to use only the editor's standard diagnostic presentation.

## Testing a Warning

The shortest default warning is `prefer-const`: declare a `let` binding and never reassign it.

```rsts
let message: string = "warning example";
console.log(message);
```

The editor reports that `message` is never reassigned and offers a Quick Fix to replace `let` with `const`.

## Development

The `rsts` executable must be up to date and available in `PATH`. From the repository root:

```bash
./scripts/rsts
cd editors/vscode
npm install
npm run check
npm run build
```

Open `editors/vscode` in VS Code and press `F5`. To use a different executable, configure `rsts.server.path`.

## Packaging

From the repository root, run the complete packaging and installation process with:

```bash
./scripts/code
```

Or run it manually from `editors/vscode`:

```bash
npm run package
code --install-extension rsts-language-support-0.2.0.vsix --force
```
