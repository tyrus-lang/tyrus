---
title: Documentación en Español
description: Documentación del lenguaje rsts en español.
layout: home
hero:
  text: '<span class="hero-line">Sintaxis TypeScript.</span><span class="hero-line">Semántica Rust.</span>'
  image:
    src: /rsts-logo.png
    alt: Logotipo de rsts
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

<section class="rsts-home-section rsts-home-split">
<div>
<p class="rsts-home-eyebrow">Lenguaje backend compilado para equipos TypeScript</p>
<h2>Escribe código familiar. Entrega services nativos.</h2>
<p>rsts conserva la forma de sintaxis que los desarrolladores TypeScript ya conocen y agrega ejecución nativa, semántica de memoria determinística, diagnósticos precisos y tooling enfocado en backend.</p>
<div class="rsts-home-metrics">
<span><strong>Sin Garbage Collector</strong><small>ownership y borrowing</small></span>
<span><strong>Sin Node.js</strong><small>módulos nativos de runtime</small></span>
<span><strong>LSP first</strong><small>inteligencia compartida de editor</small></span>
</div>
</div>
<div>

```rsts
import { HttpReply, HttpStatus } from "rsts:http";

interface CreateUserInput {
    @email("invalid e-mail")
    email: string;

    @minLength(3)
    name: string;
}

interface CreatedUser {
    ok: boolean;
}

export const createUser = (request: EmptyRequest, reply: HttpReply<CreatedUser>): void => {
    reply.status(HttpStatus.Created).send({ ok: true });
};
```

</div>
</section>

<section class="rsts-home-section">
<p class="rsts-home-eyebrow">Una toolchain de lenguaje, no solo un parser</p>
<div class="rsts-home-grid">
<a class="rsts-home-card" href="/es/language/types"><strong>Tipos que compilan a código nativo</strong><span>Anchos numéricos primitivos, valores opcionales, interfaces, arrays, tuplas, unions y firmas de función.</span></a>
<a class="rsts-home-card" href="/es/language/errors"><strong>Diagnósticos hechos para acción</strong><span>Códigos estables, rangos precisos, help, ejemplos de falla de runtime y Quick Fixes en el editor.</span></a>
<a class="rsts-home-card" href="/es/tooling/vscode"><strong>VS Code impulsado por el LSP</strong><span>Completion, hover, signature help, inlay hints, semantic tokens, warnings, errores y code actions.</span></a>
<a class="rsts-home-card" href="/es/tooling/linter"><strong>Lint de arquitectura de API</strong><span>Reglas para controllers, services, repositories, status codes, match exhaustivo, código no usado y fixes seguros.</span></a>
</div>
</section>

<section class="rsts-home-section rsts-home-split">
<div>
<p class="rsts-home-eyebrow">Feedback de seguridad mientras escribes</p>
<h2>Los errores forman parte de la experiencia del producto.</h2>
<p>Los diagnósticos del compilador y del linter pasan por el mismo análisis usado por la CLI y el Language Server, así que terminal y editor coinciden sobre qué está mal y cómo corregirlo.</p>
</div>
<div>

```rsts
const maxUsers: u32 = "100"; // [!code error]
let retries: u32 = 3; // [!code warning]
console.log(retries);
```

```text
error[E0308]: expected `u32`, found `string`
warning[prefer-const]: `retries` is never reassigned
```

</div>
</section>

<section class="rsts-home-section">
<p class="rsts-home-eyebrow">Empieza con un comando</p>

```bash
rsts new service --target api
cd service
rsts run
```

</section>
