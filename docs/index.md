---
title: English Documentation
description: rsts language documentation in English.
layout: home
hero:
  text: '<span class="hero-line">TypeScript syntax.</span><span class="hero-line">Rust semantics.</span>'
  image:
    src: /rsts-logo.png
    alt: rsts logo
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

<section class="rsts-home-section rsts-home-split">
<div>
<p class="rsts-home-eyebrow">Compiled backend language for TypeScript teams</p>
<h2>Write familiar code. Ship native services.</h2>
<p>rsts keeps the syntax shape that TypeScript developers already know, then gives it native execution, deterministic memory semantics, precise diagnostics, and backend-focused tooling.</p>
<div class="rsts-home-metrics">
<span><strong>No Garbage Collector</strong><small>ownership and borrowing</small></span>
<span><strong>No Node.js</strong><small>native runtime modules</small></span>
<span><strong>LSP first</strong><small>shared editor intelligence</small></span>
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
<p class="rsts-home-eyebrow">A language toolchain, not just a parser</p>
<div class="rsts-home-grid">
<a class="rsts-home-card" href="/language/types"><strong>Types that compile to native code</strong><span>Primitive numeric widths, optional values, interfaces, arrays, tuples, unions, and function signatures.</span></a>
<a class="rsts-home-card" href="/language/errors"><strong>Diagnostics designed for action</strong><span>Stable codes, accurate ranges, help text, runtime failure examples, and editor Quick Fixes.</span></a>
<a class="rsts-home-card" href="/tooling/vscode"><strong>VS Code powered by the LSP</strong><span>Completion, hover, signature help, inlay hints, semantic tokens, warnings, errors, and code actions.</span></a>
<a class="rsts-home-card" href="/tooling/linter"><strong>API architecture linting</strong><span>Rules for controllers, services, repositories, status codes, exhaustive match, unused code, and safe fixes.</span></a>
</div>
</section>

<section class="rsts-home-section rsts-home-split">
<div>
<p class="rsts-home-eyebrow">Safety feedback while you type</p>
<h2>Errors are part of the product experience.</h2>
<p>Compiler and linter diagnostics flow through the same analysis pipeline used by the CLI and the Language Server, so the terminal and editor agree on what is wrong and how to fix it.</p>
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
<p class="rsts-home-eyebrow">Start with one command</p>

```bash
rsts new service --target api
cd service
rsts run
```

</section>
