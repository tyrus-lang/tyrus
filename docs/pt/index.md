---
title: Documentação em Português Brasileiro
description: Documentação inicial da linguagem rsts em português brasileiro.
layout: home
hero:
  text: '<span class="hero-line">Sintaxe TypeScript.</span><span class="hero-line">Semântica Rust.</span>'
  image:
    src: /rsts-logo.png
    alt: Logotipo do rsts
  actions:
    - theme: brand
      text: Ler a Documentação
      link: /pt/guide/getting-started
    - theme: alt
      text: Exemplos de Runtime
      link: /pt/api-examples
features:
  - title: Sintaxe familiar
    details: Sintaxe inspirada em TypeScript com compilação nativa.
  - title: Semântica inspirada em Rust
    details: Verificações em tempo de compilação para ownership, nullability e fluxo de controle.
  - title: Foco em backend
    details: Direção integrada para APIs HTTP, ferramentas e módulos nativos de runtime.
---

<div class="vp-doc">

## rsts em Ação

::: code-group

```rsts [Função]
function add(left: i32, right: i32): i32 {
    return left + right;
}
```

```rsts [Opcional]
const name: string? = getName();
const label: string = name ?? "anonymous";
```

```rsts [Interface]
interface User {
    id: i32;
    email: string;
}
```

:::

</div>
