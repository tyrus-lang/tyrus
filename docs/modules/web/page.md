---
title: Page, History and Scrolling
description: Change the title and metadata, move through history, read the URL, and follow the window size and scroll position in tyrus:web.
---

# Page, History and Scrolling

These functions act on the page as a whole: its title and metadata, the browser history, the URL, the visibility of the tab, and the size and scroll position of the window.

## Functions

| Function | Signature | Description |
|----------|-----------|-------------|
| `setTitle` | `(title: string) => void` | Updates the browser document title (`document.title`). |
| `setMeta` | `(name: string, content: string) => void` | Sets or updates a `<meta>` element in the document `<head>`. |
| `setDocumentFavicon` | `(url: string) => void` | Updates or creates the document icon link in the page head. |
| `createDynamicFavicon` | `(emojiOrUrl: string) => void` | Dynamically updates document favicon link with image URL or rendered canvas emoji. |
| `historyBack` | `() => void` | Navigates back one step in the browser session history. |
| `historyForward` | `() => void` | Navigates forward one step in the browser session history. |
| `historyGo` | `(delta: i32) => void` | Moves relative steps in the browser session history. |
| `createHistoryState` | `(key: string, value: string) => void` | Updates or stores key-value pair directly in window history state. |
| `reloadPage` | `() => void` | Reloads the current document from the browser. |
| `printPage` | `() => void` | Opens the browser native print dialog. |
| `getReferrer` | `() => string` | Returns the URL of the document that linked to the current page. |
| `getSearchParam` | `(name: string) => string?` | Reads a URL query parameter from current location. |
| `setSearchParam` | `(name: string, value: string) => void` | Sets a URL query parameter without full page reload. |
| `getHash` | `() => string` | Returns the current URL fragment hash. |
| `setHash` | `(hash: string) => void` | Sets the current URL fragment hash. |
| `matchRoute` | `(pattern: string, path: string) => string?` | Matches a route template pattern against a path and returns parameters as JSON; malformed percent escapes return no match. |
| `isDocumentVisible` | `() => boolean` | Returns true if the page document is currently visible. |
| `isDocumentFocused` | `() => boolean` | Returns true if the document currently has window focus. |
| `onVisibilityChange` | `(callback: (visible: boolean) => void) => () => void` | Listens to page visibility state changes with cleanup. |
| `createPageVisibilityTracker` | `(onVisible: () => void, onHidden: () => void) => () => void` | Tracks page visibility changes firing callbacks when tab becomes visible or hidden. |
| `createPageLeave` | `(onLeave: () => void) => () => void` | Triggers callback when cursor moves outside upper document boundary. |
| `createBeforeUnloadPrompt` | `(message: string, isDirty: () => boolean) => () => void` | Intercepts window beforeunload prompting user confirmation when unsaved changes exist. |
| `isPrerender` | `() => boolean` | Checks whether document is currently executing in prerender mode. |
| `prefersColorScheme` | `() => string` | Returns `"dark"` or `"light"` matching the OS color scheme preference. |
| `prefersReducedMotion` | `() => boolean` | Returns true if the user requested reduced motion effects. |
| `createMediaQueryList` | `(query: string, onChange: (matches: boolean) => void) => () => void` | Listens to CSS media query matching state with immediate invocation and change teardown. |
| `windowSize` | `() => [() => i32, () => i32]` | Returns reactive getters for window innerWidth and innerHeight. |
| `windowScroll` | `() => [() => i32, () => i32]` | Returns reactive getters for window scrollX and scrollY. |
| `windowWidth` | `() => i32` | Returns the inner width of the browser window in pixels. |
| `windowHeight` | `() => i32` | Returns the inner height of the browser window in pixels. |
| `windowScrollX` | `() => i32` | Returns the current horizontal scroll coordinate of the window. |
| `windowScrollY` | `() => i32` | Returns the current vertical scroll coordinate of the window. |
| `getVisualViewportHeight` | `() => f64` | Returns accurate visual viewport height accounting for mobile on-screen keyboards. |
| `isVirtualKeyboardOpen` | `() => boolean` | Detects whether an on-screen mobile virtual keyboard is currently visible. |
| `scrollTo` | `(x: i32, y: i32) => void` | Scrolls the window to a particular set of coordinates. |
| `scrollBy` | `(x: i32, y: i32) => void` | Scrolls the document in the window by the given amount. |
| `scrollIntoView` | `(selector: string, smooth?: boolean) => void` | Scrolls the matched element into view. |
| `scrollIntoViewSmooth` | `(selector: string, block?: string) => void` | Smoothly scrolls viewport to align target element with top, center, or bottom position. |
| `scrollToElement` | `(selector: string, behavior?: string) => void` | Scrolls the viewport to bring matched element into view with smooth option. |
| `scrollToTop` | `() => void` | Smoothly scrolls the window to the very top (scrollY: 0). |
| `scrollToBottom` | `() => void` | Smoothly scrolls the window to the very bottom of the document body. |
| `createSmoothScrollTop` | `(smooth?: boolean) => void` | Scrolls window or main document smoothly or instantly to top offset position. |
| `createSmoothScrollBottom` | `(smooth?: boolean) => void` | Scrolls window or main document smoothly or instantly to bottom offset position. |
| `createScrollToOffset` | `(selector: string, top: i32, left?: i32, smooth?: boolean) => void` | Scrolls container or document to exact pixel coordinate with optional smooth animation. |
| `lockScroll` | `() => void` | Locks document body scrolling compensating for scrollbar width. |
| `unlockScroll` | `() => void` | Restores document body scrolling and original padding. |
| `getScrollbarWidth` | `() => f64` | Measures current system scrollbar width in pixels dynamically via off-screen element. |
| `createScrollProgress` | `(onProgress: (percent: f64) => void, selector?: string) => () => void` | Continuously calculates scroll progress percentage for reading indicators. |
| `createScrollSpy` | `(headingsSelector: string, onActive: (activeId: string) => void) => () => void` | Tracks page scroll position highlighting active navigation section heading identifier. |
| `createInfiniteScroll` | `(selector: string, onLoadMore: () => void, distance?: i32) => () => void` | Observes container scroll to trigger automated content pagination. |

## Reactive Window Dimensions

`windowSize()` and `windowScroll()` return pairs of reactive `i32` getters. They subscribe only when called inside a live component or `createRoot` owner. All active callers share one `resize` listener and one `scroll` listener, regardless of how many getters or owners are active; disposing an owner removes only its subscriptions, and the browser listener is removed after the last subscriber is disposed. Calls outside an owner return the current snapshot without installing global listeners. Fractional browser measurements are truncated to match the `i32` API.

```tyrus
import { windowScroll, windowSize } from "tyrus:web";

const ViewportInfo = () => {
    const [width, height] = windowSize();
    const [scrollX, scrollY] = windowScroll();

    return (
        <p>Viewport: {width()} x {height()}, scroll: {scrollX()}, {scrollY()}</p>
    );
};
```
