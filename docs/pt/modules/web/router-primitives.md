---
title: params e location
description: Leia parâmetros de rota e a localização atual de forma reativa no tyrus:web.
---

# params e location

`params` e `location` dão acesso reativo aos parâmetros da rota correspondente e ao caminho, à query e ao fragmento atuais.

<SignatureBlock label="Assinatura">params(): Record&lt;string, string&gt;
location(): LocationInfo</SignatureBlock>

## params

`params` retorna os segmentos capturados pela [`<Route>`](./route.md) correspondente como um `Record<string, string>`, indexado pelo nome do segmento. Indexe-o, `routeParams["id"]`, ou use os métodos de mapa `get`, `has`, `keys` e `size`; um segmento ausente é lido como ausente:

<!-- @include: ../../../.fragments/modules/web/router-primitives/params.md -->

Toda leitura consulta a rota atual, então uma expressão que lê `routeParams` dentro de JSX ou de um `effect` é atualizada automaticamente quando a URL muda.

## location

`location` retorna um [`LocationInfo`](./types/locationinfo.md): `pathname` é o caminho atual da rota, e `search()` e `hash()` retornam a query e o fragmento. Importe `LocationInfo` pelo nome para ler esses membros:

<!-- @include: ../../../.fragments/modules/web/router-primitives/location.md -->

Uma leitura dentro de JSX ou de um `effect` se inscreve na navegação, então os bindings acima são atualizados quando a localização muda.

## useParams e useLocation

`useParams` e `useLocation` são outros nomes para `params` e `location`, com as mesmas assinaturas e o mesmo comportamento reativo.
