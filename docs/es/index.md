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
<template #icon>&#9881;</template>
<template #title>Tipos que compilan a código nativo</template>
<template #description>Anchos numéricos primitivos, valores opcionales, interfaces, arrays, tuplas, unions y firmas de función.</template>
</GlowCard>
<GlowCard size="md">
<template #icon>&#9888;</template>
<template #title>Diagnósticos hechos para acción</template>
<template #description>Códigos estables, rangos precisos, help, ejemplos de falla de runtime y Quick Fixes en el editor.</template>
</GlowCard>
<GlowCard size="md">
<template #icon>&#9998;</template>
<template #title>VS Code impulsado por el LSP</template>
<template #description>Completion, hover, signature help, inlay hints, semantic tokens, warnings, errores y code actions.</template>
</GlowCard>
<GlowCard size="md">
<template #icon>&#10003;</template>
<template #title>Lint de arquitectura de API</template>
<template #description>Reglas para controllers, services, repositories, status codes, match exhaustivo, código no usado y fixes seguros.</template>
</GlowCard>
</div>
</section>

<section class="tyrus-home-section tyrus-home-split">
<div>
<p class="tyrus-home-eyebrow">Pattern matching exhaustivo</p>
<h2>Cualquier forma. Cada rama estrechada.</h2>
<p>Unions marcadas y <code>match</code> / <code>when</code> con guard clauses dan control de grado Rust en sintaxe TypeScript. El compilador garantiza que cada variante se maneja y estrecha los tipos en cada brazo.</p>
</div>
<div>

<TerminalBlock>

<!-- @include: ../.fragments/home/pattern-matching.md -->

</TerminalBlock>

</div>
</section>

<section class="tyrus-home-section tyrus-home-split tyrus-home-split--reversed">
<div>
<p class="tyrus-home-eyebrow">Sin null. Sin undefined. Solo <code>T?</code></p>
<h2>La ausencia es un estado, no un valor.</h2>
<p>Un <code>return;</code> vacío produce ausencia. <code>?. </code> y <code>??</code> la propagan de forma segura. El compilador te obliga a manejar el caso ausente antes de que el valor llegue a producción — sin sorpresas en runtime.</p>
</div>
<div>

<TerminalBlock>

<!-- @include: ../.fragments/home/optionals.md -->

</TerminalBlock>

</div>
</section>

<section class="tyrus-home-section tyrus-home-split">
<div>
<p class="tyrus-home-eyebrow">Operador pipe</p>
<h2>Los datos fluyen de arriba a abajo.</h2>
<p>El operador <code>|&gt;</code> enhebra valores a través de cadenas de funciones. El token <code>%</code> permite colocar el valor pipeado exactamente donde debe estar — sin variables intermedias, sin anidamiento.</p>
</div>
<div>

<TerminalBlock>

<!-- @include: ../.fragments/home/pipe-operator.md -->

</TerminalBlock>

</div>
</section>

<section class="tyrus-home-section">
<p class="tyrus-home-eyebrow">Superpoderes del lenguaje</p>
<div class="tyrus-home-glow-grid">
<GlowCard size="md">
<template #icon>&#8644;</template>
<template #title>Programación a nivel de tipo</template>
<template #description>Tipos condicionales, <code>infer</code>, <code>ReturnType</code>, <code>Partial</code>, <code>Omit</code> y <code>Record</code> — la álgebra completa de tipos TypeScript, compilada a nativo.</template>
</GlowCard>
<GlowCard size="md">
<template #icon>&#10004;</template>
<template #title>Decorators de validación</template>
<template #description><code>@email</code>, <code>@min</code>, <code>@regex</code>, <code>@unique</code> y más — validación declarativa en interfaces sin boilerplate.</template>
</GlowCard>
<GlowCard size="md">
<template #icon>&#128274;</template>
<template #title>Crypto nativo</template>
<template #description>SHA-256, Argon2, AES, HMAC, JWT, UUID v7 — integrado en el runtime, sin paquetes npm.</template>
</GlowCard>
<GlowCard size="md">
<template #icon>&#10002;</template>
<template #title>Tests integrados</template>
<template #description>Atributos <code>@test</code>, <code>assert</code>, <code>assertEqual</code> — testea tu código sin instalar un framework.</template>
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

<!-- @include: ../.fragments/home/type-error.md -->

</div>
</section>

<section class="tyrus-home-section">
<p class="tyrus-home-eyebrow">Empieza con un comando</p>

<!-- @include: ../.fragments/home/new-command.md -->

</section>
