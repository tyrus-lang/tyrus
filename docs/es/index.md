---
title: Documentación en Español
description: Documentación del lenguaje Tyrus en español.
layout: home
hero:
  text: '<span class="hero-line">Sintaxis TypeScript.</span><span class="hero-line">Semántica Rust.</span>'
  image:
    src: /tyrus-logo.png
    alt: Logotipo de Tyrus
  actions:
    - theme: brand
      text: Empezar
      link: /es/docs/getting-started
    - theme: alt
      text: Ver Ejemplos
      link: /es/api-examples
features:
  - title: Binarios nativos
    details: Compilación basada en LLVM con runtime en Rust y sin dependencia de Node.js.
  - title: Seguridad por default
    details: Ownership, borrowing, nullability, comprobaciones numéricas, validators y exhaustividad antes de producción.
  - title: Tooling enterprise para APIs
    details: Scaffold de proyecto, formatter, linter, LSP, soporte VS Code, convenciones HTTP y módulos nativos juntos.
---

<section class="tyrus-home-section tyrus-home-split">
<div>
<p class="tyrus-home-eyebrow">Lenguaje backend compilado para equipos TypeScript</p>
<h2>Escribe código familiar. Entrega services nativos.</h2>
<p>Tyrus conserva la forma de sintaxis que los desarrolladores TypeScript ya conocen y agrega ejecución nativa, semántica de memoria determinística, diagnósticos precisos y tooling enfocado en backend.</p>
<div class="tyrus-home-metrics">
<span><strong>Sin Garbage Collector</strong><small>ownership y borrowing</small></span>
<span><strong>Sin Node.js</strong><small>módulos nativos de runtime</small></span>
<span><strong>LSP first</strong><small>inteligencia compartida de editor</small></span>
</div>
</div>
<div>

<!-- @include: ../.fragments/index.md -->

</div>
</section>

<section class="tyrus-home-section">
<p class="tyrus-home-eyebrow">Una toolchain de lenguaje, no solo un parser</p>
<div class="tyrus-home-grid">
<a class="tyrus-home-card" href="/es/language/types"><strong>Tipos que compilan a código nativo</strong><span>Anchos numéricos primitivos, valores opcionales, interfaces, arrays, tuplas, unions y firmas de función.</span></a>
<a class="tyrus-home-card" href="/es/language/errors"><strong>Diagnósticos hechos para acción</strong><span>Códigos estables, rangos precisos, help, ejemplos de falla de runtime y Quick Fixes en el editor.</span></a>
<a class="tyrus-home-card" href="/es/tooling/vscode"><strong>VS Code impulsado por el LSP</strong><span>Completion, hover, signature help, inlay hints, semantic tokens, warnings, errores y code actions.</span></a>
<a class="tyrus-home-card" href="/es/tooling/linter"><strong>Lint de arquitectura de API</strong><span>Reglas para controllers, services, repositories, status codes, match exhaustivo, código no usado y fixes seguros.</span></a>
</div>
</section>

<section class="tyrus-home-section tyrus-home-split">
<div>
<p class="tyrus-home-eyebrow">Feedback de seguridad mientras escribes</p>
<h2>Los errores forman parte de la experiencia del producto.</h2>
<p>Los diagnósticos del compilador y del linter pasan por el mismo análisis usado por la CLI y el Language Server, así que terminal y editor coinciden sobre qué está mal y cómo corregirlo.</p>
</div>
<div>

```tyrus
const maxUsers: u32 = "100"; // [!code error]
let retries: u32 = 3; // [!code warning]
console.log(retries);
```

```bash
error[E0308]: expected `u32`, found `string`
warning[prefer-const]: `retries` is never reassigned
```

</div>
</section>

<section class="tyrus-home-section">
<p class="tyrus-home-eyebrow">Empieza con un comando</p>

```bash
tyrus new
```

</section>
