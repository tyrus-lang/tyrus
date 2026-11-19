---
title: Lucide
description: Using Lucide SVG icons as tree-shakeable Tyrus components.
---

# Lucide

Lucide publishes framework-independent static SVG assets through [`lucide-static`](https://lucide.dev/guide/static/). Browse the upstream [Lucide icon catalog](https://lucide.dev/icons/).

## Icon names in Tyrus

Lucide asset filenames use lowercase kebab-case, while Tyrus component identifiers use PascalCase. Capitalize each hyphen-separated word and remove the hyphens: `minus` becomes `Minus`, and `square-arrow-left-enter` becomes `SquareArrowLeftEnter`.

The native module `tyrus:icons/lucide` currently exports `Minus`, `Plus`, and `ScreenShare`. Imported icons compile to inline SVG, and the generated bundle includes only the imported icon definitions. This currently supported set is intentionally smaller than the full Lucide catalog.

```tyrus
import { Minus, Plus, ScreenShare } from "tyrus:icons/lucide";

const CounterButton = () => (
    <div>
        <button type="button" aria-label="Decrease count"><Minus size="48" /></button>
        <button type="button" aria-label="Increase count"><Plus size="48" /></button>
        <ScreenShare size="24" />
    </div>
);
```

The `size` prop sets both SVG dimensions. You can also provide `width` or `height` separately; an explicit dimension takes precedence over `size`. Icons use `currentColor` for their stroke, so their color follows the surrounding CSS text color. Icons are inline SVG and require no runtime network request.

## License

Lucide is distributed under the ISC License. Some icons, including `minus` and `plus`, derive from Feather and are also covered by its MIT License. Review the upstream [Lucide license](https://github.com/lucide-icons/lucide/blob/main/LICENSE) and preserve applicable notices when redistributing icon assets or generated copies.
