---
title: Serialização de HTML Estático
description: Serialize uma árvore do virtual DOM do tyrus:web para uma string HTML estática com renderToString.
---

# Serialização de HTML Estático

`renderToString` serializa sincronamente uma árvore do virtual DOM em uma string HTML. É útil para snapshots, testes headless e geração de fragmentos estáticos quando o chamador já controla a resposta do documento ao redor. Não é um sistema de renderização no servidor nem de hidratação: não integra com `tyrus:http`, não aguarda recursos, não emite marcadores de hidratação nem associa comportamento a nós DOM existentes.

<SignatureBlock label="Assinatura">renderToString(vnode: VNode) -&gt; string</SignatureBlock>

## Uso

Passe qualquer VNode ou árvore de componentes diretamente para `renderToString`:

```tyrus
import { renderToString } from "tyrus:web";

interface HeaderProps {
    title: string;
}

export const PageHeader = (props: HeaderProps) => {
    return (
        <header class="app-header">
            <h1>{props.title}</h1>
            <p>Static HTML fragment</p>
        </header>
    );
};

export const generateHtml = (): string => {
    return renderToString(<PageHeader title="Welcome to Tyrus" />);
};
```

## Comportamento e limites

1. **Formatação de Tags e Elementos Void**: produz corretamente tags auto-fechadas para elementos void (`<input>`, `<img>`, `<hr>`) e tags de fechamento para contêineres.
2. **Escapamento de Atributos e Textos**: protege contra injeções escapando valores dinâmicos de atributos e conteúdos textuais.
3. **Avaliação Síncrona de Controle de Fluxo**: avalia `<Show>`, `<For>`, `<Switch>`, `<Match>` e `<ErrorBoundary>` com seus valores atuais. `<Suspense>` serializa os filhos imediatamente e não aguarda recursos pendentes.
4. **Sem Dependência do Navegador para Serializar**: o serializador não exige DOM, mas o ciclo de vida do navegador e a hidratação estão fora desta API.

## Referência da API

| Função | Assinatura | Descrição |
|--------|------------|-----------|
| `renderToString` | `(vnode: VNode) => string` | Serializa sincronamente uma árvore de componentes do virtual DOM em uma string HTML, sem tratamento de requisições do servidor ou hidratação. |
