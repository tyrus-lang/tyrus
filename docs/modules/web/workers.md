---
title: Workers and Messaging
description: Run work in background workers and send messages between tabs in tyrus:web.
---

# Workers and Messaging

These functions move work off the page thread and carry messages between tabs of the same origin.

## Functions

| Function | Signature | Description |
|----------|-----------|-------------|
| `createWorker` | `(scriptUrl: string, onMessage: (msg: string) => void) => (data: string) => void` | Spawns a dedicated Web Worker thread and returns a postMessage sender. |
| `runWorkerTask` | `(workerScriptUrl: string, payloadJson: string) => Promise<Result<string, WebError>>` | Dispatches one-off computation to a dedicated Web Worker and returns its JSON result or a structured worker error. |
| `createWorkerPool` | `(workerScriptUrl: string, poolSize?: i32) => (taskPayload: string) => Promise<Result<string, WebError>>` | Manages a round-robin pool of reusable Web Workers; task failures resolve with `Err(WebError)`. |
| `createWorkerTaskQueue` | `(workerUrl: string, concurrency?: i32) => (taskPayload: string) => Promise<Result<string, WebError>>` | Dispatches parallel tasks through Web Workers and reports worker failures with `Result`. |
| `createSharedWorker` | `(scriptUrl: string, onMessage: (msg: string) => void) => (msg: string) => void` | Connects to shared background worker thread accessible across multiple tabs or windows. |
| `broadcastPost` | `(channel: string, message: string) => void` | Broadcasts a message to all tabs on a BroadcastChannel. |
| `broadcastSubscribe` | `(channel: string, handler: (message: string) => void) => () => void` | Subscribes to broadcast channel messages with auto-cleanup. |
| `createBroadcastChannel` | `(channelName: string, onMessage: (msg: string) => void) => (msg: string) => void` | Establishes cross-tab communication channel broadcasting messages to same-origin contexts. |
