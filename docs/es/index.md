---
title: Documentación en Español
description: Documentación inicial del lenguaje rsts en español.
layout: home
hero:
  text: '<span class="hero-line">Sintaxis TypeScript.</span><span class="hero-line">Semántica Rust.</span>'
  image:
    src: /rsts-logo.png
    alt: Logotipo de rsts
  actions:
    - theme: brand
      text: Leer la Documentación
      link: /es/guide/getting-started
    - theme: alt
      text: Ejemplos de Runtime
      link: /es/api-examples
features:
  - title: Sintaxis familiar
    details: Sintaxis inspirada en TypeScript con compilación nativa.
  - title: Semántica inspirada en Rust
    details: Verificaciones en tiempo de compilación para ownership, nullability y flujo de control.
  - title: Enfoque en backend
    details: Dirección integrada para APIs HTTP, herramientas y módulos nativos de runtime.
---

<div class="vp-doc">

## rsts en Acción

::: code-group

```rsts [Función]
function add(left: i32, right: i32): i32 {
    return left + right;
}
```

```rsts [Opcional]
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
