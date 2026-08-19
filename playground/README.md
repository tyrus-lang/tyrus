# Tyrus Playground

Web playground for writing, compiling and executing Tyrus code directly in the browser.

## Structure

```
playground/
├── frontend/               # Vite + TypeScript frontend (real ES modules, bundled)
│   ├── index.html
│   ├── vite.config.ts      # Dev server (with /api proxy to the backend) + build config
│   ├── tsconfig.json       # Main app (DOM lib) — excludes worker-runtime.ts, see tsconfig.worker.json
│   ├── tsconfig.worker.json  # worker-runtime.ts alone (WebWorker lib, incompatible with DOM in one program)
│   ├── css/styles.css
│   ├── src/
│   │   ├── main.ts         # Main application logic
│   │   ├── editor.ts       # Monaco Editor wiring (themes, tokens provider, worker setup)
│   │   ├── tyrus-textmate.ts  # Tokenizes Tyrus via the real TextMate grammar
│   │   ├── examples.ts     # Pre-loaded code examples
│   │   ├── share.ts        # Share via compressed short URLs
│   │   ├── worker.ts       # Web Worker communication layer
│   │   ├── worker-runtime.ts  # Worker runtime (WASM integration)
│   │   └── protocol.ts     # Typed message contract between worker.ts and worker-runtime.ts
│   └── public/             # Served as-is at the site root (not bundled/hashed)
│       ├── img/
│       ├── grammars/       # tyrus.tmLanguage.json, synced from editors/vscode/syntaxes/ by scripts/editors
│       └── themes/         # VS Code Dark+/Light+ theme JSON, used to color the TextMate tokens
├── backend/                 # TypeScript + Fastify API
│   ├── src/
│   │   ├── index.ts        # Server entry point
│   │   ├── models.ts       # TypeScript interfaces
│   │   ├── routes.ts       # API routes with validation
│   │   └── routes.test.ts  # Integration tests
│   ├── package.json
│   └── tsconfig.json
├── deploy/
│   ├── nginx.conf          # Nginx configuration
│   ├── deploy.sh           # Production deployment script
│   └── dev.sh              # Local development script
└── README.md
```

## Quick Start

```bash
# Start both frontend and backend for development
./deploy/dev.sh
```

This starts:
- Frontend at `http://localhost:3000`
- Backend at `http://localhost:3001`

## Frontend

- Monaco Editor tokenized by the same generated TextMate grammar as the VS Code extension (`public/grammars/tyrus.tmLanguage.json`, via `vscode-textmate` + `vscode-oniguruma`), colored with copies of VS Code's own Dark+/Light+ themes (`public/themes/`) — so the Playground matches VS Code's colors exactly instead of a hand-picked palette
- Dark/light theme toggle
- Pre-loaded examples (Hello World, Fibonacci, Match, Loops, Const, Enums)
- Share snippets via compressed short URLs
- `Ctrl+Enter` to run code
- Status bar with execution state

## Backend

- TypeScript + Fastify REST API
- MongoDB for snippet storage with gzip compression
- TTL: temporary snippets expire after 30 days, permanent snippets (docs) never expire
- Rate limiting (10 requests/minute per IP)
- Admin token authentication for permanent snippets

## API

### `POST /api/playground/compile`

Compile Tyrus code to WASM. Returns the `.wasm` binary on success or JSON errors on failure.

```json
// Request
{ "code": "function main() { print(\"Hello!\"); }" }

// Response (200) — application/wasm binary
// Response (422) — compilation errors
{ "error": "Compilation failed", "diagnostics": "..." }
```

### `POST /api/playground`

Create a shareable snippet.

```json
// Request
{ "code": "function main(): void { print(\"Hello!\"); }", "permanent": false }

// Response (201)
{ "url": "https://playground.tyruslang.org/s/a1b2c3d4", "shortId": "a1b2c3d4" }
```

### `GET /api/playground/:shortId`

Retrieve a snippet. Returns `code` and `encoding` (`"gzip"` or `"none"`).

### `DELETE /api/playground/:shortId`

Remove a snippet. Requires `Authorization: Bearer <token>` header.

## Configuration

Backend environment variables (`.env`):

```bash
MONGO_URI=mongodb://localhost:27017
DB_NAME=tyrus_playground
PLAYGROUND_ADMIN_TOKEN=your-secret-token
PORT=3001
```

## Testing

```bash
cd backend
npm test
npm run typecheck
npm run lint

cd ../frontend
npm run check   # tsc --noEmit (tsconfig.json + tsconfig.worker.json)
npm run lint    # oxlint
npm run build   # vite build, produces dist/
```

## Deployment

```bash
# Configure and run
DEPLOY_HOST=playground.tyruslang.org DEPLOY_USER=deploy ./deploy/deploy.sh
```

Requires `rsync` and SSH access to the target server.

## Architecture

1. User writes code in Monaco Editor.
2. Code is sent to the backend (`POST /api/playground/compile`).
3. Backend invokes `tyrus build --compile-target wasm` in an isolated temp directory.
4. WASM binary is returned to the browser.
5. Web Worker loads and executes the WASM via `WebAssembly.instantiate`.
6. stdout/stderr are captured via exported buffer functions and displayed in the output panel.
7. Shared snippets are compressed with gzip and stored in MongoDB.
8. Short URLs (`/s/{shortId}`) load snippets from the backend.

## Implementation Status

See `../tyrus-roadmaps/playground.md` for the full implementation plan and checklist.
