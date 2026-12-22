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
| [`VNode`](./types/vnode.md) | Opaque JSX node type; component return types are inferred. |
| [`Signal`](./types/signal.md) | Generic reactive value type returned by `signal`. |
| [`RouteProps`](./types/routeprops.md) | Path, rendered view, and route parameter data. |
| [`LocationInfo`](./types/locationinfo.md) | Current path, query, and fragment returned by `location`. |
| [`LinkProps`](./types/linkprops.md) | Destination and click behavior for `Link`. |
| [`NavLinkProps`](./types/navlinkprops.md) | Destination and active class for `NavLink`. |
| [`EventTarget`](./types/eventtarget.md) | An element of the page, as events and `queryElement` deliver it. |
| [`FormEvent`](./types/formevent.md) | Target and control methods for form events. |
| [`MouseEvent`](./types/mouseevent.md) | Pointer coordinates and control methods for mouse events. |
| [`PointerEvent`](./types/pointerevent.md) | A mouse event that also says which pointer it came from. |
| [`KeyboardEvent`](./types/keyboardevent.md) | Key identity and control methods for keyboard events. |
| [`DragEvent`](./types/dragevent.md) | Drag pointer coordinates, transferred data, and control methods. |
| [`DataTransfer`](./types/datatransfer.md) | Data carried by a drag operation. |
| [`WebFile`](./types/webfile.md) | A file the visitor chose or dropped on the page. |
| [`WebDate`](./types/webdate.md) | A moment in the time zone of the visitor. |
| [`TouchEvent`](./types/touchevent.md) | Number of active touch points. |
| [`FocusEvent`](./types/focusevent.md) | Whether the target has focus, and where the focus came from or went to. |
| [`ShowProps`](./types/showprops.md) | Condition and fallback content for `<Show>`. |
| [`ForProps`](./types/forprops.md) | Items and fallback content for `<For>`. |
| [`SwitchProps`](./types/switchprops.md) | Fallback content for `<Switch>`. |
| [`MatchProps`](./types/matchprops.md) | Condition for a `<Match>` branch. |
| [`ErrorBoundaryProps`](./types/errorboundaryprops.md) | Fallback UI or recovery callback for `<ErrorBoundary>`. |
| [`WebError`](./types/weberror.md) | Stable error code and readable message from web runtime failures. |
| [`SafeHtml`](./types/safehtml.md) | Opaque value produced by `sanitizeHtml` or `escapeHtmlToSafeHtml` for the `unsafeRawHtml` boundary. |
| [`SuspenseProps`](./types/suspenseprops.md) | Fallback content for pending asynchronous resources. |
| [`Resource`](./types/resource.md) | Asynchronous reactive data with loading and error state. |
| [`TaskHandle`](./types/taskhandle.md) | Reactive state and controls for an asynchronous task. |
| [`PortalProps`](./types/portalprops.md) | Target element or selector for `<Portal>`. |
| [`DynamicProps`](./types/dynamicprops.md) | Component or tag selected by `<Dynamic>`. |
| [`GeoPosition`](./types/geoposition.md) | Latitude, longitude, and accuracy from geolocation. |
| [`BatteryInfo`](./types/batteryinfo.md) | Battery charge and charging-time information. |
| [`ScreenInfo`](./types/screeninfo.md) | Display dimensions and color depth. |
| [`NetworkInfo`](./types/networkinfo.md) | Effective connection type, bandwidth, latency, and data-saver state. |
| [`StorageEstimate`](./types/storageestimate.md) | Origin storage quota and current usage. |
| [`DomRect`](./types/domrect.md) | Element bounds relative to the viewport. |
| [`VirtualForProps`](./types/virtualforprops.md) | Fixed-height window, stable key, and optional container settings for `<VirtualFor>`. |
| [`VirtualWindow`](./types/virtualwindow.md) | Visible item range and layout offsets for virtualization. |

