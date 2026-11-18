---
title: Router e Routes
description: Contêiner declarativo de roteamento para aplicações de página única (SPA).
---

# Router e Routes

`Router` e `Routes` formam a base para o roteamento em aplicações de página única (Single Page Application - SPA) no `tyrus:web`.

<SignatureBlock label="Assinatura">Router(props: { base?: string }, ...children: VNode[])
Routes(props: any, ...children: VNode[])</SignatureBlock>

## Visão Geral

- `<Router>` configura os ouvintes do histórico do navegador (`popstate` e `hashchange`). Ele suporta navegação pelo histórico HTML5 padrão (`pushState`) bem como roteamento baseado em hash (`#/rota`) para visualização de arquivos locais. Defina a propriedade opcional `base` quando a aplicação for publicada sob um prefixo de URL; as declarações de rotas e destinos de `Link` continuam relativos à raiz da aplicação.
- `<Routes>` inspeciona o sinal reativo do caminho atual e renderiza o [`<Route>`](./route.md) correspondente. Ao descartar a subárvore proprietária do roteador, os listeners de `popstate` e `hashchange` são removidos quando o último roteador ativo desaparece.

## Uso

```tyrus
import { Router, Routes, Route } from "tyrus:web";
import { Header } from "./components/Header";
import { HomePage } from "./pages/HomePage";
import { AboutPage } from "./pages/AboutPage";
import { NotFoundPage } from "./pages/NotFoundPage";

export const App = () => {
    return (
        <Router>
            <div class="layout">
                <Header />
                <main class="main-content">
                    <Routes>
                        <Route path="/" component={HomePage} />
                        <Route path="/about" component={AboutPage} />
                        <Route path="*" component={NotFoundPage} />
                    </Routes>
                </main>
            </div>
        </Router>
    );
};
```

A correspondência usa o caminho normalizado: barras repetidas e finais são reduzidas, enquanto query strings e fragmentos continuam disponíveis por `location()`, mas não afetam a correspondência. Segmentos dinâmicos são decodificados por percentual; um escape malformado é tratado como ausência de correspondência, permitindo que uma rota wildcard exiba a página de não encontrado sem lançar erro. Um wildcard terminal (`*`) corresponde a zero ou mais segmentos e disponibiliza o restante decodificado em `params["*"]`. `navigate` cria entradas no histórico do navegador, e voltar/avançar atualiza a rota ativa preservando query strings e fragmentos para `location()`. Ao mudar de rota, o owner do componente anterior é descartado antes da renderização do próximo. Elementos de layout persistentes fora de `<Routes>` (como o `<Header>` ou uma barra lateral de navegação) permanecem montados e mantêm seu estado interno durante as transições de página.

## Rotas Aninhadas

Aninhe elementos `<Route>` para compor layouts em vários níveis. Cada layout pai renderiza `<Outlet />` no local em que o filho ativo deve aparecer. A rota correspondente mais profunda é renderizada dentro do outlet de cada ancestral, e cada componente de rota recebe os parâmetros combinados capturados pela cadeia correspondente.

```tyrus
import { Outlet, Route, Routes } from "tyrus:web";
import { ProjectPage } from "./pages/ProjectPage";
import { TaskPage } from "./pages/TaskPage";

const OrganizationLayout = () => <section><Outlet /></section>;
const ProjectLayout = () => <article><Outlet /></article>;

export const OrganizationRoutes = () => (
    <Routes>
        <Route path="/orgs/:orgId" component={OrganizationLayout}>
            <Route path="projects/:projectId" component={ProjectLayout}>
                <Route path="tasks/:taskId" component={TaskPage} />
            </Route>
        </Route>
    </Routes>
);
```

Caminhos de rotas aninhadas são relativos ao caminho do pai; caminhos iniciados com `/` continuam absolutos. Um pai sem filho correspondente ainda pode corresponder ao próprio caminho exato. Ao mudar a cadeia ativa, os owners dos componentes da cadeia anterior são descartados e novos owners são criados para a cadeia atual. `renderToString` serializa outlets aninhados como HTML estático e não os hidrata no navegador.
