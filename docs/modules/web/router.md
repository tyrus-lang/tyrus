---
title: Router and Routes
description: Declarative client-side Single Page Application routing container.
---

# Router and Routes

`Router` and `Routes` provide the foundation for client-side Single Page Application (SPA) routing in `tyrus:web`.

<SignatureBlock label="Signature">Router(props: any, ...children: VNode[]): VNode
Routes(props: any, ...children: VNode[]): VNode</SignatureBlock>

## Overview

- `<Router>` sets up browser history listeners (`popstate` and `hashchange`). It supports standard HTML5 history navigation (`pushState`) as well as hash-based routing (`#/path`) for local file previews.
- `<Routes>` inspects the reactive path signal and surgically renders whichever nested [`<Route>`](./route.md) matches the current location.

## Usage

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

Persistent layout elements outside `<Routes>` (such as `<Header>` or a navigation sidebar) remain mounted and retain their internal state across page transitions.
