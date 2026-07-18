---
title: English Documentation
description: Tyrus language documentation in English.
layout: home
hero:
  text: '<span class="hero-line">TypeScript syntax.</span><span class="hero-line">Rust semantics.</span>'
  image:
    src: /tyrus-logo.png
    alt: Tyrus logo
  actions:
    - theme: brand
      text: Start Building
      link: /docs/getting-started
    - theme: alt
      text: Explore Examples
      link: /api-examples
features:
  - title: Native binaries
    details: LLVM-backed compilation with a Rust runtime and no dependency on Node.js.
  - title: Safety by default
    details: Ownership, borrowing, nullability, numeric checks, validators, and exhaustiveness are enforced before production.
  - title: Enterprise API tooling
    details: Project scaffolding, formatter, linter, LSP, VS Code support, HTTP conventions, and native modules ship together.
---

<section class="tyrus-home-section tyrus-home-split">
<div>
<p class="tyrus-home-eyebrow">Compiled backend language for TypeScript teams</p>
<h2>Write familiar code. Ship native services.</h2>
<p>Tyrus keeps the syntax shape that TypeScript developers already know, then gives it native execution, deterministic memory semantics, precise diagnostics, and backend-focused tooling.</p>
<div class="tyrus-home-counters">
<StatCounter :value="0" label="Garbage Collector" suffix="" />
<StatCounter :value="0" label="Node.js required" suffix="" />
<StatCounter :value="100" label="LSP coverage" suffix="%" />
</div>
</div>
<div>

<!-- @include: ./.fragments/home/http-controller.md -->

</div>
</section>

<section class="tyrus-home-section">
<p class="tyrus-home-eyebrow">A language toolchain, not just a parser</p>
<div class="tyrus-home-glow-grid">
<GlowCard size="md">
<template #icon>&#9881;</template>
<template #title>Types that compile to native code</template>
<template #description>Primitive numeric widths, optional values, interfaces, arrays, tuples, unions, and function signatures.</template>
</GlowCard>
<GlowCard size="md">
<template #icon>&#9888;</template>
<template #title>Diagnostics designed for action</template>
<template #description>Stable codes, accurate ranges, help text, runtime failure examples, and editor Quick Fixes.</template>
</GlowCard>
<GlowCard size="md">
<template #icon>&#9998;</template>
<template #title>VS Code powered by the LSP</template>
<template #description>Completion, hover, signature help, inlay hints, semantic tokens, warnings, errors, and code actions.</template>
</GlowCard>
<GlowCard size="md">
<template #icon>&#10003;</template>
<template #title>API architecture linting</template>
<template #description>Rules for controllers, services, repositories, status codes, exhaustive match, unused code, and safe fixes.</template>
</GlowCard>
</div>
</section>

<section class="tyrus-home-section tyrus-home-split">
<div>
<p class="tyrus-home-eyebrow">Exhaustive pattern matching</p>
<h2>Match any shape. Narrow every branch.</h2>
<p>Tagged unions and <code>match</code> / <code>when</code> with guard clauses give you Rust-grade control flow in TypeScript syntax. The compiler ensures every variant is handled and narrows types inside each arm.</p>
</div>
<div>

<TerminalBlock>

<!-- @include: ./.fragments/home/pattern-matching.md -->

</TerminalBlock>

</div>
</section>

<section class="tyrus-home-section tyrus-home-split tyrus-home-split--reversed">
<div>
<p class="tyrus-home-eyebrow">No null. No undefined. Just <code>T?</code></p>
<h2>Absence is a state, not a value.</h2>
<p>A bare <code>return;</code> produces absence. <code>?. </code> and <code>??</code> propagate it safely. The compiler forces you to handle the absent case before the value reaches production — no runtime surprises.</p>
</div>
<div>

<TerminalBlock>

<!-- @include: ./.fragments/home/optionals.md -->

</TerminalBlock>

</div>
</section>

<section class="tyrus-home-section tyrus-home-split">
<div>
<p class="tyrus-home-eyebrow">Pipe operator</p>
<h2>Data flows top to bottom.</h2>
<p>The <code>|&gt;</code> operator threads values through function chains. The <code>%</code> topic token lets you place the piped value exactly where it belongs — no intermediate variables, no nesting.</p>
</div>
<div>

<TerminalBlock>

<!-- @include: ./.fragments/home/pipe-operator.md -->

</TerminalBlock>

</div>
</section>

<section class="tyrus-home-section">
<p class="tyrus-home-eyebrow">Language superpowers</p>
<div class="tyrus-home-glow-grid">
<GlowCard size="md">
<template #icon>&#8644;</template>
<template #title>Type-level programming</template>
<template #description>Conditional types, <code>infer</code>, <code>ReturnType</code>, <code>Partial</code>, <code>Omit</code>, and <code>Record</code> — the full TypeScript type algebra, compiled to native.</template>
</GlowCard>
<GlowCard size="md">
<template #icon>&#10004;</template>
<template #title>Validator decorators</template>
<template #description><code>@email</code>, <code>@min</code>, <code>@regex</code>, <code>@unique</code>, and more — declarative validation on interfaces with zero boilerplate.</template>
</GlowCard>
<GlowCard size="md">
<template #icon>&#128274;</template>
<template #title>Native crypto</template>
<template #description>SHA-256, Argon2, AES, HMAC, JWT, UUID v7 — built into the runtime, no npm packages needed.</template>
</GlowCard>
<GlowCard size="md">
<template #icon>&#10002;</template>
<template #title>Built-in tests</template>
<template #description><code>@test</code> attributes, <code>assert</code>, <code>assertEqual</code> — test your code without installing a framework.</template>
</GlowCard>
</div>
</section>

<section class="tyrus-home-section tyrus-home-split">
<div>
<p class="tyrus-home-eyebrow">Safety feedback while you type</p>
<h2>Errors are part of the product experience.</h2>
<p>Compiler and linter diagnostics flow through the same analysis pipeline used by the CLI and the Language Server, so the terminal and editor agree on what is wrong and how to fix it.</p>
</div>
<div>

<!-- @include: ./.fragments/home/type-error.md -->

</div>
</section>

<section class="tyrus-home-section">
<p class="tyrus-home-eyebrow">Start with one command</p>

<!-- @include: ./.fragments/home/new-command.md -->

</section>
