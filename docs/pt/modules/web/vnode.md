---
title: VNode
description: Estrutura de nós do Virtual DOM e renderização de componentes em tyrus:web.
---

# VNode

`VNode` (Virtual DOM Node) representa um elemento virtual, nó de texto ou instância de componente em `tyrus:web`. Sempre que você escreve tags JSX ou HTML no código Tyrus, o compilador produz um valor `VNode`.

Componentes de função retornam um `VNode`, que é então passado para [`mount`](./index.md) para renderização no DOM real do navegador.

## Estrutura Interna

O `VNode` é intencionalmente um tipo opaco para o código da aplicação. Você constrói árvores de `VNode` usando a sintaxe padrão JSX/HTML ou helpers como `unsafeRawHtml`, e as entrega ao `mount`.

Internamente, o runtime e o compilador representam um `VNode` com o seguinte layout:

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `tag` | `string` | Nome da tag HTML (como `"div"`, `"button"`, `"main"`), ou um identificador especial para texto e fragmentos. |
| `children` | `VNode[]?` | Lista opcional de nós filhos aninhados. |

Por ser opaco, o código da aplicação não lê nem modifica esses campos diretamente. Isso permite que o reconciliador do runtime e o compilador otimizem a comparação de Virtual DOM, patch de atributos e assinaturas de signals sem vazar detalhes internos de implementação.

## Criando VNodes

### Elementos JSX e Componentes

Cada elemento JSX produz um `VNode`. Como o compilador infere `VNode` automaticamente para funções que retornam JSX ou fragmentos, importar `VNode` ou anotar `: VNode` explicitamente é opcional:

```tyrus
export const Card = () => {
    return (
        <article class="card">
            <h2>Title</h2>
            <p>Card body content</p>
        </article>
    );
};
```

### Fragmentos

Para agrupar elementos irmãos sem criar uma tag envoltória extra no DOM, use a sintaxe de fragmento `<>...</>`. Fragmentos também avaliam para `VNode`:

```tyrus
export const ListItems = () => {
    return (
        <>
            <li>First item</li>
            <li>Second item</li>
        </>
    );
};
```

### HTML Bruto

Quando for necessário injetar HTML sem escape na árvore do Virtual DOM, utilize `unsafeRawHtml`:

```tyrus
import { SafeHtml, sanitizeHtml, unsafeRawHtml } from "tyrus:web";

const safeHtml: SafeHtml = sanitizeHtml("<p>Trusted <strong>HTML</strong></p>");
const markup = unsafeRawHtml(safeHtml);
```

## Exemplo

<!-- @include: ../../../.fragments/modules/web/vnode/example.md -->
