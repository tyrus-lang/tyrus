---
title: Documentação em Português Brasileiro
description: Documentação da linguagem rsts em português brasileiro.
layout: home
hero:
  text: '<span class="hero-line">Sintaxe TypeScript.</span><span class="hero-line">Semântica Rust.</span>'
  image:
    src: /rsts-logo.png
    alt: Logotipo do rsts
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

<section class="rsts-home-section rsts-home-split">
<div>
<p class="rsts-home-eyebrow">Linguagem backend compilada para times TypeScript</p>
<h2>Escreva código familiar. Entregue services nativos.</h2>
<p>rsts mantém a forma de sintaxe que desenvolvedores TypeScript já conhecem e adiciona execução nativa, semântica de memória determinística, diagnósticos precisos e tooling focado em backend.</p>
<div class="rsts-home-metrics">
<span><strong>Sem Garbage Collector</strong><small>ownership e borrowing</small></span>
<span><strong>Sem Node.js</strong><small>módulos nativos de runtime</small></span>
<span><strong>LSP first</strong><small>inteligência compartilhada de editor</small></span>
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
<p class="rsts-home-eyebrow">Uma toolchain de linguagem, não só um parser</p>
<div class="rsts-home-grid">
<a class="rsts-home-card" href="/pt/language/types"><strong>Tipos que compilam para código nativo</strong><span>Larguras numéricas primitivas, valores opcionais, interfaces, arrays, tuplas, unions e assinaturas de função.</span></a>
<a class="rsts-home-card" href="/pt/language/errors"><strong>Diagnósticos feitos para ação</strong><span>Códigos estáveis, ranges precisos, help, exemplos de falha de runtime e Quick Fixes no editor.</span></a>
<a class="rsts-home-card" href="/pt/tooling/vscode"><strong>VS Code movido pelo LSP</strong><span>Completion, hover, signature help, inlay hints, semantic tokens, warnings, erros e code actions.</span></a>
<a class="rsts-home-card" href="/pt/tooling/linter"><strong>Lint de arquitetura de API</strong><span>Regras para controllers, services, repositories, status codes, match exaustivo, código não usado e fixes seguros.</span></a>
</div>
</section>

<section class="rsts-home-section rsts-home-split">
<div>
<p class="rsts-home-eyebrow">Feedback de segurança enquanto você digita</p>
<h2>Erros fazem parte da experiência do produto.</h2>
<p>Diagnósticos do compilador e do linter passam pela mesma análise usada pela CLI e pelo Language Server, então terminal e editor concordam sobre o que está errado e como corrigir.</p>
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
<p class="rsts-home-eyebrow">Comece com um comando</p>

```bash
rsts new service --target api
cd service
rsts run
```

</section>
