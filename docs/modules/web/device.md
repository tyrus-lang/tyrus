---
title: Device and Browser Capabilities
description: Read the screen, battery, location and hardware, request permissions, and use fullscreen, sharing and notifications in tyrus:web.
---

# Device and Browser Capabilities

These functions describe the device and the browser and reach capabilities that need a permission or a user gesture.

## Functions

| Function | Signature | Description |
|----------|-----------|-------------|
| `getUserAgent` | `() => string` | Returns the browser user agent identification string. |
| `getLanguage` | `() => string` | Returns the preferred language of the browser user. |
| `getPreferredLanguages` | `() => string[]` | Returns array of user preferred language tags in order of priority. |
| `getScreenInfo` | `() => ScreenInfo` | Returns screen physical dimensions and color depth. |
| `getScreenOrientation` | `() => string` | Returns current screen orientation type string (for example landscape-primary). |
| `lockScreenOrientation` | `(orientation: string) => Promise<Result<boolean, WebError>>` | Locks the display orientation or returns a structured error for unsupported browsers, insecure contexts, invalid orientation values, or ineligible browsing contexts. |
| `unlockScreenOrientation` | `() => void` | Releases display orientation locks. |
| `createScreenOrientationLock` | `(orientation: string) => Promise<Result<boolean, WebError>>` | Locks screen display orientation to portrait or landscape or returns a structured browser error. |
| `unlockScreenOrientationLock` | `() => void` | Unlocks screen display orientation returning control to system auto-rotation. |
| `getDevicePixelRatio` | `() => f64` | Returns display device pixel ratio resolution multiplier. |
| `getDisplayRefreshRate` | `() => Promise<i32>` | Measures display refresh rate in Hertz via frame sampling and returns `60` when the browser does not provide `requestAnimationFrame`. |
| `isHdrSupported` | `() => boolean` | Checks whether the current display hardware supports High Dynamic Range (HDR) content. |
| `isFoldableDevice` | `() => boolean` | Detects dual-screen and foldable devices using CSS screen-spanning media queries. |
| `isTouchDevice` | `() => boolean` | Detects whether the device hardware supports touchscreen interactions. |
| `isTouchScreenDevice` | `() => boolean` | Detects whether device possesses physical touch input hardware via navigator.maxTouchPoints. |
| `getHardwareConcurrency` | `() => i32` | Returns the number of logical processor cores available to the browser. |
| `getDeviceCpuCores` | `() => i32` | Returns the logical processor count from `navigator.hardwareConcurrency`, or `0` when the value is unavailable. |
| `getDeviceMemory` | `() => f64` | Returns approximate device RAM capacity in gigabytes. |
| `getMemoryUsageInfo` | `() => string` | Returns JS heap usage metrics (used, total, and heap limit) as a JSON string. |
| `getBattery` | `() => Promise<Result<BatteryInfo, WebError>>` | Returns device battery status or a structured unsupported/read error. |
| `getBatteryStatus` | `() => Promise<Result<string, WebError>>` | Retrieves device battery status as JSON or returns a structured API/read error. |
| `isLowPowerMode` | `() => boolean` | Reports the reduced-motion media preference as a hint; it does not detect battery or operating-system power mode. |
| `getCurrentPosition` | `() => Promise<Result<GeoPosition, WebError>>` | Retrieves the current geographic position or returns a structured browser error. |
| `watchPosition` | `(callback: (pos: GeoPosition) => void) => i32` | Continuously monitors the device geographic position. |
| `clearWatch` | `(watchId: i32) => void` | Cancels a geographic location watch action. |
| `isGeolocationSupported` | `() => boolean` | Checks whether device geolocation positioning sensors are available. |
| `calculateGeoDistance` | `(lat1: f64, lon1: f64, lat2: f64, lon2: f64) => f64` | Calculates geodesic distance between two coordinates in meters using the Haversine formula. |
| `getDeviceHeading` | `() => f64` | Returns the latest magnetic compass heading in degrees from 0.0 to 360.0. When called under an active owner, it shares one orientation listener and releases it when the last owner is disposed; outside an owner it returns the current snapshot without subscribing. |
| `deviceOrientation` | `(callback: (alpha: f64, beta: f64, gamma: f64) => void) => () => void` | Listens to device orientation changes with automatic disposal. |
| `deviceMotion` | `(callback: (accelX: f64, accelY: f64, accelZ: f64) => void) => () => void` | Listens to device motion telemetry with automatic disposal. |
| `vibrate` | `(durationMs: i32) => boolean` | Pulses the vibration hardware on the device if supported. |
| `vibrateDevicePattern` | `(patternCsv: string) => boolean` | Triggers complex multi-pulse vibration pattern on supported mobile devices. |
| `requestFullscreen` | `() => Promise<Result<void, WebError>>` | Requests fullscreen mode and reports unsupported API, insecure context, cancellation, or browser failures. |
| `exitFullscreen` | `() => Promise<Result<void, WebError>>` | Exits fullscreen mode and reports unsupported API or browser failures. |
| `isFullscreen` | `() => boolean` | Returns true if the document is currently in fullscreen mode. |
| `requestPointerLock` | `(selector: string) => Promise<Result<boolean, WebError>>` | Requests pointer capture lock for mouse interaction; unsupported APIs, invalid selectors, missing elements, or denied user activation return structured errors. |
| `exitPointerLock` | `() => void` | Releases active pointer capture lock. |
| `isPointerLocked` | `() => boolean` | Checks whether pointer lock is currently active on any element. |
| `createPointerLock` | `(selector: string, onMove: (dx: f64, dy: f64) => void) => () => void` | Locks pointer cursor within target element for high-precision 3D and canvas movements. |
| `isPointerLockActive` | `() => boolean` | Checks whether mouse pointer lock is currently active on any document element. |
| `getGamepadCount` | `() => i32` | Returns count of currently connected hardware gamepads. |
| `createGamepad` | `(gamepadIndex?: i32) => () => string` | Polls connected hardware gamepad axis positions and button press states as JSON. |
| `requestWakeLock` | `() => Promise<Result<boolean, WebError>>` | Requests a screen wake lock and reports unsupported, insecure-context, denied, or aborted requests. |
| `releaseWakeLock` | `() => Promise<Result<void, WebError>>` | Releases an active screen wake lock and reports release failures. |
| `keepScreenAwake` | `(enable: boolean) => Promise<Result<boolean, WebError>>` | Requests or releases Screen Wake Lock; unsupported APIs, insecure contexts, and request or release failures return structured errors. |
| `isScreenWakeLockSupported` | `() => boolean` | Checks whether Screen Wake Lock API is supported by host operating system and browser. |
| `queryPermission` | `(name: string) => Promise<Result<string, WebError>>` | Queries a browser permission and distinguishes a permission state from unsupported APIs and query failures. |
| `requestNotificationPermission` | `() => Promise<Result<string, WebError>>` | Requests permission from the user to display system notifications and reports browser failures with stable error codes. |
| `showNotification` | `(title: string, body: string) => void` | Displays a native operating system notification. |
| `createSystemNotification` | `(title: string, body?: string, iconUrl?: string) => Promise<Result<boolean, WebError>>` | Displays a desktop notification; denied permission, unsupported APIs, invalid titles, and browser failures return structured errors. |
| `isNotificationsSupported` | `() => boolean` | Checks whether desktop/mobile push notifications are supported. |
| `setAppBadge` | `(count: i32) => Promise<Result<void, WebError>>` | Sets the app icon badge or returns structured support, security, and browser errors. |
| `clearAppBadge` | `() => Promise<Result<void, WebError>>` | Clears the app icon badge or returns structured support, security, and browser errors. |
| `share` | `(title: string, text: string, url: string) => Promise<Result<void, WebError>>` | Invokes native sharing and returns structured unsupported, insecure-context, cancellation, permission, or browser errors. |
| `canShare` | `() => boolean` | Returns true if the device supports native content sharing. |
| `createWebShareTarget` | `(title: string, text?: string, url?: string) => Promise<Result<boolean, WebError>>` | Invokes the native share sheet; unsupported APIs, user cancellation, and browser failures return structured errors. |
| `isWebShareSupported` | `() => boolean` | Checks whether native Web Share API is available in the current browsing environment. |
| `registerServiceWorker` | `(scriptUrl: string) => Promise<Result<void, WebError>>` | Registers a Service Worker script or returns a structured browser error; offline request handling depends on the worker implementation. |
| `unregisterServiceWorker` | `() => Promise<Result<boolean, WebError>>` | Unregisters the active Service Worker registration and reports lookup or unregister failures. |
| `isServiceWorkerSupported` | `() => boolean` | Checks whether background Service Workers and PWA capabilities are available. |
| `isWebGlSupported` | `() => boolean` | Checks whether the browser environment supports hardware WebGL rendering. |
| `isWebGpuSupported` | `() => boolean` | Checks whether the browser engine supports next-generation WebGPU graphics. |
| `isWasmSupported` | `() => boolean` | Checks whether WebAssembly execution is natively supported by the runtime. |
| `isWebAudioSupported` | `() => boolean` | Checks whether the Web Audio API context is supported. |
| `isPictureInPictureSupported` | `() => boolean` | Checks whether Picture-in-Picture video mode is enabled by the browser. |
| `isPictureInPictureActive` | `() => boolean` | Checks whether any video element is currently playing in Picture-in-Picture. |
| `createEyeDropperPicker` | `() => Promise<Result<string, WebError>>` | Opens the browser EyeDropper tool and returns a color or a structured support, context, cancellation, or operation error. |
| `isEyeDropperAvailable` | `() => boolean` | Checks whether EyeDropper screen color sampling API is natively supported. |

Browser metadata helpers report values from the available browser APIs. When an API is absent, unknown screen dimensions, memory, processor count, and network measurements use zero; network type uses `unknown`; user agent and language use an empty string; and preferred languages use an empty list. Connectivity and document visibility/focus return `false`. `isLowPowerMode` currently reflects the reduced-motion media preference as a hint and does not detect battery or operating-system power mode. `isWasmSupported` checks the JavaScript runtime's WebAssembly support.

## Structured Browser Operation Results

`getCurrentPosition`, `getBattery`, `requestWakeLock`, `releaseWakeLock`, `registerServiceWorker`, and `unregisterServiceWorker` resolve to `Ok(value)` on success and `Err(WebError)` on failure; recoverable failures do not reject these Promises. `WebError.code` is stable for program logic: geolocation uses `ERR_WEB_GEOLOCATION_UNSUPPORTED`, `ERR_WEB_GEOLOCATION_SECURE_CONTEXT`, `ERR_WEB_GEOLOCATION_PERMISSION_DENIED`, `ERR_WEB_GEOLOCATION_TIMEOUT`, and `ERR_WEB_GEOLOCATION_FAILED`; battery uses `ERR_WEB_BATTERY_UNSUPPORTED` and `ERR_WEB_BATTERY_READ_FAILED`; wake locks use `ERR_WEB_WAKE_LOCK_UNSUPPORTED`, `ERR_WEB_WAKE_LOCK_SECURE_CONTEXT`, `ERR_WEB_WAKE_LOCK_REQUEST_FAILED`, `ERR_WEB_WAKE_LOCK_ABORTED`, and `ERR_WEB_WAKE_LOCK_RELEASE_FAILED`; Service Workers use `ERR_WEB_SERVICE_WORKER_UNSUPPORTED`, `ERR_WEB_SERVICE_WORKER_SECURE_CONTEXT`, `ERR_WEB_SERVICE_WORKER_REGISTER_FAILED`, and `ERR_WEB_SERVICE_WORKER_UNREGISTER_FAILED`. The legacy `getBatteryStatus` helper also returns `Result<string, WebError>`; its successful JSON string uses the same battery error codes. Fullscreen uses `ERR_WEB_FULLSCREEN_UNSUPPORTED`, `ERR_WEB_FULLSCREEN_SECURE_CONTEXT`, `ERR_WEB_FULLSCREEN_ABORTED`, `ERR_WEB_FULLSCREEN_REQUEST_FAILED`, and `ERR_WEB_FULLSCREEN_EXIT_FAILED`. Sharing uses `ERR_WEB_SHARE_UNSUPPORTED`, `ERR_WEB_SHARE_SECURE_CONTEXT`, `ERR_WEB_SHARE_ABORTED`, `ERR_WEB_SHARE_PERMISSION_DENIED`, and `ERR_WEB_SHARE_FAILED`; app badges use `ERR_WEB_BADGE_UNSUPPORTED`, `ERR_WEB_BADGE_SECURE_CONTEXT`, `ERR_WEB_BADGE_SET_FAILED`, and `ERR_WEB_BADGE_CLEAR_FAILED`. Cache Storage uses `ERR_WEB_CACHE_UNSUPPORTED`, `ERR_WEB_CACHE_SECURE_CONTEXT`, `ERR_WEB_CACHE_PUT_FAILED`, `ERR_WEB_CACHE_MATCH_FAILED`, and `ERR_WEB_CACHE_DELETE_FAILED`. EyeDropper uses `ERR_WEB_EYEDROPPER_UNSUPPORTED`, `ERR_WEB_EYEDROPPER_SECURE_CONTEXT`, `ERR_WEB_EYEDROPPER_ABORTED`, and `ERR_WEB_EYEDROPPER_FAILED`; screenshot capture uses `ERR_WEB_SCREENSHOT_UNSUPPORTED`, `ERR_WEB_SCREENSHOT_INVALID_SELECTOR`, `ERR_WEB_SCREENSHOT_TARGET_NOT_FOUND`, `ERR_WEB_SCREENSHOT_CANVAS_UNAVAILABLE`, `ERR_WEB_SCREENSHOT_DIMENSIONS_INVALID`, and `ERR_WEB_SCREENSHOT_RENDER_FAILED`. IndexedDB helpers use `ERR_WEB_INDEXEDDB_UNSUPPORTED`, `ERR_WEB_INDEXEDDB_OPEN_FAILED`, and `ERR_WEB_INDEXEDDB_TRANSACTION_FAILED`; cache misses still resolve successfully with an empty string, and transaction/open failures never masquerade as empty data or a successful write.

## Browser API Requirements

Browser capabilities have different security and permission gates. Trigger APIs that require transient activation directly from a user event, and handle denial or missing support in the application.

| Browser capability | Requirements |
|--------------------|--------------|
| [Geolocation](https://developer.mozilla.org/en-US/docs/Web/API/Geolocation_API) | Secure context and user permission; no transient user activation is required by the API. |
| [Camera and microphone](https://developer.mozilla.org/en-US/docs/Web/API/MediaDevices/getUserMedia) | Secure context and explicit user permission; browser and Permissions Policy may deny access. |
| [Screen capture](https://developer.mozilla.org/en-US/docs/Web/API/MediaDevices/getDisplayMedia) | Secure context, transient user activation, and a fresh user choice for each capture request. |
| [Clipboard write](https://developer.mozilla.org/en-US/docs/Web/API/Clipboard/writeText) | Secure context; browsers may require transient activation or clipboard permission. |
| [Notifications](https://developer.mozilla.org/en-US/docs/Web/API/Notifications_API) | Secure context and user permission; request permission from a user gesture. |
| [Web Share](https://developer.mozilla.org/en-US/docs/Web/API/Web_Share_API) | Secure context, transient user activation, and permission under the `web-share` Permissions Policy; support varies by browser and device. |
| [Fullscreen](https://developer.mozilla.org/en-US/docs/Web/API/Element/requestFullscreen) | Secure context, transient user activation, and permission under the `fullscreen` Permissions Policy. |

`requestNotificationPermission` and `queryPermission` use the same `Promise<Result<string, WebError>>` contract. A resolved permission state such as `"denied"` is an `Ok` value; `Err` represents an unavailable API, insecure context, invalid permission name, rejected request, or failed query. Request notification permission from a user gesture. The codes are `ERR_WEB_NOTIFICATION_UNSUPPORTED`, `ERR_WEB_NOTIFICATION_SECURE_CONTEXT`, `ERR_WEB_NOTIFICATION_PERMISSION_DENIED`, `ERR_WEB_NOTIFICATION_REQUEST_FAILED`, `ERR_WEB_PERMISSION_QUERY_UNSUPPORTED`, `ERR_WEB_PERMISSION_SECURE_CONTEXT`, `ERR_WEB_PERMISSION_INVALID_NAME`, `ERR_WEB_PERMISSION_NAME_UNSUPPORTED`, and `ERR_WEB_PERMISSION_QUERY_FAILED`.

The browser integration harness was run with Google Chrome 157.0.8103.78 and validates signal-driven DOM updates, route chunks, prefetch, retry, and the development inspector. It does not grant or exercise device permissions, clipboard access, notifications, sharing, or fullscreen; those capabilities and other browser versions are not covered by that result. Check the linked platform documentation and test the target browser and device before relying on them.
