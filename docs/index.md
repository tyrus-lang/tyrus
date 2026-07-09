---
# https://vitepress.dev/reference/default-theme-home-page
layout: home

hero:
  text: '<span class="hero-line">TypeScript syntax.</span><span class="hero-line">Rust semantics.</span>'
  image:
    src: /rsts-logo.png
    alt: rsts logo
  actions:
    - theme: brand
      text: Read the Docs
      link: /guide/getting-started
    - theme: alt
      text: Runtime Examples
      link: /api-examples

features:
  - title: Familiar syntax
    details: TypeScript-inspired syntax with native compilation.
  - title: Rust-inspired semantics
    details: Compile-time safety checks for ownership, nullability, and control flow.
  - title: Backend first
    details: Built-in direction for HTTP APIs, tooling, and native runtime modules.
---

<div class="vp-doc">

## rsts in Action

::: code-group

```rsts [Function]
function add(left: i32, right: i32): i32 {
    return left + right;
}
```

```rsts [Optional]
const name: string? = getName();
const label: string = name ?? "anonymous";
```

```rsts [Interface]
interface User {
    id: i32;
    email: string;
}
```

:::

</div>
