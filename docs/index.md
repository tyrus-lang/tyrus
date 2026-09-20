---
title: English Documentation
description: Tyrus language documentation in English.
layout: home
hero:
  text: '<span class="hero-line">TypeScript syntax</span><span class="hero-line">Rust semantics</span><span class="hero-subtitle">A programming language made for devs</span>'
  image:
    src: /tyrus-logo.png
    alt: Tyrus logo
  #actions:
   # - theme: brand
    #  text: Start Building
     # link: /docs/getting-started
    #- theme: alt
     # text: Explore Examples
      #link: /api-examples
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
<template #icon><svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><g fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="2"><path d="M9.671 4.136a2.34 2.34 0 0 1 4.659 0a2.34 2.34 0 0 0 3.319 1.915a2.34 2.34 0 0 1 2.33 4.033a2.34 2.34 0 0 0 0 3.831a2.34 2.34 0 0 1-2.33 4.033a2.34 2.34 0 0 0-3.319 1.915a2.34 2.34 0 0 1-4.659 0a2.34 2.34 0 0 0-3.32-1.915a2.34 2.34 0 0 1-2.33-4.033a2.34 2.34 0 0 0 0-3.831A2.34 2.34 0 0 1 6.35 6.051a2.34 2.34 0 0 0 3.319-1.915"/><circle cx="12" cy="12" r="3"/></g></svg></template>
<template #title>Types that compile to native code</template>
<template #description>Primitive numeric widths, optional values, interfaces, arrays, tuples, unions, and function signatures.</template>
</GlowCard>
<GlowCard size="md">
<template #icon><svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="m21.73 18l-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3M12 9v4m0 4h.01"/></svg></template>
<template #title>Diagnostics designed for action</template>
<template #description>Stable codes, accurate ranges, help text, runtime failure examples, and editor Quick Fixes.</template>
</GlowCard>
<GlowCard size="md">
<template #icon><svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M21.174 6.812a1 1 0 0 0-3.986-3.987L3.842 16.174a2 2 0 0 0-.5.83l-1.321 4.352a.5.5 0 0 0 .623.622l4.353-1.32a2 2 0 0 0 .83-.497zM15 5l4 4"/></svg></template>
<template #title>VS Code powered by the LSP</template>
<template #description>Completion, hover, signature help, inlay hints, semantic tokens, warnings, errors, and code actions.</template>
</GlowCard>
<GlowCard size="md">
<template #icon><svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M20 6L9 17l-5-5"/></svg></template>
<template #title>API architecture linting</template>
<template #description>Rules for controllers, services, repositories, status codes, exhaustive match, unused code, and safe fixes.</template>
</GlowCard>
</div>
</section>

<section class="tyrus-home-section tyrus-home-split">
<div>
<p class="tyrus-home-eyebrow">Exhaustive pattern matching</p>
<h2>Match any shape. Narrow every branch.</h2>
<p>Tagged unions and <code>match</code> with guard clauses give you Rust-grade control flow in TypeScript syntax. The compiler ensures every variant is handled and narrows types inside each arm.</p>
</div>
<div>

<!-- @include: ./.fragments/home/pattern-matching.md -->

</div>
</section>

<section class="tyrus-home-section tyrus-home-split tyrus-home-split--reversed">
<div>
<p class="tyrus-home-eyebrow">No null. No undefined. Just <code>T?</code></p>
<h2>Absence is a state, not a value.</h2>
<p>A bare <code>return;</code> produces absence. <code>?. </code> and <code>??</code> propagate it safely. The compiler forces you to handle the absent case before the value reaches production, no runtime surprises.</p>
</div>
<div>

<!-- @include: ./.fragments/home/optionals.md -->

</div>
</section>

<section class="tyrus-home-section tyrus-home-split">
<div>
<p class="tyrus-home-eyebrow">Pipe operator</p>
<h2>Data flows top to bottom.</h2>
<p>The <code>|&gt;</code> operator threads values through function chains. The <code>%</code> topic token lets you place the piped value exactly where it belongs, no intermediate variables, no nesting.</p>
</div>
<div>

<!-- @include: ./.fragments/home/pipe-operator.md -->

</div>
</section>

<section class="tyrus-home-section">
<p class="tyrus-home-eyebrow">Language superpowers</p>
<div class="tyrus-home-glow-grid">
<GlowCard size="md">
<template #icon><svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M8 3H7a2 2 0 0 0-2 2v5a2 2 0 0 1-2 2a2 2 0 0 1 2 2v5c0 1.1.9 2 2 2h1m8 0h1a2 2 0 0 0 2-2v-5c0-1.1.9-2 2-2a2 2 0 0 1-2-2V5a2 2 0 0 0-2-2h-1"/></svg></template>
<template #title>Type-level programming</template>
<template #description>Conditional types, <code>infer</code>, <code>ReturnType</code>, <code>Partial</code>, <code>Omit</code>, and <code>Record</code>, the full TypeScript type algebra, compiled to native.</template>
</GlowCard>
<GlowCard size="md">
<template #icon><svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><g fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="2"><path d="M20 13c0 5-3.5 7.5-7.66 8.95a1 1 0 0 1-.67-.01C7.5 20.5 4 18 4 13V6a1 1 0 0 1 1-1c2 0 4.5-1.2 6.24-2.72a1.17 1.17 0 0 1 1.52 0C14.51 3.81 17 5 19 5a1 1 0 0 1 1 1z"/><path d="m9 12l2 2l4-4"/></g></svg></template>
<template #title>Validator decorators</template>
<template #description><code>@email</code>, <code>@min</code>, <code>@regex</code>, <code>@unique</code>, and more, declarative validation on interfaces with zero boilerplate.</template>
</GlowCard>
<GlowCard size="md">
<template #icon><svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><g fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="2"><rect width="18" height="11" x="3" y="11" rx="2" ry="2"/><path d="M7 11V7a5 5 0 0 1 10 0v4"/></g></svg></template>
<template #title>Native crypto</template>
<template #description>SHA-256, Argon2, AES, HMAC, JWT, UUID v7, built into the runtime, no npm packages needed.</template>
</GlowCard>
<GlowCard size="md">
<template #icon><svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M14 2v6a2 2 0 0 0 .245.96l5.51 10.08A2 2 0 0 1 18 22H6a2 2 0 0 1-1.755-2.96l5.51-10.08A2 2 0 0 0 10 8V2M6.453 15h11.094M8.5 2h7"/></svg></template>
<template #title>Built-in tests</template>
<template #description><code>describe</code>, <code>it</code> and <code>expect</code> from <code>tyrus:test</code> in <code>*.test.tyr</code> files, test your code without installing a framework.</template>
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

::: danger error
<!-- @include: ./.fragments/home/type-error.md -->
:::

</div>
</section>

<section class="tyrus-home-section tyrus-home-split">
<div>
<p class="tyrus-home-eyebrow">Start with one command</p>

<!-- @include: ./.fragments/home/new-command.md -->

</div>
<div>
<p class="tyrus-home-eyebrow">Run with one command</p>

<!-- @include: ./.fragments/home/run-command.md -->

</div>
</section>

<section class="tyrus-home-section">
<p class="tyrus-home-eyebrow">Why the name</p>
<h2>A rock and a god.</h2>
<p>Tyrus is the Latin spelling of Tyre, the Phoenician city whose name means "rock". Tyr is the Norse god of war, justice, and courage.</p>
<p>But the name is a combination of the initials of <span class="tyrus-home-strong">Ty</span>peScript and <span class="tyrus-home-strong">Rus</span>t.</p>
</section>
