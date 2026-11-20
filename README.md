# Tyrus

**TypeScript syntax. Rust semantics.**

![Tyrus](docs/public/tyrus-1200x630-compress.png)

Tyrus is a native programming language with concise syntax and ownership and borrowing checks.

`match` supports literal and range alternatives separated by `|`, so several cases can share one arm. Alternative patterns cannot introduce bindings yet, and the compiler reports `E0658` if they do.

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

Choose the web target for a responsive signal-counter starter with a branded hero, an environment badge, an interactive counter card, and a documentation card. The generated project includes a `.env` containing `TYRUS_PUBLIC_TYRUS_ENV=development` for frontend access, component-scoped CSS beside components in `src/components/`, a global `style.css`, and a `public/` folder with the Tyrus logo and favicon. Component CSS supports nested selectors with `&`, implicit descendants, and nested grouping rules including `@starting-style`, with bounded selector expansion and comment-safe local keyframe rewriting. Its `.gitignore` excludes generated `dist/` output. When Tailwind is enabled, the decrement and increment buttons use rose and emerald Tailwind color utilities; without Tailwind, their colors come from the component stylesheet. The CLI asks whether to enable Tailwind CSS and records that choice in `tyrus.json` under `css.tailwind`; `--tailwind true|false` selects the answer without an interactive prompt. When enabled, Tyrus downloads and verifies the official standalone Tailwind CSS CLI, caches it for the user, and uses it to process Tyrus and HTML sources during web builds; manually setting `css.tailwind: true` triggers setup before the next build or `tyrus dev`. Failed downloads retry every five seconds until successful or interrupted with Ctrl+C, and component-scoped CSS stays in the generated stylesheet. `tyrus dev` opens the selected local URL in the default browser and tries the next available port when 7140 is occupied.

In web projects, `tyrus dev` refreshes the browser after a successful build when `app.js` changes, including Tailwind class changes in `.tyr` files. When only `app.css` changes, it updates the stylesheet link without reloading the page.

Web projects can import Lucide icons from `tyrus:icons/lucide`, for example `import { Minus, Plus } from "tyrus:icons/lucide";`. Tyrus maps PascalCase imports to the pinned `lucide-static` catalog during the build, downloads only uncached imported SVGs, verifies their HTTPS metadata and SHA-256 digests, and emits only icons used by the app or each lazy route chunk. The generated SVGs are sanitized and inline, so the browser makes no icon CDN requests. Tyrus retains the applicable license notices in its own distribution; generated projects and app bundles do not receive duplicate license files.

Build artifacts go to `target/debug/` by default and `target/release/` with `tyrus build --release`. `tyrus dev` uses `target/debug/` and clears the terminal before each rebuild so the latest status replaces earlier failures.

The tag-triggered native release workflow is configured for Linux x86_64, macOS Apple Silicon, and Windows x86_64. It packages the CLI, native runtime, and matching LLVM tools after each platform's build and smoke checks pass.

Visit the [LSP editor support guide](https://tyruslang.org/docs/tooling/lsp) to choose support for VS Code, Neovim, Zed, IntelliJ, or Kate.

`createRoot` passes both a disposer and an owner-bound `registerCleanup` callback, so async work can register cleanup after `await` without relying on shared async context; registrations after disposal run immediately.

Run `npm run web:browser:test` after building `../tyrus-web` to exercise signal-driven DOM updates, route owner disposal and remount, three-level nested outlets with merged route parameters, keyed nested component identity and cleanup, `Suspense` fallback/content transitions and owner disposal for concurrent event, `onMount`, and effect Promises, lazy chunks, prefetch, retry, and the separate development inspector in Chrome or Chromium. The harness also imports the current Tyrus Web runtime source for the real-browser keyed-component and `Suspense` lifecycle checks. When the example was built with development instrumentation, the check verifies that source maps resolve app and lazy route chunk positions to Tyrus source files in the inspector.

The `clipboardWriteText`, `clipboardReadText`, `copyToClipboard`, `readFromClipboard`, `copyElementText`, `clipboardWriteBlob`, `requestNotificationPermission`, `queryPermission`, `getCurrentPosition`, `getBattery`, `getBatteryStatus`, `requestWakeLock`, `releaseWakeLock`, `registerServiceWorker`, `unregisterServiceWorker`, `requestFullscreen`, `exitFullscreen`, `share`, `setAppBadge`, `clearAppBadge`, `cachePut`, `cacheMatch`, `cacheDelete`, `idbSet`, `idbGet`, `idbDelete`, `idbClear`, `idbGetAllKeys`, `idbCount`, `getStorageEstimate`, `isStoragePersisted`, `requestStoragePersistence`, `lockScreenOrientation`, `createScreenOrientationLock`, `requestPointerLock`, `playAudio`, `getUserMedia`, `getDisplayMedia`, `runWorkerTask`, `createWorkerPool`, `createWorkerTaskQueue`, `createEyeDropperPicker`, `captureElementScreenshot`, `cryptoDigest`, `cryptoHmacSha256`, `compressString`, `decompressString`, `resizeImage`, `cropImage`, `extractDominantColor`, `createPeerConnection`, `keepScreenAwake`, `createSystemNotification`, `createWebShareTarget`, and `createFontLoader` in `tyrus:web` return `Promise<Result<..., WebError>>`; the actions returned by `createCanvasRecorder` and `createIndexedDbClient` use the same contract, and `createIndexedDbClient` upgrades an existing database when its requested object store is missing. Browser APIs report stable errors for unsupported browsers, insecure contexts, denied permission, cancellation, invalid selectors, missing elements, invalid data, and operation failures; image helpers also report decode, dimension, crop-bound, canvas, transform, encoding, invalid-source, and pixel-read errors and enforce 16,384-pixel sides and a 64-megapixel limit. A `false` result from `requestStoragePersistence` means the browser declined persistence; orientation locks may require an eligible browsing context, a user gesture, or fullscreen mode. Trigger operations that require transient user activation directly from a user gesture.

`createTask()` provides owner-scoped asynchronous work with typed `Promise<Result<T, E>>` outcomes, reactive status and value fields, cancellation, and `latest`, `parallel`, or FIFO `queue` concurrency. The `<Task>` component auto-runs an idle task and cancels it when its owner is disposed; task states can be rendered with `Switch` and `Match`. See [Tasks](docs/modules/web/tasks.md).

The compiler and Language Server emit the non-blocking `E3313` accessibility warning for JSX controls without accessible names, invalid static local label/ARIA ID references, and non-native `onClick` handlers without a keyboard handler. These checks are intentionally incomplete and do not replace assistive-technology or browser testing; see [JSX accessibility diagnostics](docs/modules/web/accessibility.md).

For raw HTML, `unsafeRawHtml` accepts only the opaque `SafeHtml` type. Create it with `sanitizeHtml` for allowlist-sanitized markup or `escapeHtmlToSafeHtml` to render plain text literally; ordinary strings and object literals cannot be passed to the sink. The browser runtime uses Trusted Types when the API is available.

## Documentation

- [https://tyruslang.org](https://tyruslang.org)

## Playground

- [https://playground.tyruslang.org](https://playground.tyruslang.org)

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for contribution guidelines.

## License

See [LICENSE](LICENSE) for the license terms.
