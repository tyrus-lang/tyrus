---
title: Router e Routes
description: Contêiner declarativo de roteamento para aplicações de página única (SPA).
---

# Router e Routes

`Router` e `Routes` formam a base para o roteamento em aplicações de página única (Single Page Application - SPA) no `tyrus:web`.

<SignatureBlock label="Assinatura">Router(props: any, ...children: VNode[])
Routes(props: any, ...children: VNode[])</SignatureBlock>

## Visão Geral

- `<Router>` configura os ouvintes do histórico do navegador (`popstate` e `hashchange`). Ele suporta navegação pelo histórico HTML5 padrão (`pushState`) bem como roteamento baseado em hash (`#/rota`) para visualização de arquivos locais.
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

A correspondência usa o caminho normalizado: barras repetidas e finais são reduzidas, enquanto query strings e fragmentos continuam disponíveis por `location()`, mas não afetam a correspondência. Segmentos dinâmicos são decodificados por percentual; um escape malformado é tratado como ausência de correspondência, permitindo que uma rota wildcard exiba a página de não encontrado sem lançar erro. Ao mudar de rota, o owner do componente anterior é descartado antes da renderização do próximo. Elementos de layout persistentes fora de `<Routes>` (como o `<Header>` ou uma barra lateral de navegação) permanecem montados e mantêm seu estado interno durante as transições de página.
