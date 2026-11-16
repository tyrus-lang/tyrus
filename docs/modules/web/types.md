---
title: tyrus:web types
description: Types and error representations exported by tyrus:web.
---

# tyrus:web types

::: tip Types must be imported by name
Like other native modules in Tyrus, an exported interface must be imported by name when you write it in a type annotation. JSX component return types are inferred, so you do not need to import `VNode` just to annotate a component.
:::

## Type Index

| Type | Description |
|------|-------------|
| [`VNode`](#vnode) | Opaque JSX node type; component return types are inferred. |
| [`Signal`](#signal) | Generic reactive value type returned by `signal`. |
| [`RouteProps`](#routeprops) | Path, rendered view, and route parameter data. |
| [`LinkProps`](#linkprops) | Destination and click behavior for `Link`. |
| [`NavLinkProps`](#navlinkprops) | Destination and active class for `NavLink`. |
| [`EventTarget`](#eventtarget) | Common value and checked state exposed by web events. |
| [`FormEvent`](#formevent) | Target and control methods for form events. |
| [`MouseEvent`](#mouseevent) | Pointer coordinates and control methods for mouse events. |
| [`KeyboardEvent`](#keyboardevent) | Key identity and control methods for keyboard events. |
| [`DragEvent`](#dragevent) | Drag pointer coordinates. |
| [`TouchEvent`](#touchevent) | Number of active touch points. |
| [`FocusEvent`](#focusevent) | Whether the target currently has focus. |
| [`ShowProps`](#showprops) | Condition and fallback content for `<Show>`. |
| [`For`](#for) | Items and fallback content for `<For>`. |
| [`SwitchProps`](#switchprops) | Fallback content for `<Switch>`. |
| [`MatchProps`](#matchprops) | Condition for a `<Match>` branch. |
| [`ErrorBoundaryProps`](#errorboundaryprops) | Fallback UI or recovery callback for `<ErrorBoundary>`. |
| [`WebError`](#weberror) | Stable error code and readable message from web runtime failures. |
| [`SuspenseProps`](#suspenseprops) | Fallback content for pending asynchronous resources. |
| [`Resource`](#resource) | Asynchronous reactive data with loading and error state. |
| [`PortalProps`](#portalprops) | Target element or selector for `<Portal>`. |
| [`DynamicProps`](#dynamicprops) | Component or tag selected by `<Dynamic>`. |
| [`GeoPosition`](#geoposition) | Latitude, longitude, and accuracy from geolocation. |
| [`BatteryInfo`](#batteryinfo) | Battery charge and charging-time information. |
| [`ScreenInfo`](#screeninfo) | Display dimensions and color depth. |
| [`NetworkInfo`](#networkinfo) | Effective connection type, bandwidth, latency, and data-saver state. |
| [`StorageEstimate`](#storageestimate) | Origin storage quota and current usage. |
| [`DomRect`](#domrect) | Element bounds relative to the viewport. |
| [`VirtualForProps`](#virtualforprops) | Fixed-height window, stable key, and optional container settings for `<VirtualFor>`. |
| [`VirtualWindow`](#virtualwindow) | Visible item range and layout offsets for virtualization. |

## VNode

`VNode` represents an opaque virtual DOM element, fragment, or component return value. See the dedicated [`VNode`](./vnode.md) documentation for details on its lifecycle and template integration.



<!-- @include: ../../.fragments/modules/web/types/vnode.md -->
## Signal

`Signal<T>` is the reactive getter type returned by `signal`. Calling it reads the current value and subscribes the active reactive computation.



<!-- @include: ../../.fragments/modules/web/types/signal.md -->
## RouteProps

Properties passed to [`Route`](./route.md) and received by route page components:

| Field | Type | Description |
|-------|------|-------------|
| `path` | `string` | The URL pattern to match. |
| `component` | `unknown?` | Optional component function to render. |
| `element` | `unknown?` | Optional JSX element to render. |
| `params` | `unknown?` | Dynamic parameters extracted from the URL. |



<!-- @include: ../../.fragments/modules/web/types/routeprops.md -->
## LinkProps

Properties accepted by [`Link`](./link.md):

| Field | Type | Description |
|-------|------|-------------|
| `to` | `string` | Target destination path. |
| `class` | `string?` | Optional CSS class name. |
| `className` | `string?` | Alias for `class`. |
| `target` | `string?` | Native anchor target. |
| `rel` | `string?` | Native relationship attribute. |
| `download` | `(string | bool)?` | Native download attribute. |
| `id` | `string?` | Native anchor identifier. |
| `title` | `string?` | Native anchor title. |
| `aria-label` | `string?` | Accessible name for the anchor. |
| `onClick` | `unknown?` | Optional click event handler. |



<!-- @include: ../../.fragments/modules/web/types/linkprops.md -->
## NavLinkProps

Properties accepted by [`NavLink`](./link.md):

| Field | Type | Description |
|-------|------|-------------|
| `to` | `string` | Target destination path. |
| `class` | `string?` | Base CSS class name. |
| `className` | `string?` | Alias for `class`. |
| `activeClass` | `string?` | Class name applied when the route is active (defaults to `"active"`). |
| `exact` | `bool?` | Require an exact route match. |
| `target` | `string?` | Native anchor target. |
| `rel` | `string?` | Native relationship attribute. |
| `download` | `(string | bool)?` | Native download attribute. |
| `id` | `string?` | Native anchor identifier. |
| `title` | `string?` | Native anchor title. |
| `aria-label` | `string?` | Accessible name for the anchor. |
| `aria-current` | `string?` | Active state value; defaults to `"page"`. |
| `onClick` | `unknown?` | Optional click event handler. |



<!-- @include: ../../.fragments/modules/web/types/navlinkprops.md -->
## EventTarget

Target object delivering input data in DOM form events:

| Field | Type | Description |
|-------|------|-------------|
| `value` | `string` | Current text or numeric value entered in the target element. |
| `checked` | `boolean?` | Checked status for checkboxes and radio inputs. |
| `name` | `string?` | Form control name attribute. |



<!-- @include: ../../.fragments/modules/web/types/eventtarget.md -->
## FormEvent

Synthetic form event passed to `onInput`, `onChange`, and other DOM event handlers:

| Field | Type | Description |
|-------|------|-------------|
| `target` | `EventTarget` | The DOM element receiving user interaction. |
| `preventDefault` | `(() => void)?` | Cancels default browser submission or action when provided. |
| `stopPropagation` | `(() => void)?` | Prevents bubbling of the event up the DOM tree. |



<!-- @include: ../../.fragments/modules/web/types/formevent.md -->
## MouseEvent

Synthetic mouse event passed to `onClick`, `onMouseDown`, and other mouse handlers:

| Field | Type | Description |
|-------|------|-------------|
| `target` | `EventTarget` | The DOM element receiving the mouse event. |
| `clientX` | `i32` | Horizontal coordinate within the client viewport. |
| `clientY` | `i32` | Vertical coordinate within the client viewport. |
| `preventDefault` | `(() => void)?` | Cancels default browser action when provided. |
| `stopPropagation` | `(() => void)?` | Prevents bubbling of the event up the DOM tree. |



<!-- @include: ../../.fragments/modules/web/types/mouseevent.md -->
## KeyboardEvent

Synthetic keyboard event passed to `onKeyDown`, `onKeyUp`, and `onKeyPress`:

| Field | Type | Description |
|-------|------|-------------|
| `target` | `EventTarget` | The DOM element receiving keyboard focus. |
| `key` | `string` | The value of the key pressed (such as `"Enter"`, `"Escape"`). |
| `code` | `string` | Physical key code identifier. |
| `preventDefault` | `(() => void)?` | Cancels default browser action when provided. |
| `stopPropagation` | `(() => void)?` | Prevents bubbling of the event up the DOM tree. |




<!-- @include: ../../.fragments/modules/web/types/keyboardevent.md -->
## DragEvent

Simplified drag event data exposed by Tyrus web event handlers:

| Field | Type | Description |
|-------|------|-------------|
| `clientX` | `i32` | Horizontal pointer coordinate in the viewport. |
| `clientY` | `i32` | Vertical pointer coordinate in the viewport. |



<!-- @include: ../../.fragments/modules/web/types/dragevent.md -->
## TouchEvent

Simplified touch event data exposed by Tyrus web event handlers:

| Field | Type | Description |
|-------|------|-------------|
| `touchesCount` | `i32` | Number of active touch points. |



<!-- @include: ../../.fragments/modules/web/types/touchevent.md -->
## FocusEvent

Simplified focus event data exposed by Tyrus web event handlers:

| Field | Type | Description |
|-------|------|-------------|
| `isFocused` | `boolean` | Whether the target currently has focus. |



<!-- @include: ../../.fragments/modules/web/types/focusevent.md -->
## ShowProps

Properties accepted by the conditional rendering component `<Show>`:

| Field | Type | Description |
|-------|------|-------------|
| `when` | `boolean` | Boolean condition controlling whether children are rendered. |
| `fallback` | `unknown?` | Optional node or component rendered when `when` evaluates to false. |



<!-- @include: ../../.fragments/modules/web/types/show.md -->
## For

Properties accepted by the fine-grained list rendering component `<For>`:

| Field | Type | Description |
|-------|------|-------------|
| `each` | `unknown` | An array or reactive accessor returning an array of items to iterate over. |
| `fallback` | `unknown?` | Optional node or component rendered when the collection is empty. |
| `keyBy` | `string?` | Own item property containing a unique string or finite numeric key. |

When `keyBy` is omitted, `<For>` uses the item position as its key. Provide `keyBy` for object lists that can be reordered or filtered. Keys must be unique and present on every item; invalid or duplicate keys are reported to the console and the previous rendered list remains in place. Reused item slots move with their keys. When a keyed row's root is the same function component and its child list is unchanged, reordering or replacing its item updates props, including `index`, while preserving its owner, local signals, and DOM nodes. Other root shapes are rerendered and their old scope is disposed; recursive VNode reconciliation for every shape remains pending.



<!-- @include: ../../.fragments/modules/web/types/for.md -->
## SwitchProps

Properties accepted by the exclusive conditional container component `<Switch>`:

| Field | Type | Description |
|-------|------|-------------|
| `fallback` | `unknown?` | Optional node or component rendered when none of the child `<Match>` conditions match. |



<!-- @include: ../../.fragments/modules/web/types/switch.md -->
## MatchProps

Properties accepted by the condition branch component `<Match>` inside `<Switch>`:

| Field | Type | Description |
|-------|------|-------------|
| `when` | `boolean` | Boolean condition controlling whether this branch renders. |



<!-- @include: ../../.fragments/modules/web/types/match.md -->
## ErrorBoundaryProps

Properties accepted by the runtime error containment component [`<ErrorBoundary>`](./error-boundary.md):

| Field | Type | Description |
|-------|------|-------------|
| `fallback` | `unknown?` | Optional node or recovery callback `(err: WebError, reset: () => void) => VNode` rendered when children throw an error. |



<!-- @include: ../../.fragments/modules/web/types/errorboundary.md -->
## WebError

`WebError` represents a browser runtime failure, including DOM mounting, signal dispatch, and HTTP JSON requests made with `fetchJson` or `postJson`.

| Field | Type | Description |
|-------|------|-------------|
| `code` | `string` | Stable error identifier (such as `ERR_WEB_MOUNT_TARGET_NOT_FOUND`). |
| `message` | `string` | Human-readable explanation of the failure. |

The JSON fetch helpers return these errors inside `Result`, not as rejected promises. Stable request codes include `ERR_WEB_FETCH_REQUEST`, `ERR_WEB_FETCH_HTTP`, `ERR_WEB_FETCH_ABORTED`, `ERR_WEB_FETCH_JSON`, `ERR_WEB_POST_REQUEST`, `ERR_WEB_POST_HTTP`, `ERR_WEB_POST_ABORTED`, `ERR_WEB_POST_SERIALIZE`, and `ERR_WEB_POST_JSON`.



<!-- @include: ../../.fragments/modules/web/types/weberror.md -->
## SuspenseProps

Properties accepted by the asynchronous coordination container component [`<Suspense>`](./suspense.md):

| Field | Type | Description |
|-------|------|-------------|
| `fallback` | `unknown?` | Optional node or component rendered while child resources are pending. |



<!-- @include: ../../.fragments/modules/web/types/suspense.md -->
## Resource

`Resource<T>` represents an asynchronous reactive resource managed by `resource()`. Its callable accessor exposes the reactive `loading`, `error`, and `status` properties; `status` is `"pending"`, `"success"`, or `"error"` based on Promise settlement. A fulfilled `Promise<Result<T, E>>` has status `"success"` even when its value is `Err`; inspect that `Result` separately. During refetch, the previous data remains readable while status is `"pending"`; after a rejected refetch it remains readable with status `"error"` and the latest rejection. Its fetcher receives an opaque `unknown` value that can be passed as an abort signal. `refetch` aborts the previous request when possible. Calling `mutate(value)` aborts the active request, stores `value`, clears the error, sets `loading` to false and `status` to `"success"`; results from the canceled request are ignored. After the owning scope is disposed, `mutate` is a no-op.

| Member | Type | Description |
|--------|------|-------------|
| `()` | `() => T` | Reads the latest resource value reactively. |
| `loading` | `boolean` | Whether the current request is pending. |
| `error` | `unknown?` | The latest rejected request error, if any. |
| `status` | `string` | `"pending"`, `"success"`, or `"error"` for the current request. |
| `refetch` | `() => void` | Starts a new request and aborts the previous one when possible. |
| `mutate` | `(value: T) => void` | Commits a local value as successful data and cancels the active request when possible. |

Overlapping requests use latest-request-wins semantics, and results that settle after the owning reactive scope is disposed are ignored. Disposing the owner sends an abort signal when `AbortController` is available; a fetcher or network operation that ignores the signal may continue, but its result cannot update the disposed resource.



<!-- @include: ../../.fragments/modules/web/types/resource.md -->
## PortalProps

Properties accepted by the overlay container component [`<Portal>`](./portal.md):

| Field | Type | Description |
|-------|------|-------------|
| `mount` | `unknown?` | Optional target DOM element or CSS selector where children will be mounted (defaults to `document.body`). |



<!-- @include: ../../.fragments/modules/web/types/portal.md -->
## DynamicProps

Properties accepted by the dynamic rendering component [`<Dynamic>`](./dynamic.md):

| Field | Type | Description |
|-------|------|-------------|
| `component` | `unknown` | Component function, tag name string, or reactive signal determining the element to render. |



<!-- @include: ../../.fragments/modules/web/types/dynamic.md -->
## GeoPosition

Represents the geographical position coordinates and accuracy of the client device returned by `getCurrentPosition`:

| Field | Type | Description |
|-------|------|-------------|
| `latitude` | `f64` | Latitude coordinate in decimal degrees. |
| `longitude` | `f64` | Longitude coordinate in decimal degrees. |
| `accuracy` | `f64` | Accuracy level of the coordinates measured in meters. |



<!-- @include: ../../.fragments/modules/web/types/geoposition.md -->
## BatteryInfo

Represents device battery telemetry and charging status returned by `getBattery`:

| Field | Type | Description |
|-------|------|-------------|
| `level` | `f64` | Current battery level between `0.0` (empty) and `1.0` (full). |
| `charging` | `boolean` | True if the device battery is currently charging. |
| `chargingTime` | `f64` | Estimated time remaining until full charge in seconds. |



<!-- @include: ../../.fragments/modules/web/types/batteryinfo.md -->
## ScreenInfo

Represents display physical dimensions and pixel metrics returned by `getScreenInfo`:

| Field | Type | Description |
|-------|------|-------------|
| `width` | `i32` | Total screen display width in pixels. |
| `height` | `i32` | Total screen display height in pixels. |
| `availWidth` | `i32` | Available screen width excluding system taskbars in pixels. |
| `availHeight` | `i32` | Available screen height excluding system taskbars in pixels. |
| `colorDepth` | `i32` | Bit depth of the color palette of the screen. |



<!-- @include: ../../.fragments/modules/web/types/screeninfo.md -->
## NetworkInfo

Represents client connection telemetry returned by `getNetworkInfo`:

| Field | Type | Description |
|-------|------|-------------|
| `effectiveType` | `string` | Effective network type (e.g., `"4g"`, `"3g"`). |
| `downlink` | `f64` | Estimated download bandwidth in megabits per second. |
| `rtt` | `i32` | Estimated round-trip latency time in milliseconds. |
| `saveData` | `boolean` | True if the user enabled the data-saver reduction mode. |



<!-- @include: ../../.fragments/modules/web/types/networkinfo.md -->
## StorageEstimate

Represents client quota and usage metrics returned by `getStorageEstimate`:

| Field | Type | Description |
|-------|------|-------------|
| `quota` | `f64` | Total storage quota allocated to this site in bytes. |
| `usage` | `f64` | Current storage space consumed by client databases and caches in bytes. |



<!-- @include: ../../.fragments/modules/web/types/storageestimate.md -->
## DomRect

Represents element bounding rectangle coordinates and dimensions returned by `getElementRect`:

| Field | Type | Description |
|-------|------|-------------|
| `x` | `f64` | Horizontal position of the element origin relative to the viewport. |
| `y` | `f64` | Vertical position of the element origin relative to the viewport. |
| `width` | `f64` | Total layout width of the element in pixels. |
| `height` | `f64` | Total layout height of the element in pixels. |
| `top` | `f64` | Top edge coordinate relative to the viewport. |
| `right` | `f64` | Right edge coordinate relative to the viewport. |
| `bottom` | `f64` | Bottom edge coordinate relative to the viewport. |
| `left` | `f64` | Left edge coordinate relative to the viewport. |



<!-- @include: ../../.fragments/modules/web/types/domrect.md -->
## VirtualForProps

Properties accepted by the fixed-height list virtualization component `<VirtualFor>`:

| Field | Type | Description |
|-------|------|-------------|
| `each` | `unknown` | An array or reactive accessor returning the collection. |
| `itemHeight` | `i32` | Positive fixed row height in pixels. |
| `height` | `i32` | Positive scroll viewport height in pixels. |
| `keyBy` | `string` | Own item property containing a unique string or finite numeric key. |
| `overscan` | `i32?` | Integer from 0 to 1000; extra rows rendered before and after the visible range, defaulting to 3. |
| `fallback` | `unknown?` | Optional content rendered when the collection is empty. |
| `className` | `string?` | Class applied to the scroll container. |
| `aria-label` | `string?` | Accessible label applied to the scroll container. |

The render callback receives `(item, originalIndex)`. Rows must keep the declared height; variable-height rows are not measured by this component.



<!-- @include: ../../.fragments/modules/web/types/virtualforprops.md -->

## VirtualWindow

Represents calculated virtualization slice metrics returned by `calculateVirtualWindow`:

| Field | Type | Description |
|-------|------|-------------|
| `startIndex` | `i32` | Zero-based index of the first item to render in the virtual window. |
| `endIndex` | `i32` | Exclusive upper bound index of items to render in the virtual window. |
| `offsetY` | `i32` | Vertical top translation offset in pixels for spacer positioning. |
| `totalHeight` | `i32` | Total computed height in pixels of all items combined. |



<!-- @include: ../../.fragments/modules/web/types/virtualwindow.md -->
