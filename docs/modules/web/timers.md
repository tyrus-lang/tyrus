---
title: Timers and Scheduling
description: Run code after a delay, on an interval, before the next frame, or when the browser is idle in tyrus:web.
---

# Timers and Scheduling

These functions schedule work in the page: once after a delay, repeatedly, before the next frame, or when the browser is idle. A timer belongs to the component whose code created it, as described in [onMount & onCleanup](./lifecycle.md).

## Functions

| Function | Signature | Description |
|----------|-----------|-------------|
| `setInterval` | `(fn: () => void, ms: i32) => i32` | Repeatedly calls a function with a fixed time delay between each call. |
| `clearInterval` | `(id: i32) => void` | Cancels a timed, repeating action previously established by `setInterval`. |
| `setTimeout` | `(fn: () => void, ms: i32) => i32` | Sets a timer which executes a function once after the timer expires. |
| `clearTimeout` | `(id: i32) => void` | Cancels a timeout previously established by `setTimeout`. |
| `requestAnimationFrame` | `(fn: () => void) => i32` | Enqueues a callback before the next browser repaint. |
| `cancelAnimationFrame` | `(id: i32) => void` | Cancels an animation frame request previously scheduled. |
| `requestIdleCallback` | `(fn: () => void) => i32` | Queues a low-priority task to run during browser idle periods. |
| `cancelIdleCallback` | `(id: i32) => void` | Cancels an idle callback previously scheduled. |
| `createIdleCallback` | `(onIdle: (timeRemaining: f64) => void, timeoutMs?: i32) => () => void` | Defers low-priority background execution to browser idle periods via requestIdleCallback. |
| `sleep` | `(ms: i32) => Promise<void>` | Pauses async execution for the specified number of milliseconds. |
| `performanceNow` | `() => f64` | Returns a high-resolution timestamp in milliseconds. |
| `performanceMark` | `(markName: string) => void` | Creates a timestamp mark in the browser performance timeline. |
| `performanceMeasure` | `(measureName: string, startMark?: string, endMark?: string) => f64` | Measures elapsed duration between performance marks in milliseconds. |
| `clearPerformanceMarks` | `(name?: string) => void` | Clears stored performance marks from browser memory. |
| `clearPerformanceMeasures` | `(name?: string) => void` | Clears stored performance measures from browser memory. |
| `createDebounceDispatcher` | `(delayMs: i32, onTrigger: (arg: string) => void) => (arg: string) => void` | Debounces string event dispatching until specified quiet period elapses in milliseconds. |
| `createThrottleDispatcher` | `(intervalMs: i32, onTrigger: (arg: string) => void) => (arg: string) => void` | Throttles string event dispatching ensuring execution at most once every interval milliseconds. |
| `createIdleTimer` | `(timeoutMs: i32, onIdle: () => void, onActive?: () => void) => () => void` | Triggers idle callback after specified duration of user inactivity. |
| `createFps` | `(onFps: (fps: i32) => void) => () => void` | Measures rendering frame rate and reports active FPS every second. |
| `createFpsMeter` | `(onFpsUpdate: (fps: i32) => void) => () => void` | Measures rendering frame rate via requestAnimationFrame emitting frames per second. |
| `computeMetrics` | `(numbersJson: string) => string` | Computes statistical metrics (mean, stdDev, min, max, median, p95, p99) in JSON format, ignores non-finite values, and uses nearest-rank percentiles. Invalid or empty input returns `{}`. |
| `createAdaptiveRate` | `(baseIntervalMs: i32, onTick: () => void) => () => void` | Uses 2.5 times the base interval when the battery is below 20% and is not charging; disposal cancels pending work, including an in-flight battery lookup. |
