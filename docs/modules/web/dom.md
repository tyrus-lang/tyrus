---
title: DOM and Elements
description: Query elements, change classes, attributes and styles, observe size and visibility, and open dialogs in tyrus:web.
---

# DOM and Elements

These functions act on elements found by a CSS selector. Components usually render the page through JSX; use these helpers for work JSX does not express, such as measuring an element or observing it.

## Functions

| Function | Signature | Description |
|----------|-----------|-------------|
| `queryElement` | `(selector: string) => EventTarget?` | Finds the first element that matches, to measure it, scroll it, or use it as a drag image. Absent when nothing matches. |
| `addClass` | `(selector: string, className: string) => void` | Adds a CSS class name to the element matching the selector. |
| `removeClass` | `(selector: string, className: string) => void` | Removes a CSS class name from the element matching the selector. |
| `toggleClass` | `(selector: string, className: string) => boolean` | Toggles a CSS class on the element matching selector and returns presence. |
| `hasClass` | `(selector: string, className: string) => boolean` | Checks whether the element matching selector contains a given class name. |
| `createCssClassToggle` | `(selector: string, className: string, when: boolean) => void` | Conditionally toggles CSS class name on matching DOM element based on boolean condition. |
| `getElementText` | `(selector: string) => string` | Returns textContent of the first element matching selector. |
| `setElementText` | `(selector: string, text: string) => void` | Updates textContent of the first element matching selector. |
| `getElementValue` | `(selector: string) => string` | Reads current input or textarea value of the element matching selector. |
| `setElementValue` | `(selector: string, value: string) => void` | Updates current input or textarea value of the element matching selector. |
| `getElementAttribute` | `(selector: string, name: string) => string?` | Reads the attribute value of an element matching selector. |
| `setElementAttribute` | `(selector: string, name: string, value: string) => void` | Sets the attribute value of an element matching selector. |
| `removeElementAttribute` | `(selector: string, name: string) => void` | Removes the attribute from an element matching selector. |
| `hasElementAttribute` | `(selector: string, name: string) => boolean` | Checks whether an element matching selector has the given attribute. |
| `setElementStyle` | `(selector: string, property: string, value: string) => void` | Directly modifies inline CSS style property on the matched element. |
| `setElementStyles` | `(selector: string, stylesJson: string) => void` | Applies multiple CSS styles at once to the element via JSON dictionary. |
| `getElementStyle` | `(selector: string, property: string) => string` | Retrieves computed CSS style property value from the matched element. |
| `setCssVariable` | `(name: string, value: string) => void` | Sets a custom CSS property on the document root element. |
| `getCssVariable` | `(name: string) => string` | Reads the computed value of a custom CSS property. |
| `setDocumentCssVariable` | `(name: string, value: string, selector?: string) => void` | Sets CSS custom property value dynamically on root element or specified CSS selector. |
| `supportsCss` | `(property: string, value: string) => boolean` | Checks whether the browser supports a specific CSS property and value pair. |
| `supportsCssSelector` | `(selector: string) => boolean` | Validates whether browser CSS engine natively supports given CSS query selector. |
| `insertHtml` | `(selector: string, position: string, html: string) => void` | Inserts HTML markup adjacent to the element matching selector. |
| `removeElement` | `(selector: string) => void` | Removes the element matching selector from the DOM tree. |
| `getElementRect` | `(selector: string) => DomRect` | Computes element layout geometry coordinates and dimensions via getBoundingClientRect. |
| `measureElement` | `(selector: string) => string` | Returns bounding client rectangle dimensions as JSON string. |
| `measureText` | `(text: string, font: string) => f64` | Measures text width in pixels using canvas rendering context. |
| `getElementScroll` | `(selector: string) => string` | Returns container scroll positions as JSON string with x and y coordinates. |
| `setElementScroll` | `(selector: string, x: i32, y: i32, behavior?: string) => void` | Scrolls a specific container element to specified coordinates. |
| `focus` | `(selector: string) => void` | Focuses the first element matching the CSS selector. |
| `blur` | `(selector: string) => void` | Blurs the first element matching the CSS selector. |
| `getSelectionText` | `() => string` | Returns currently selected text in the document. |
| `clearSelection` | `() => void` | Clears active text selections in the window. |
| `createIntersectionObserver` | `(selector: string, callback: (isIntersecting: boolean) => void) => () => void` | Observes element visibility within the viewport. |
| `createIntersectionObserverRatio` | `(selector: string, onRatio: (ratio: f64) => void) => () => void` | Observes intersection ratio changes on element invoking callback with normalized float visibility. |
| `createResizeObserver` | `(selector: string, callback: (width: i32, height: i32) => void) => () => void` | Observes element bounding box dimensional changes. |
| `createMutationObserver` | `(selector: string, callback: () => void) => () => void` | Observes DOM tree mutations on elements matching selector and returns cleanup callback. |
| `createDomMutationWatcher` | `(selector: string, onMutation: (mutatedCount: i32) => void) => () => void` | Observes DOM child list and attribute mutations on element notifying mutation count. |
| `observeElementSize` | `(selector: string, onResize: (w: f64, h: f64) => void) => () => void` | Observes element dimension changes using the ResizeObserver API with automatic cleanup. |
| `observeElementVisibility` | `(selector: string, onVisibility: (visible: boolean) => void) => () => void` | Observes element viewport intersection changes using IntersectionObserver with teardown. |
| `inViewport` | `(selector: string) => () => boolean` | Returns a reactive signal indicating whether element is visible in viewport. |
| `createHighlightSearch` | `(selector: string, term: string, highlightClass?: string) => () => void` | Highlights matching text occurrences within DOM element with automatic teardown cleanup. |
| `createFontLoader` | `(fontFamily: string, fontUrl: string) => Promise<Result<boolean, WebError>>` | Dynamically loads and registers web font into document fonts collection asynchronously. |
| `isFontAvailable` | `(fontFamily: string) => boolean` | Checks whether specified font family is available and loaded in document font manager. |
| `showModalDialog` | `(selector: string) => void` | Opens a native HTML5 dialog element as a modal dialog with backdrop. |
| `closeModalDialog` | `(selector: string) => void` | Closes a native HTML5 dialog element. |
| `isModalDialogOpen` | `(selector: string) => boolean` | Checks whether a native HTML5 dialog element is currently open. |
| `animateElement` | `(selector: string, keyframesJson: string, optionsJson?: string) => () => void` | Runs hardware-accelerated element animations with cancellation handle. |
| `createKeyframeAnimation` | `(selector: string, keyframesJson: string, optionsJson?: string) => (cmd: string) => void` | Web Animations API (WAAPI) playback controller with play, pause, reverse, and cancel. |
| `captureElementScreenshot` | `(selector: string) => Promise<Result<string, WebError>>` | Renders a target DOM element subtree to a PNG data URL or returns a structured selector, DOM, canvas, dimension-limit, or rendering error; captures are limited to 16,384 pixels per side and 64 megapixels. |
| `createLazyImage` | `(selector: string, placeholderUrl?: string) => () => void` | Defer loads images until visible within viewport with optional blurred placeholder. |
| `createSkeleton` | `(selector: string, animationType?: string) => () => void` | Injects shimmer or pulse skeleton loading animation placeholder into element. |
| `createVirtualList` | `(containerSelector: string, totalCount: i32, itemHeight: i32, onRangeChange: (start: i32, end: i32) => void) => () => void` | Virtualizes large lists rendering only visible window items based on scroll offset. |
| `createVirtualScrollWindow` | `(totalCount: i32, itemHeight: i32, viewportHeight: i32, scrollTop: i32) => string` | Computes virtual scroll slicing offsets and indexes returning start, end, and heights in JSON. |
| `calculateVirtualWindow` | `(totalItems: i32, itemHeight: i32, viewportHeight: i32, scrollTop: i32, overscan?: i32) => VirtualWindow` | Clamps inputs to integer bounds, keeps the visible range within the item count even when scrollTop exceeds the content, and saturates pixel metrics at i32::MAX. |
