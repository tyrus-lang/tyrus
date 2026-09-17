---
title: Documentação em Português Brasileiro
description: Documentação da linguagem Tyrus em português brasileiro.
layout: home
hero:
  text: '<span class="hero-line">Sintaxe TypeScript</span><span class="hero-line">Semântica Rust</span><span class="hero-subtitle">Uma linguagem de programação feita para devs</span>'
  image:
    src: /tyrus-logo.png
    alt: Logotipo do Tyrus
  actions:
    - theme: brand
      text: Começar
      link: /pt/docs/getting-started
    - theme: alt
      text: Ver Exemplos
      link: /pt/api-examples
features:
  - title: Binários nativos
    details: Compilação baseada em LLVM com runtime em Rust e sem dependência de Node.js.
  - title: Segurança por default
    details: Ownership, borrowing, nullability, checagens numéricas, validators e exaustividade antes de produção.
  - title: Tooling enterprise para APIs
    details: Scaffold de projeto, formatter, linter, LSP, suporte VS Code, convenções HTTP e módulos nativos juntos.
---

<section class="tyrus-home-section tyrus-home-split">
<div>
<p class="tyrus-home-eyebrow">Linguagem backend compilada para times TypeScript</p>
<h2>Escreva código familiar. Entregue services nativos.</h2>
<p>Tyrus mantém a forma de sintaxe que desenvolvedores TypeScript já conhecem e adiciona execução nativa, semântica de memória determinística, diagnósticos precisos e tooling focado em backend.</p>
<div class="tyrus-home-counters">
<StatCounter :value="0" label="Garbage Collector" suffix="" />
<StatCounter :value="0" label="Node.js necessário" suffix="" />
<StatCounter :value="100" label="Cobertura LSP" suffix="%" />
</div>
</div>
<div>

<!-- @include: ../.fragments/home/http-controller.md -->

</div>
</section>

<section class="tyrus-home-section">
<p class="tyrus-home-eyebrow">Uma toolchain de linguagem, não só um parser</p>
<div class="tyrus-home-glow-grid">
<GlowCard size="md">
<template #icon><svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><g fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="2"><path d="M9.671 4.136a2.34 2.34 0 0 1 4.659 0a2.34 2.34 0 0 0 3.319 1.915a2.34 2.34 0 0 1 2.33 4.033a2.34 2.34 0 0 0 0 3.831a2.34 2.34 0 0 1-2.33 4.033a2.34 2.34 0 0 0-3.319 1.915a2.34 2.34 0 0 1-4.659 0a2.34 2.34 0 0 0-3.32-1.915a2.34 2.34 0 0 1-2.33-4.033a2.34 2.34 0 0 0 0-3.831A2.34 2.34 0 0 1 6.35 6.051a2.34 2.34 0 0 0 3.319-1.915"/><circle cx="12" cy="12" r="3"/></g></svg></template>
<template #title>Tipos que compilam para código nativo</template>
<template #description>Larguras numéricas primitivas, valores opcionais, interfaces, arrays, tuplas, unions e assinaturas de função.</template>
</GlowCard>
<GlowCard size="md">
<template #icon><svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="m21.73 18l-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3M12 9v4m0 4h.01"/></svg></template>
<template #title>Diagnósticos feitos para ação</template>
<template #description>Códigos estáveis, ranges precisos, help, exemplos de falha de runtime e Quick Fixes no editor.</template>
</GlowCard>
<GlowCard size="md">
<template #icon><svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M21.174 6.812a1 1 0 0 0-3.986-3.987L3.842 16.174a2 2 0 0 0-.5.83l-1.321 4.352a.5.5 0 0 0 .623.622l4.353-1.32a2 2 0 0 0 .83-.497zM15 5l4 4"/></svg></template>
<template #title>VS Code movido pelo LSP</template>
<template #description>Completion, hover, signature help, inlay hints, semantic tokens, warnings, erros e code actions.</template>
</GlowCard>
<GlowCard size="md">
<template #icon><svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M20 6L9 17l-5-5"/></svg></template>
<template #title>Lint de arquitetura de API</template>
<template #description>Regras para controllers, services, repositories, status codes, match exaustivo, código não usado e fixes seguros.</template>
</GlowCard>
</div>
</section>

<section class="tyrus-home-section tyrus-home-split">
<div>
<p class="tyrus-home-eyebrow">Pattern matching exaustivo</p>
<h2>Combine qualquer forma. Estreite cada branch.</h2>
<p>Unions marcadas e <code>match</code> com guard clauses dão controle Rust-grade em sintaxe TypeScript. O compilador garante que toda variante é tratada e estreita os tipos em cada ramo.</p>
</div>
<div>

<!-- @include: ../.fragments/home/pattern-matching.md -->

</div>
</section>

<section class="tyrus-home-section tyrus-home-split tyrus-home-split--reversed">
<div>
<p class="tyrus-home-eyebrow">Sem null. Sem undefined. Só <code>T?</code></p>
<h2>Ausência é um estado, não um valor.</h2>
<p>Um <code>return;</code> vazio produz ausência. <code>?. </code> e <code>??</code> propagam de forma segura. O compilador força você a tratar o caso ausente antes que o valor chegue em produção, sem surpresas em runtime.</p>
</div>
<div>

<!-- @include: ../.fragments/home/optionals.md -->

</div>
</section>

<section class="tyrus-home-section tyrus-home-split">
<div>
<p class="tyrus-home-eyebrow">Operador pipe</p>
<h2>Dados fluem de cima para baixo.</h2>
<p>O operador <code>|&gt;</code> encadeia valores em cadeias de função. O token <code>%</code> permite posicionar o valor pipeado exatamente onde ele deve ficar, sem variáveis intermediárias, sem aninhamento.</p>
</div>
<div>

<!-- @include: ../.fragments/home/pipe-operator.md -->

</div>
</section>

<section class="tyrus-home-section">
<p class="tyrus-home-eyebrow">Superpoderes da linguagem</p>
<div class="tyrus-home-glow-grid">
<GlowCard size="md">
<template #icon><svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M8 3H7a2 2 0 0 0-2 2v5a2 2 0 0 1-2 2a2 2 0 0 1 2 2v5c0 1.1.9 2 2 2h1m8 0h1a2 2 0 0 0 2-2v-5c0-1.1.9-2 2-2a2 2 0 0 1-2-2V5a2 2 0 0 0-2-2h-1"/></svg></template>
<template #title>Programação em nível de tipo</template>
<template #description>Tipos condicionais, <code>infer</code>, <code>ReturnType</code>, <code>Partial</code>, <code>Omit</code> e <code>Record</code>, a álgebra completa de tipos TypeScript, compilada para nativo.</template>
</GlowCard>
<GlowCard size="md">
<template #icon><svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><g fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="2"><path d="M20 13c0 5-3.5 7.5-7.66 8.95a1 1 0 0 1-.67-.01C7.5 20.5 4 18 4 13V6a1 1 0 0 1 1-1c2 0 4.5-1.2 6.24-2.72a1.17 1.17 0 0 1 1.52 0C14.51 3.81 17 5 19 5a1 1 0 0 1 1 1z"/><path d="m9 12l2 2l4-4"/></g></svg></template>
<template #title>Decorators de validação</template>
<template #description><code>@email</code>, <code>@min</code>, <code>@regex</code>, <code>@unique</code> e mais, validação declarativa em interfaces sem boilerplate.</template>
</GlowCard>
<GlowCard size="md">
<template #icon><svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><g fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="2"><rect width="18" height="11" x="3" y="11" rx="2" ry="2"/><path d="M7 11V7a5 5 0 0 1 10 0v4"/></g></svg></template>
<template #title>Crypto nativo</template>
<template #description>SHA-256, Argon2, AES, HMAC, JWT, UUID v7, embutido no runtime, sem pacotes npm.</template>
</GlowCard>
<GlowCard size="md">
<template #icon><svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M14 2v6a2 2 0 0 0 .245.96l5.51 10.08A2 2 0 0 1 18 22H6a2 2 0 0 1-1.755-2.96l5.51-10.08A2 2 0 0 0 10 8V2M6.453 15h11.094M8.5 2h7"/></svg></template>
<template #title>Testes integrados</template>
<template #description><code>describe</code>, <code>it</code> e <code>expect</code> do <code>tyrus:test</code> em arquivos <code>*.test.tyr</code>, teste seu código sem instalar framework.</template>
</GlowCard>
</div>
</section>

<section class="tyrus-home-section tyrus-home-split">
<div>
<p class="tyrus-home-eyebrow">Feedback de segurança enquanto você digita</p>
<h2>Erros fazem parte da experiência do produto.</h2>
<p>Diagnósticos do compilador e do linter passam pela mesma análise usada pela CLI e pelo Language Server, então terminal e editor concordam sobre o que está errado e como corrigir.</p>
</div>
<div>

::: danger error
<!-- @include: ../.fragments/home/type-error.md -->
:::

</div>
</section>

<section class="tyrus-home-section tyrus-home-split">
<div>
<p class="tyrus-home-eyebrow">Comece com um comando</p>

<!-- @include: ../.fragments/home/new-command.md -->

</div>
<div>
<p class="tyrus-home-eyebrow">Execute com um comando</p>

<!-- @include: ../.fragments/home/run-command.md -->

</div>
</section>

<section class="tyrus-home-section">
<p class="tyrus-home-eyebrow">Por que esse nome</p>
<h2>Uma rocha e um deus.</h2>
<p>Tyrus é a grafia em latim de Tiro, a cidade fenícia cujo nome significa "rocha". Tyr é o deus da guerra, da justiça e da coragem na mitologia nórdica.</p>
<p>Mas o nome é a junção das iniciais de <span class="tyrus-home-strong">Ty</span>peScript e <span class="tyrus-home-strong">Rus</span>t.</p>
</section>
