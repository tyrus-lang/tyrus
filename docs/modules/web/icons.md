---
title: Lucide Icons
description: Using Lucide SVG icon assets as Tyrus web components.
---

# Lucide Icons

Lucide publishes framework-independent static assets, including individual SVG files, through [`lucide-static`](https://lucide.dev/guide/static/). Browse the available icons in the [Lucide icon catalog](https://lucide.dev/icons/).

## Icon names in Tyrus

Lucide asset filenames use lowercase kebab-case, while Tyrus component identifiers use PascalCase. Convert each hyphen-separated word to an uppercase initial and remove the hyphens: `minus` becomes `Minus`, and `square-arrow-left-enter` becomes `SquareArrowLeftEnter`. The planned `tyrus:icons/lucide` integration will map these component names to the corresponding Lucide SVG filenames.

The `tyrus:icons/lucide` module currently exports `Minus` and `Plus`. The web scaffold imports them directly, and the compiler includes only the imported icon component definitions in the generated bundle. The rest of the Lucide catalog and downloading additional SVGs on demand are planned.

```tyrus
import { Minus, Plus } from "tyrus:icons/lucide";

const CounterButton = () => (
    <div>
        <button type="button" aria-label="Decrease count"><Minus /></button>
        <button type="button" aria-label="Increase count"><Plus /></button>
    </div>
);
```

The current compiler maps the supported PascalCase component names to their SVG definitions. As the catalog grows, Tyrus will map names such as `SquareArrowLeftEnter` to `square-arrow-left-enter.svg`, fetch only requested SVGs into a versioned local cache, and keep browser builds free of runtime CDN requests.

## License

Lucide's project is distributed under the ISC License. Some icons, including `minus` and `plus`, derive from Feather and are also covered by its MIT License. Review the upstream [Lucide license](https://github.com/lucide-icons/lucide/blob/main/LICENSE) and preserve the applicable notices when redistributing icon files or generated copies.
