---
title: params e location
description: Acesso a parametros dinamicos de rota e localizacao do navegador via signals no tyrus:web.
---

# params e location

`params` e `location` oferecem acesso reativo aos parametros de URL, caminho atual, queries de busca e identificadores de fragmento hash utilizando signals puros.

<SignatureBlock label="Assinatura">params(): Signal&lt;any&gt;
location(): LocationInfo</SignatureBlock>

## params

`params` retorna um sinal reativo contendo os parametros dinamicos capturados pela [`<Route>`](./route.md) ativa:

```tyrus
import { params } from "tyrus:web";

export const ItemDetail = () => {
    const routeParams = params();

    return (
        <div>
            <h2>Item ID: {routeParams().id}</h2>
        </div>
    );
};
```

Sempre que o parametro da URL mudar, qualquer expressao que leia `routeParams()` sera atualizada automaticamente.

## location

`location` retorna acessores reativos para inspecao da URL ativa:

```tyrus
import { location } from "tyrus:web";

export const Breadcrumbs = () => {
    const loc = location();

    return (
        <div class="breadcrumbs">
            <span>Path: {loc.pathname}</span>
            <span>Search: {loc.search()}</span>
            <span>Hash: {loc.hash()}</span>
        </div>
    );
};
```
