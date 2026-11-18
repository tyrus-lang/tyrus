---
title: Lucide Icons
description: Using Lucide SVG icon assets as Tyrus web components.
---

# Lucide Icons

Lucide publishes framework-independent static assets, including individual SVG files, through [`lucide-static`](https://lucide.dev/guide/static/). Browse the available icons in the [Lucide icon catalog](https://lucide.dev/icons/).

## Icon names in Tyrus

Lucide asset filenames use lowercase kebab-case, while Tyrus component identifiers use PascalCase. Convert each hyphen-separated word to an uppercase initial and remove the hyphens: `minus` becomes `Minus`, and `square-arrow-left-enter` becomes `SquareArrowLeftEnter`. The planned `tyrus:icons/lucide` integration will map these component names to the corresponding Lucide SVG filenames.

The web scaffold currently includes local `Minus` and `Plus` SVG components so you can try rendering icons in JSX. They are project components imported from `#/components/icons/Minus` and `#/components/icons/Plus`; the `tyrus:icons/lucide` package import is not available yet.

```tyrus
const Minus = () => (
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
        <path d="M5 12h14" />
    </svg>
);

const CounterButton = () => (
    <button type="button" aria-label="Decrease count">
        <Minus />
    </button>
);
```

When the package integration is implemented, the intended import will use PascalCase names while the compiler maps them to individual kebab-case SVG assets. Only imported icons should be included in the project bundle; applications should not need a runtime request to a Lucide CDN.

## License

Lucide's project is distributed under the ISC License. Some icons, including `minus` and `plus`, derive from Feather and are also covered by its MIT License. Review the upstream [Lucide license](https://github.com/lucide-icons/lucide/blob/main/LICENSE) and preserve the applicable notices when redistributing icon files or generated copies.
