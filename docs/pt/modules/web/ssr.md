---
title: Renderização no Servidor
description: Renderize árvores de componentes do virtual DOM para strings HTML estáticas com renderToString em tyrus:web.
---

# Renderização no Servidor (SSR)

`renderToString` transforma árvores do virtual DOM, componentes reativos e estruturas de controle de fluxo em strings HTML estáticas. É ideal para geração do lado do servidor, pré-renderização, otimização para motores de busca (SEO) ou testes em ambientes headless.

<SignatureBlock label="Assinatura">renderToString(vnode: VNode) -&gt; string</SignatureBlock>

## Uso

Passe qualquer VNode ou árvore de componentes diretamente para `renderToString`:

```tyrus
import { renderToString, VNode } from "tyrus:web";

interface HeaderProps {
    title: string;
}

export const PageHeader = (props: HeaderProps): VNode => {
    return (
        <header class="app-header">
            <h1>{props.title}</h1>
            <p>Static server-rendered layout</p>
        </header>
    );
};

export const generateHtml = (): string => {
    return renderToString(<PageHeader title="Welcome to Tyrus" />);
};
```

## Recursos

1. **Formatação de Tags e Elementos Void**: produz corretamente tags auto-fechadas para elementos void (`<input>`, `<img>`, `<hr>`) e tags de fechamento para contêineres.
2. **Escapamento de Atributos e Textos**: protege contra injeções escapando valores dinâmicos de atributos e conteúdos textuais.
3. **Avaliação de Controle de Fluxo**: resolve componentes `<Show>`, `<For>`, `<Switch>`, `<Match>`, `<ErrorBoundary>` e `<Suspense>` para suas saídas renderizadas imediatas.
4. **Zero Dependência do Navegador**: executa em ambientes de servidor headless, pipelines CLI e navegadores.

## Referência da API

| Função | Assinatura | Descrição |
|--------|------------|-----------|
| `renderToString` | `(vnode: VNode) => string` | Serializa uma árvore de componentes do virtual DOM em uma string HTML. |
