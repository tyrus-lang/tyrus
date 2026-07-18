---
title: Documentação em Português Brasileiro
description: Documentação da linguagem Tyrus em português brasileiro.
layout: home
hero:
  text: '<span class="hero-line">Sintaxe TypeScript.</span><span class="hero-line">Semântica Rust.</span>'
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
<div class="tyrus-home-metrics">
<span><strong>Sem Garbage Collector</strong><small>ownership e borrowing</small></span>
<span><strong>Sem Node.js</strong><small>módulos nativos de runtime</small></span>
<span><strong>LSP first</strong><small>inteligência compartilhada de editor</small></span>
</div>
</div>
<div>

<!-- @include: ../.fragments/home/http-controller.md -->

</div>
</section>

<section class="tyrus-home-section">
<p class="tyrus-home-eyebrow">Uma toolchain de linguagem, não só um parser</p>
<div class="tyrus-home-grid">
<a class="tyrus-home-card" href="/pt/language/types"><strong>Tipos que compilam para código nativo</strong><span>Larguras numéricas primitivas, valores opcionais, interfaces, arrays, tuplas, unions e assinaturas de função.</span></a>
<a class="tyrus-home-card" href="/pt/language/errors"><strong>Diagnósticos feitos para ação</strong><span>Códigos estáveis, ranges precisos, help, exemplos de falha de runtime e Quick Fixes no editor.</span></a>
<a class="tyrus-home-card" href="/pt/tooling/vscode"><strong>VS Code movido pelo LSP</strong><span>Completion, hover, signature help, inlay hints, semantic tokens, warnings, erros e code actions.</span></a>
<a class="tyrus-home-card" href="/pt/tooling/linter"><strong>Lint de arquitetura de API</strong><span>Regras para controllers, services, repositories, status codes, match exaustivo, código não usado e fixes seguros.</span></a>
</div>
</section>

<section class="tyrus-home-section tyrus-home-split">
<div>
<p class="tyrus-home-eyebrow">Pattern matching exaustivo</p>
<h2>Combine qualquer forma. Estreite cada branch.</h2>
<p>Unions marcadas e <code>match</code> / <code>when</code> com guard clauses dão controle Rust-grade em sintaxe TypeScript. O compilador garante que toda variante é tratada e estreita os tipos em cada ramo.</p>
</div>
<div>

<!-- @include: ../.fragments/home/pattern-matching.md -->

</div>
</section>

<section class="tyrus-home-section tyrus-home-split tyrus-home-split--reversed">
<div>
<p class="tyrus-home-eyebrow">Sem null. Sem undefined. Só <code>T?</code></p>
<h2>Ausência é um estado, não um valor.</h2>
<p>Um <code>return;</code> vazio produz ausência. <code>?. </code> e <code>??</code> propagam de forma segura. O compilador força você a tratar o caso ausente antes que o valor chegue em produção — sem surpresas em runtime.</p>
</div>
<div>

<!-- @include: ../.fragments/home/optionals.md -->

</div>
</section>

<section class="tyrus-home-section tyrus-home-split">
<div>
<p class="tyrus-home-eyebrow">Operador pipe</p>
<h2>Dados fluem de cima para baixo.</h2>
<p>O operador <code>|&gt;</code> encadeia valores em cadeias de função. O token <code>%</code> permite posicionar o valor pipeado exatamente onde ele deve ficar — sem variáveis intermediárias, sem aninhamento.</p>
</div>
<div>

<!-- @include: ../.fragments/home/pipe-operator.md -->

</div>
</section>

<section class="tyrus-home-section">
<p class="tyrus-home-eyebrow">Superpoderes da linguagem</p>
<div class="tyrus-home-grid">
<a class="tyrus-home-card" href="/pt/language/type-utilities"><strong>Programação em nível de tipo</strong><span>Tipos condicionais, <code>infer</code>, <code>ReturnType</code>, <code>Partial</code>, <code>Omit</code> e <code>Record</code> — a álgebra completa de tipos TypeScript, compilada para nativo.</span></a>
<a class="tyrus-home-card" href="/pt/language/validators"><strong>Decorators de validação</strong><span><code>@email</code>, <code>@min</code>, <code>@regex</code>, <code>@unique</code> e mais — validação declarativa em interfaces sem boilerplate.</span></a>
<a class="tyrus-home-card" href="/pt/language/crypto"><strong>Crypto nativo</strong><span>SHA-256, Argon2, AES, HMAC, JWT, UUID v7 — embutido no runtime, sem pacotes npm.</span></a>
<a class="tyrus-home-card" href="/pt/language/testing"><strong>Testes integrados</strong><span>Atributos <code>@test</code>, <code>assert</code>, <code>assertEqual</code> — teste seu código sem instalar framework.</span></a>
</div>
</section>

<section class="tyrus-home-section tyrus-home-split">
<div>
<p class="tyrus-home-eyebrow">Feedback de segurança enquanto você digita</p>
<h2>Erros fazem parte da experiência do produto.</h2>
<p>Diagnósticos do compilador e do linter passam pela mesma análise usada pela CLI e pelo Language Server, então terminal e editor concordam sobre o que está errado e como corrigir.</p>
</div>
<div>

<!-- @include: ../.fragments/home/type-error.md -->

</div>
</section>

<section class="tyrus-home-section">
<p class="tyrus-home-eyebrow">Comece com um comando</p>

<!-- @include: ../.fragments/home/new-command.md -->

</section>
