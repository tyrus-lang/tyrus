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

Choose the web target for a responsive signal-counter starter with a branded hero, an environment badge, an interactive counter card, and a documentation card. The generated project includes a `.env` containing `TYRUS_PUBLIC_TYRUS_ENV=development` for frontend access, component-scoped CSS beside components in `src/components/`, a global `style.css`, and a `public/` folder with the Tyrus logo and favicon. Its `.gitignore` excludes generated `dist/` output. When Tailwind is enabled, the decrement and increment buttons use rose and emerald Tailwind color utilities; without Tailwind, their colors come from the component stylesheet. The CLI asks whether to enable Tailwind CSS and records that choice in `tyrus.json` under `css.tailwind`; `--tailwind true|false` selects the answer without an interactive prompt. When enabled, Tyrus downloads and verifies the official standalone Tailwind CSS CLI, caches it for the user, and uses it to process Tyrus and HTML sources during web builds; manually setting `css.tailwind: true` triggers setup before the next build or `tyrus dev`. Failed downloads retry every five seconds until successful or interrupted with Ctrl+C, and component-scoped CSS stays in the generated stylesheet. `tyrus dev` opens the selected local URL in the default browser and tries the next available port when 7140 is occupied.

Build artifacts go to `target/debug/` by default and `target/release/` with `tyrus build --release`. `tyrus dev` uses `target/debug/` and clears the terminal before each rebuild so the latest status replaces earlier failures.

The tag-triggered native release workflow is configured for Linux x86_64, macOS Apple Silicon, and Windows x86_64. It packages the CLI, native runtime, and matching LLVM tools after each platform's build and smoke checks pass.

Visit the [LSP editor support guide](https://tyruslang.org/docs/tooling/lsp) to choose support for VS Code, Neovim, Zed, IntelliJ, or Kate.

Browser applications can use `tyrus:web`. Its HTTP helpers (`fetchJson`, `postJson`, `putJson`, `patchJson`, `deleteJson`, and `fetchText`) return `Promise<Result<T, WebError>>`; handle request failures with `onfail` and branch on the stable `WebError.code` when needed. `resource(fetcher, initial?)` exposes a callable reactive `Resource<T>` with pending, success, and error states while preserving its optional initial value during the first request. `createContext` returns a reactive getter/setter pair, and `createStore` wraps plain objects and arrays in a deep reactive proxy that tracks nested reads and mutations; its value setter applies shallow updates in a batch. Web builds inline only declared `TYRUS_PUBLIC_*` environment variables, and reject private `process.env` access so server secrets cannot silently enter browser bundles. The build environment overrides `.env` unless `security.envSealed` is enabled. Router links preserve browser behavior for modified and external navigation, and active links expose `aria-current`. Imported route component exports and their scoped stylesheets are emitted as lazy chunks, while shared code and the reactive runtime stay in `app.js`. In `tyrus dev`, `Alt+Shift+Y` opens a browser-only reactive inspector with redacted values and a bounded event timeline. Rendered DOM event handlers run inside their captured owner, error boundary, and Suspense context; their listeners are removed with the owner. `windowSize()` and `windowScroll()` share one browser listener each across active owners; `onOnlineChange()` shares `online` and `offline` listeners, and all are released after their last subscriber is disposed. `tyrus build` also emits `module-graph.json` with static module provenance, `dynamicImports`, and lazy chunk mappings; content-fingerprinted chunks can be cached immutably while the app entry and manifest are revalidated. Relative entry and chunk references support deployment under a URL subdirectory when the `app.js` and `chunks/` layout is preserved. Tyrus does not generate an offline service worker or expose a base-path setting yet. `createForm` provides reactive values, errors, touched fields, reset, and submission state; form serialization preserves repeated fields and reports file metadata. Use `sanitizeHtml` before `unsafeRawHtml` when rendering externally supplied markup; the `unsafe` prefix marks this as an explicit HTML injection boundary. `createAudioInputMeter` requests microphone access from a user gesture, reports normalized RMS values, and releases its stream and audio resources when disposed; `stopAudioInputMeter` releases a meter by identifier. Keyed `<For>` rows with the same function component rerun when item or index props change, preserve local signals, and require `signal()` calls to keep the same order. Compatible HTML nodes without refs, bindings, or reactive props preserve DOM identity recursively and update static props, text, and handlers. Reactive slots and nodes with refs or bindings are replaced to keep effects attached to the correct node, and focus and selection are restored where possible. `<VirtualFor>` renders a fixed-height, keyed window of large collections with configurable overscan, keyboard scrolling, and an explicit signed 32-bit pixel limit. See the [tyrus:web guide](https://tyruslang.org/modules/web/).

Run `npm run web:browser:test` after building `../tyrus-web` to exercise signal-driven DOM updates, route owner disposal and remount, lazy chunks, prefetch, retry, and the separate development inspector in Chrome or Chromium. When the example was built with development instrumentation, the check also verifies that source maps resolve app and lazy route chunk positions to Tyrus source files in the inspector.

## Documentation

- [https://tyruslang.org](https://tyruslang.org)

## Playground

- [https://playground.tyruslang.org](https://playground.tyruslang.org)

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for contribution guidelines.

## License

See [LICENSE](LICENSE) for the license terms.
