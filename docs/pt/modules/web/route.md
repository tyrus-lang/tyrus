---
title: Route
description: Declare padrões de caminho de URL e componentes de visão associados.
---

# Route

`<Route>` declara um padrão de rota e associa uma função componente ou elemento de virtual DOM para renderização quando o caminho do navegador corresponder ao padrão.

<SignatureBlock label="Assinatura">Route(props: RouteProps)</SignatureBlock>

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
    const id: string = params?.get("id") ?? "unknown";
    return (
        <div>
            <h1>User Profile #{id}</h1>
        </div>
    );
};
```

### Rota Curinga de Fallback

Use `*` para capturar qualquer rota que não tenha correspondido a um padrão anterior, comumente utilizado para páginas de erro 404:

```tyrus
<Route path="*" component={NotFoundPage} />
```

## Chunks por Rota

Builds web emitem cada módulo importado que exporta um componente usado por uma rota como um chunk JavaScript separado. O componente da rota e sua folha de estilos com escopo correspondente são carregados na primeira renderização; a tela inicial mostra um estado de carregamento e uma falha no download mostra um botão para tentar novamente. Módulos compartilhados e o runtime reativo permanecem em `app.js`, e os chunks de rota importam os símbolos compartilhados desse arquivo de entrada. Os arquivos gerados são gravados em `target/web/chunks/` e `dist/chunks/`; `module-graph.json` lista cada chunk e folha de estilos. Os nomes dos chunks incluem uma impressão digital do conteúdo, então alterações no código ou nos estilos da rota geram novas URLs.

Essa divisão é automática para referências `component={...}` em rotas que apontam para exports de módulos Tyrus importados. Componentes inline, `element={...}` e imports que não sejam de rotas permanecem no bundle inicial.

Use `<Link to="/reports" prefetch={true}>Reports</Link>` ou a mesma propriedade em `<NavLink>` para iniciar o carregamento do chunk correspondente quando o ponteiro passar sobre o link ou quando ele receber foco pelo teclado. O pré-carregamento é opcional; sem a propriedade, o código da rota só é baixado quando ela é renderizada. Pré-carregamento e navegação simultâneos compartilham o mesmo carregamento em andamento.

```tyrus
import { Link } from "tyrus:web";

export const ReportsLink = () => <Link to="/reports" prefetch={true}>Reports</Link>;
```

## Verificação de Integração no Navegador

Depois de compilar a aplicação de exemplo em `../tyrus-web`, execute `npm run web:browser:test` no repositório Tyrus. A verificação requer Google Chrome ou Chromium (defina `CHROME_BIN` se o executável não estiver no `PATH`) e valida atualizações do DOM dirigidas por signal, o descarte e a remontagem do owner de rota, o isolamento dos chunks iniciais, o reaproveitamento do prefetch, falhas recuperáveis de download e novas tentativas, além da janela separada do inspetor de desenvolvimento. Quando o bundle inclui instrumentação de desenvolvimento, também verifica se source maps mapeiam o bundle principal e um chunk de rota para arquivos Tyrus.
