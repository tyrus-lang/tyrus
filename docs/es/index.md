---
title: Documentación en Español
description: Documentación del lenguaje Tyrus en español.
layout: home
hero:
  text: '<span class="hero-line">Sintaxis TypeScript</span><span class="hero-line">Semántica Rust</span><span class="hero-subtitle">Un lenguaje de programación hecho para devs</span>'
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
<div class="tyrus-home-counters">
<StatCounter :value="0" label="Garbage Collector" suffix="" />
<StatCounter :value="0" label="Node.js requerido" suffix="" />
<StatCounter :value="100" label="Cobertura LSP" suffix="%" />
</div>
</div>
<div>

<!-- @include: ../.fragments/home/http-controller.md -->

</div>
</section>

<section class="tyrus-home-section">
<p class="tyrus-home-eyebrow">Una toolchain de lenguaje, no solo un parser</p>
<div class="tyrus-home-glow-grid">
<GlowCard size="md">
<template #icon><svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><g fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="2"><path d="M9.671 4.136a2.34 2.34 0 0 1 4.659 0a2.34 2.34 0 0 0 3.319 1.915a2.34 2.34 0 0 1 2.33 4.033a2.34 2.34 0 0 0 0 3.831a2.34 2.34 0 0 1-2.33 4.033a2.34 2.34 0 0 0-3.319 1.915a2.34 2.34 0 0 1-4.659 0a2.34 2.34 0 0 0-3.32-1.915a2.34 2.34 0 0 1-2.33-4.033a2.34 2.34 0 0 0 0-3.831A2.34 2.34 0 0 1 6.35 6.051a2.34 2.34 0 0 0 3.319-1.915"/><circle cx="12" cy="12" r="3"/></g></svg></template>
<template #title>Tipos que compilan a código nativo</template>
<template #description>Anchos numéricos primitivos, valores opcionales, interfaces, arrays, tuplas, unions y firmas de función.</template>
</GlowCard>
<GlowCard size="md">
<template #icon><svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="m21.73 18l-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3M12 9v4m0 4h.01"/></svg></template>
<template #title>Diagnósticos hechos para acción</template>
<template #description>Códigos estables, rangos precisos, help, ejemplos de falla de runtime y Quick Fixes en el editor.</template>
</GlowCard>
<GlowCard size="md">
<template #icon><svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M21.174 6.812a1 1 0 0 0-3.986-3.987L3.842 16.174a2 2 0 0 0-.5.83l-1.321 4.352a.5.5 0 0 0 .623.622l4.353-1.32a2 2 0 0 0 .83-.497zM15 5l4 4"/></svg></template>
<template #title>VS Code impulsado por el LSP</template>
<template #description>Completion, hover, signature help, inlay hints, semantic tokens, warnings, errores y code actions.</template>
</GlowCard>
<GlowCard size="md">
<template #icon><svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M20 6L9 17l-5-5"/></svg></template>
<template #title>Lint de arquitectura de API</template>
<template #description>Reglas para controllers, services, repositories, status codes, match exhaustivo, código no usado y fixes seguros.</template>
</GlowCard>
</div>
</section>

<section class="tyrus-home-section tyrus-home-split">
<div>
<p class="tyrus-home-eyebrow">Pattern matching exhaustivo</p>
<h2>Cualquier forma. Cada rama estrechada.</h2>
<p>Unions marcadas y <code>match</code> con guard clauses dan control de grado Rust en sintaxe TypeScript. El compilador garantiza que cada variante se maneja y estrecha los tipos en cada brazo.</p>
</div>
<div>

<!-- @include: ../.fragments/home/pattern-matching.md -->

</div>
</section>

<section class="tyrus-home-section tyrus-home-split tyrus-home-split--reversed">
<div>
<p class="tyrus-home-eyebrow">Sin null. Sin undefined. Solo <code>T?</code></p>
<h2>La ausencia es un estado, no un valor.</h2>
<p>Un <code>return;</code> vacío produce ausencia. <code>?. </code> y <code>??</code> la propagan de forma segura. El compilador te obliga a manejar el caso ausente antes de que el valor llegue a producción, sin sorpresas en runtime.</p>
</div>
<div>

<!-- @include: ../.fragments/home/optionals.md -->

</div>
</section>

<section class="tyrus-home-section tyrus-home-split">
<div>
<p class="tyrus-home-eyebrow">Operador pipe</p>
<h2>Los datos fluyen de arriba a abajo.</h2>
<p>El operador <code>|&gt;</code> enhebra valores a través de cadenas de funciones. El token <code>%</code> permite colocar el valor pipeado exactamente donde debe estar, sin variables intermedias, sin anidamiento.</p>
</div>
<div>

<!-- @include: ../.fragments/home/pipe-operator.md -->

</div>
</section>

<section class="tyrus-home-section">
<p class="tyrus-home-eyebrow">Superpoderes del lenguaje</p>
<div class="tyrus-home-glow-grid">
<GlowCard size="md">
<template #icon><svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M8 3H7a2 2 0 0 0-2 2v5a2 2 0 0 1-2 2a2 2 0 0 1 2 2v5c0 1.1.9 2 2 2h1m8 0h1a2 2 0 0 0 2-2v-5c0-1.1.9-2 2-2a2 2 0 0 1-2-2V5a2 2 0 0 0-2-2h-1"/></svg></template>
<template #title>Programación a nivel de tipo</template>
<template #description>Tipos condicionales, <code>infer</code>, <code>ReturnType</code>, <code>Partial</code>, <code>Omit</code> y <code>Record</code>, la álgebra completa de tipos TypeScript, compilada a nativo.</template>
</GlowCard>
<GlowCard size="md">
<template #icon><svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><g fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="2"><path d="M20 13c0 5-3.5 7.5-7.66 8.95a1 1 0 0 1-.67-.01C7.5 20.5 4 18 4 13V6a1 1 0 0 1 1-1c2 0 4.5-1.2 6.24-2.72a1.17 1.17 0 0 1 1.52 0C14.51 3.81 17 5 19 5a1 1 0 0 1 1 1z"/><path d="m9 12l2 2l4-4"/></g></svg></template>
<template #title>Decorators de validación</template>
<template #description><code>@email</code>, <code>@min</code>, <code>@regex</code>, <code>@unique</code> y más, validación declarativa en interfaces sin boilerplate.</template>
</GlowCard>
<GlowCard size="md">
<template #icon><svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><g fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="2"><rect width="18" height="11" x="3" y="11" rx="2" ry="2"/><path d="M7 11V7a5 5 0 0 1 10 0v4"/></g></svg></template>
<template #title>Crypto nativo</template>
<template #description>SHA-256, Argon2, AES, HMAC, JWT, UUID v7, integrado en el runtime, sin paquetes npm.</template>
</GlowCard>
<GlowCard size="md">
<template #icon><svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M14 2v6a2 2 0 0 0 .245.96l5.51 10.08A2 2 0 0 1 18 22H6a2 2 0 0 1-1.755-2.96l5.51-10.08A2 2 0 0 0 10 8V2M6.453 15h11.094M8.5 2h7"/></svg></template>
<template #title>Tests integrados</template>
<template #description><code>describe</code>, <code>it</code> y <code>expect</code> de <code>tyrus:test</code> en archivos <code>*.test.tyr</code>, testea tu código sin instalar un framework.</template>
</GlowCard>
</div>
</section>

<section class="tyrus-home-section tyrus-home-split">
<div>
<p class="tyrus-home-eyebrow">Feedback de seguridad mientras escribes</p>
<h2>Los errores forman parte de la experiencia del producto.</h2>
<p>Los diagnósticos del compilador y del linter pasan por el mismo análisis usado por la CLI y el Language Server, así que terminal y editor coinciden sobre qué está mal y cómo corregirlo.</p>
</div>
<div>

::: danger error
<!-- @include: ../.fragments/home/type-error.md -->
:::

</div>
</section>

<section class="tyrus-home-section tyrus-home-split">
<div>
<p class="tyrus-home-eyebrow">Empieza con un comando</p>

<!-- @include: ../.fragments/home/new-command.md -->

</div>
<div>
<p class="tyrus-home-eyebrow">Ejecuta con un comando</p>

<!-- @include: ../.fragments/home/run-command.md -->

</div>
</section>

<section class="tyrus-home-section">
<p class="tyrus-home-eyebrow">Por qué este nombre</p>
<h2>Una roca y un dios.</h2>
<p>Tyrus es la grafía en latín de Tiro, la ciudad fenicia cuyo nombre significa "roca". Tyr es el dios de la guerra, la justicia y el coraje en la mitología nórdica.</p>
<p>Pero el nombre es la unión de las iniciales de <span class="tyrus-home-strong">Ty</span>peScript y <span class="tyrus-home-strong">Rus</span>t.</p>
</section>
