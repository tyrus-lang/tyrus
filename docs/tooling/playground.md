---
title: Playground
description: Write, compile, and run tyrus code directly in the browser.
---

# Playground

The Tyrus Playground is a web-based editor for writing, compiling, and executing Tyrus code without installing anything locally. It compiles your code to WebAssembly on the server and runs it in a sandboxed Web Worker in the browser.

## Access

Open [playground.tyruslang.org](https://playground.tyruslang.org) in any modern browser.

## Features

- **Monaco Editor** with custom Tyrus syntax highlighting.
- **Dark and light themes** via the toggle button.
- **Pre-loaded examples** (Hello World, Fibonacci, Match, Loops, Const, Enums).
- **Ctrl+Enter** to compile and run.
- **Output panel** showing stdout, stderr, and compilation errors.
- **Share links** via short URLs (`/s/{shortId}`).

## How It Works

1. You write code in the editor.
2. Clicking **Run** sends the code to the backend.
3. The backend compiles it to WebAssembly using `tyrus build --compile-target wasm`.
4. The WASM binary is loaded into a sandboxed Web Worker.
5. The Worker executes the code and captures stdout/stderr.
6. Output is displayed in the output panel.

## Limitations

- Code is limited to 8 KB.
- Execution is limited to 5 seconds.
- WASM memory is capped at 8 MB.
- File system, network, and OS modules are unavailable in the sandbox.
- Compilation is rate-limited to 5 requests per minute per IP.
