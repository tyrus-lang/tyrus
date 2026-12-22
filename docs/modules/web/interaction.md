---
title: Interaction, Gestures and Animation
description: Handle shortcuts, outside clicks, hover, drag, swipe, zoom and focus traps, and animate values in tyrus:web.
---

# Interaction, Gestures and Animation

These functions attach behavior to elements found by a CSS selector. Each returns a disposer when it installs listeners; listeners installed inside a component are removed with it.

## Functions

| Function | Signature | Description |
|----------|-----------|-------------|
| `onShortcut` | `(keyCombo: string, handler: () => void) => () => void` | Registers a keyboard shortcut with automatic cleanup. |
| `createHotkeys` | `(combo: string, handler: () => void) => () => void` | Registers global keyboard hotkey shortcut combination with teardown handle. |
| `onClickOutside` | `(selector: string, handler: () => void) => () => void` | Listens for clicks outside the matched element with cleanup function. |
| `createClickAwayListener` | `(targetSelector: string, onClickAway: () => void) => () => void` | Invokes the callback for clicks outside the target and respects composed event paths through open Shadow DOM. |
| `onHover` | `(selector: string, onEnter: () => void, onLeave: () => void) => () => void` | Listens for mouse enter and leave events on the matched element. |
| `createHoverCard` | `(targetSelector: string, cardSelector: string, delayMs?: i32) => () => void` | Controls popover card visibility on hover with configurable entry and exit delay. |
| `createLongPress` | `(selector: string, delayMs: i32, onLongPress: () => void) => () => void` | Detects sustained pointer or touch hold gesture on target element. |
| `createLongPressListener` | `(selector: string, delayMs: i32, onLongPress: () => void) => () => void` | Detects a sustained mouse or touch press; movement, release, touch cancellation, pointer cancellation, owner disposal, or the returned disposer cancels pending work. A delay of `0` is supported. |
| `createDraggable` | `(selector: string, onDrag: (x: f64, y: f64) => void) => () => void` | Binds pointer drag listeners and emits relative offset deltas. |
| `createSortableList` | `(containerSelector: string, onReorder: (from: i32, to: i32) => void) => () => void` | Drag-and-drop sortable list reordering with reorder callback and cleanup. |
| `createSwipe` | `(selector: string, threshold: f64, onSwipe: (direction: string) => void) => () => void` | Detects touch swipe gestures emitting left, right, up, or down direction. |
| `createPinchZoom` | `(selector: string, onScale: (scale: f64) => void) => () => void` | Detects multi-touch pinch gestures and reports relative scale factor. |
| `createPanZoom` | `(containerSelector: string, optionsJson?: string) => () => void` | Interactive pan and zoom canvas with pointer drag and mouse wheel scaling. |
| `createWheelZoom` | `(selector: string, onZoom: (factor: f64) => void) => () => void` | Captures wheel events on target element calculating smoothed zoom delta factor. |
| `createFloating` | `(refSelector: string, floatSelector: string, placement?: string) => void` | Positions floating dropdown or tooltip with collision detection. |
| `createFocusTrap` | `(selector: string) => () => void` | Restricts Tab keyboard navigation within modal container with auto-restore. |
| `createFocusTrapContainer` | `(containerSelector: string) => () => void` | Moves focus into the container, cycles Tab and Shift+Tab through current focusable children, makes an empty container temporarily focusable, restores prior focus on disposal, and removes its listener with the owner. |
| `trapFocusWithin` | `(selector: string) => () => void` | Traps keyboard focus cycling strictly within modal container with cleanup handle. |
| `announce` | `(message: string) => void` | Injects an accessible message into an ARIA live region. |
| `createA11yAnnouncer` | `() => (message: string, politeness?: string) => void` | Creates screen reader accessibility live region announcing dynamic text updates. |
| `createSpring` | `(initial: f64, stiffness?: f64, damping?: f64) => [f64, (target: f64) => void]` | Creates a reactive physics spring tracking numerical target value. |
| `createTween` | `(initial: f64, durationMs?: f64, easing?: string) => [f64, (target: f64) => void]` | Creates an eased numeric interpolation signal with configurable easing. |
| `createRipple` | `(selector: string, color?: string) => () => void` | Spawns dynamic ink ripple animation at the exact pointer contact coordinate. |
| `createClickRipple` | `(selector: string) => () => void` | Attaches material design ripple click feedback animation to interactive element. |
| `createTilt` | `(selector: string, maxAngle?: f64) => () => void` | Applies interactive 3D perspective parallax tilt on mouse move with auto-reset. |
| `createInteractionTelemetry` | `(componentName: string, onSample: (metricJson: string) => void) => () => void` | Collects Real User Monitoring interaction telemetry and click timing samples. |
