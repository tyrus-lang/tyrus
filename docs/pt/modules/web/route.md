---
title: Route
description: Declare padrões de caminho de URL e componentes de visão associados.
---

# Route

`<Route>` declara um padrão de rota e associa uma função componente ou elemento de virtual DOM para renderização quando o caminho do navegador corresponder ao padrão.

<SignatureBlock label="Assinatura">Route(props: RouteProps): VNode</SignatureBlock>

`<Route>` foi projetado para ser colocado diretamente como filho de [`<Routes>`](./router.md).

## RouteProps

| Propriedade | Tipo | Descrição |
|-------------|------|-----------|
| `path` | `string` | O padrão de caminho da URL a ser correspondido (ex: `"/"`, `"/users"`, `"/users/:id"` ou `"*"`). |
| `component` | `unknown?` | Função componente a ser instanciada quando a rota estiver ativa. |
| `element` | `unknown?` | Função componente ou elemento JSX a ser renderizado quando ativo. |

## Padrões de Caminho

### Correspondência Exata

```tyrus
<Route path="/" component={HomePage} />
<Route path="/dashboard" component={DashboardPage} />
```

### Parâmetros Dinâmicos

Use dois-pontos (`:nomeParam`) para capturar segmentos dinâmicos da URL:

```tyrus
<Route path="/users/:id" component={UserProfilePage} />
```

Dentro de `UserProfilePage`, acesse o parâmetro capturado via [`params()`](./router-primitives.md) ou pela propriedade `params` de `RouteProps`:

```tyrus
import { RouteProps } from "tyrus:web";

export const UserProfilePage = ({ params }: RouteProps) => {
    return (
        <div>
            <h1>User Profile #{params.id}</h1>
        </div>
    );
};
```

### Rota Curinga de Fallback

Use `*` para capturar qualquer rota que não tenha correspondido a um padrão anterior, comumente utilizado para páginas de erro 404:

```tyrus
<Route path="*" component={NotFoundPage} />
```
