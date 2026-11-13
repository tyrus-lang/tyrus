---
title: useParams e useLocation
description: Acesse parâmetros dinâmicos de rota e localização do navegador no tyrus:web.
---

# useParams e useLocation

`useParams` e `useLocation` oferecem acesso reativo aos parâmetros de URL, caminho atual, queries de busca e identificadores de fragmento hash.

<SignatureBlock label="Assinatura">useParams(): Signal&lt;any&gt;
useLocation(): LocationInfo</SignatureBlock>

## useParams

`useParams` retorna um sinal reativo contendo os parâmetros dinâmicos capturados pela [`<Route>`](./route.md) ativa:

```tyrus
import { useParams } from "tyrus:web";

export const ItemDetail = () => {
    const params = useParams();

    return (
        <div>
            <h2>Item ID: {params().id}</h2>
        </div>
    );
};
```

Sempre que o parâmetro na URL for alterado, qualquer expressão que leia `params()` é atualizada automaticamente.

## useLocation

`useLocation` retorna acessores reativos para inspeção da URL ativa:

```tyrus
import { useLocation } from "tyrus:web";

export const Breadcrumbs = () => {
    const loc = useLocation();

    return (
        <div class="breadcrumbs">
            <span>Path: {loc.pathname}</span>
            <span>Search: {loc.search()}</span>
            <span>Hash: {loc.hash()}</span>
        </div>
    );
};
```
