# rsts Language Support

Official Visual Studio Code extension for the **rsts** language.

## Features

The extension currently provides:

- language registration for `.rsts` files;
- syntax highlighting through the bundled TextMate grammar;
- editor configuration for comments, brackets, auto-closing pairs, surrounding
  pairs, and indentation;
- Language Server startup through the `rsts lsp` command;
- parser, semantic, ownership, import, and type diagnostics from the native
  rsts analysis pipeline;
- hover information for variables, parameters, functions, imports, and inferred
  expression types;
- go to definition within the current file and across imported local modules;
- completion for local symbols, imported symbols, native exports, and function
  call snippets;
- member completion for arrays and `HttpRouter`;
- parameter name inlay hints at call sites;
- automatic imports for project exports and native exports;
- Quick Fix code actions for identifiers that can be imported;
- document formatting for the current editor buffer through `rsts fmt --stdout`;
- JSON Schema validation, hover, and completion for `rsts-fmt.json`.

## Configuration

- `rsts.server.path`: path to the `rsts` executable used to start `rsts lsp`.
  Defaults to `rsts`.
- `rsts.format.enable`: enables the `.rsts` document formatter. Defaults to
  `true`.

## Known Gaps

The extension intentionally delegates language diagnostics and semantic editor
features to the native Language Server. Some client-side/editor features are
still behind the current language surface:

- the TextMate grammar does not yet highlight every current lexer token and
  language construct;
- string member completions are not exposed yet;
- keyword completions are incomplete;
- optional chaining member completions are incomplete;
- function highlighting does not yet cover generic arrow functions,
  destructured parameters, rest parameters, default parameters, optional
  parameters, and inline object types.

## Implementation Queue

Implement the following items in order. Each item should include focused tests
or validation before moving to the next one.

1. **Safe formatter input** - implemented
   - Format the current VS Code document contents instead of the stale file on
     disk.
   - Preserve project-root `rsts-fmt.json` discovery.
   - Keep `rsts.format.enable` behavior unchanged.
   - Validate formatting with unsaved changes.

2. **TextMate grammar token sync**
   - Add highlighting for `type`, `unknown`, `never`, `readonly`, `extends`,
     `break`, `continue`, `do`, `switch`, `case`, `default`, `match`, and
     `when`.
   - Add highlighting for spread, increment/decrement, bitwise operators, shift
     operators, and compound bitwise/shift assignments.
   - Keep existing TypeScript-like syntax scopes stable where possible.

3. **String member completions**
   - Add LSP completion items for supported string fields and methods:
     `length`, `charAt`, `charCodeAt`, `includes`, `startsWith`, `endsWith`,
     `indexOf`, `lastIndexOf`, `slice`, `substring`, `trim`, `trimStart`,
     `trimEnd`, `toLowerCase`, `toUpperCase`, `replace`, `repeat`, `padStart`,
     `padEnd`, and `concat`.
   - Include function snippets with parameter names matching the type checker.
   - Add LSP unit tests for `string` receiver completions.

4. **Keyword and literal completions**
   - Complete the keyword list with current language constructs and built-in
     literal tokens.
   - Include `type`, `import`, `export`, `from`, `as`, `extends`, `unknown`,
     `never`, `readonly`, `break`, `continue`, `do`, `switch`, `case`,
     `default`, `match`, `when`, `null`, `true`, and `false`.
   - Add tests that verify the completion labels exist.

5. **Optional chaining member completions**
   - Update receiver detection so `value?.` provides the same member completion
     surface as `value.` where applicable.
   - Cover arrays, strings, and `HttpRouter`.
   - Add LSP tests for optional chaining completions.

6. **Function and parameter grammar improvements**
   - Highlight generic arrow functions such as `const id = <T>(value: T): T =>`.
   - Highlight destructured, rest, optional, and default parameters.
   - Highlight inline object parameter types and function type annotations.
   - Validate the grammar JSON and manually inspect representative examples.

7. **Formatter and schema documentation sync**
   - Keep `rsts-fmt.json` schema options aligned with `RSTS-FMT.md`,
     `src/main.rs`, and `crates/rsts-fmt/src/config.rs`.
   - Add schema validation checks to the extension validation flow if practical.

8. **Packaging verification**
   - Run `npm run check`, `npm run build`, and `npm run package`.
   - Install the generated VSIX and verify diagnostics, formatting,
     completions, hover, go to definition, inlay hints, auto-imports, and
     Quick Fix actions in a real workspace.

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
