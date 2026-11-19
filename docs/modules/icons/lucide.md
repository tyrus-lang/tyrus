---
title: Lucide
description: Using Lucide SVG icons as tree-shakeable Tyrus components.
---

# Lucide

Lucide publishes framework-independent static SVG assets through [`lucide-static`](https://lucide.dev/guide/static/). Browse the upstream [Lucide icon catalog](https://lucide.dev/icons/).

## Icon names in Tyrus

Lucide asset filenames use lowercase kebab-case, while Tyrus component identifiers use PascalCase. Capitalize each hyphen-separated word and remove the hyphens: `minus` becomes `Minus`, and `square-arrow-left-enter` becomes `SquareArrowLeftEnter`.

Import an icon by converting its filename to PascalCase. Tyrus resolves PascalCase names against the pinned `lucide-static` catalog at build time, so the module can address the catalog without compiling or shipping the entire collection with the Tyrus executable. For example, `SquareArrowLeftEnter` resolves to `square-arrow-left-enter.svg`. The build fails with an actionable error if the icon is absent from the pinned release. Imported icons compile to inline SVG, and only imported definitions are emitted into the app bundle or the lazy chunk that uses them.

```tyrus
import { Minus, Plus, ScreenShare } from "tyrus:icons/lucide";

const CounterButton = () => (
    <div>
        <button type="button" aria-label="Decrease count"><Minus size="48" /></button>
        <button type="button" aria-label="Increase count"><Plus size="48" /></button>
        <ScreenShare size="24" color="currentColor" strokeWidth={1.5} class="screen-share" ariaLabel="Share screen" />
    </div>
);
```

Lucide components accept optional `size`, `width`, and `height` dimensions as strings or integers. `size` defaults to `18` and sets both dimensions; explicit `width` and `height` override it independently. The optional `color` and `strokeWidth` props customize the stroke, which defaults to `currentColor` and width `2`. The `class` prop is forwarded to the SVG element. Icons are hidden from assistive technology by default; `ariaLabel` gives an icon the image role and accessible name, while `ariaHidden` can explicitly override the default when no label is supplied. Icons are inline SVG and require no runtime network request.

## Build-time download and cache

The build pins `lucide-static` to version `1.75.0`. When an imported SVG is not already cached, Tyrus reads the package's file metadata index over HTTPS and downloads only the requested SVG files. It verifies the package and version, path, MIME type, size, and SHA-256 integrity value from that HTTPS metadata before caching the asset. The per-user cache is versioned and restricted to the current user on Unix. Cached assets are rechecked on every build. If an icon is cached, it can be built offline; a missing icon requires network access. Temporary network errors are reported and retried every five seconds until success or interruption. The browser never fetches icons from a CDN.

The SVG parser accepts only bounded XML with an explicit SVG namespace, known vector elements, and per-element attribute allowlists. It rejects active content, external references, styles, event handlers, entities, and unsupported geometry. Tyrus retains the applicable Lucide and Feather license notices in its own distribution; generated projects and app bundles do not receive duplicate license files. Updating the pinned package requires reviewing catalog naming, the sanitizer against the new assets, the license notice, and the focused build tests.

## License

Lucide is distributed under the ISC License. Some icons, including `minus` and `plus`, derive from Feather and are also covered by its MIT License. Review the upstream [Lucide license](https://github.com/lucide-icons/lucide/blob/main/LICENSE) and preserve applicable notices when redistributing icon assets or generated copies.
