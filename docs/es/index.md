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

<!-- @include: ../.fragments/home/http-controller.md -->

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
<p class="tyrus-home-eyebrow">Pattern matching exhaustivo</p>
<h2>Cualquier forma. Cada rama estrechada.</h2>
<p>Unions marcadas y <code>match</code> / <code>when</code> con guard clauses dan control de grado Rust en sintaxe TypeScript. El compilador garantiza que cada variante se maneja y estrecha los tipos en cada brazo.</p>
</div>
<div>

<!-- @include: ../.fragments/home/pattern-matching.md -->

</div>
</section>

<section class="tyrus-home-section tyrus-home-split tyrus-home-split--reversed">
<div>
<p class="tyrus-home-eyebrow">Sin null. Sin undefined. Solo <code>T?</code></p>
<h2>La ausencia es un estado, no un valor.</h2>
<p>Un <code>return;</code> vacío produce ausencia. <code>?. </code> y <code>??</code> la propagan de forma segura. El compilador te obliga a manejar el caso ausente antes de que el valor llegue a producción — sin sorpresas en runtime.</p>
</div>
<div>

<!-- @include: ../.fragments/home/optionals.md -->

</div>
</section>

<section class="tyrus-home-section tyrus-home-split">
<div>
<p class="tyrus-home-eyebrow">Operador pipe</p>
<h2>Los datos fluyen de arriba a abajo.</h2>
<p>El operador <code>|&gt;</code> enhebra valores a través de cadenas de funciones. El token <code>%</code> permite colocar el valor pipeado exactamente donde debe estar — sin variables intermedias, sin anidamiento.</p>
</div>
<div>

<!-- @include: ../.fragments/home/pipe-operator.md -->

</div>
</section>

<section class="tyrus-home-section">
<p class="tyrus-home-eyebrow">Superpoderes del lenguaje</p>
<div class="tyrus-home-grid">
<a class="tyrus-home-card" href="/es/language/types"><strong>Programación a nivel de tipo</strong><span>Tipos condicionales, <code>infer</code>, <code>ReturnType</code>, <code>Partial</code>, <code>Omit</code> y <code>Record</code> — la álgebra completa de tipos TypeScript, compilada a nativo.</span></a>
<a class="tyrus-home-card" href="/es/language/validators"><strong>Decorators de validación</strong><span><code>@email</code>, <code>@min</code>, <code>@regex</code>, <code>@unique</code> y más — validación declarativa en interfaces sin boilerplate.</span></a>
<a class="tyrus-home-card" href="/es/language/crypto"><strong>Crypto nativo</strong><span>SHA-256, Argon2, AES, HMAC, JWT, UUID v7 — integrado en el runtime, sin paquetes npm.</span></a>
<a class="tyrus-home-card" href="/es/language/testing"><strong>Tests integrados</strong><span>Atributos <code>@test</code>, <code>assert</code>, <code>assertEqual</code> — testea tu código sin instalar un framework.</span></a>
</div>
</section>

<section class="tyrus-home-section tyrus-home-split">
<div>
<p class="tyrus-home-eyebrow">Feedback de seguridad mientras escribes</p>
<h2>Los errores forman parte de la experiencia del producto.</h2>
<p>Los diagnósticos del compilador y del linter pasan por el mismo análisis usado por la CLI y el Language Server, así que terminal y editor coinciden sobre qué está mal y cómo corregirlo.</p>
</div>
<div>

<!-- @include: ../.fragments/home/type-error.md -->

</div>
</section>

<section class="tyrus-home-section">
<p class="tyrus-home-eyebrow">Empieza con un comando</p>

<!-- @include: ../.fragments/home/new-command.md -->

</section>
