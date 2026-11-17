# Tyrus

**TypeScript syntax. Rust semantics.**

![Tyrus](docs/public/tyrus-1200x630-compress.png)

Tyrus is a native programming language with concise syntax and ownership and borrowing checks.

## Getting Started

Install Tyrus on macOS, Linux, or WSL:

```sh
curl -fsSL https://tyruslang.org/install.sh | sh
```

On Windows, run this in PowerShell:

```powershell
irm https://tyruslang.org/install.ps1 | iex
```

Create a project with the interactive CLI:

```sh
tyrus new
```

The CLI asks for the project name and target, then scaffolds the project from your answers.

Build artifacts go to `target/debug/` by default and `target/release/` with `tyrus build --release`. `tyrus dev` uses `target/debug/` and clears the terminal before each rebuild so the latest status replaces earlier failures.

The tag-triggered native release workflow is configured for Linux x86_64, macOS Apple Silicon, and Windows x86_64. It packages the CLI, native runtime, and matching LLVM tools after each platform's build and smoke checks pass.

Visit the [LSP editor support guide](https://tyruslang.org/docs/tooling/lsp) to choose support for VS Code, Neovim, Zed, IntelliJ, or Kate.

Browser applications can use `tyrus:web`. Its HTTP helpers (`fetchJson`, `postJson`, `putJson`, `patchJson`, `deleteJson`, and `fetchText`) return `Promise<Result<T, WebError>>`; handle request failures with `onfail` and branch on the stable `WebError.code` when needed. Web builds inline only declared `TYRUS_PUBLIC_*` environment variables, and reject private `process.env` access so server secrets cannot silently enter browser bundles. The build environment overrides `.env` unless `security.envSealed` is enabled. Router links preserve browser behavior for modified and external navigation, and active links expose `aria-current`. Rendered DOM event handlers run inside their captured owner, error boundary, and Suspense context; their listeners are removed with the owner. `windowSize()` and `windowScroll()` share one browser listener each across active owners; `onOnlineChange()` shares `online` and `offline` listeners, and all are released after their last subscriber is disposed. `tyrus build` also emits `module-graph.json` for tools to inspect static module provenance; this metadata is not executable chunks. `createForm` provides reactive values, errors, touched fields, reset, and submission state; form serialization preserves repeated fields and reports file metadata. Use `sanitizeHtml` before `rawHtml` when rendering externally supplied markup. Keyed `<For>` rows whose root is the same function component can update props, including their index, while preserving local signals and DOM nodes. `<VirtualFor>` renders a fixed-height, keyed window of large collections with configurable overscan, keyboard scrolling, and an explicit signed 32-bit pixel limit. See the [tyrus:web guide](https://tyruslang.org/docs/modules/web/).

## Documentation

- [https://tyruslang.org](https://tyruslang.org)

## Playground

- [https://playground.tyruslang.org](https://playground.tyruslang.org)

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for contribution guidelines.

## License

See [LICENSE](LICENSE) for the license terms.
