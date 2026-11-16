---
title: Router and Routes
description: Declarative client-side Single Page Application routing container.
---

# Router and Routes

`Router` and `Routes` provide the foundation for client-side Single Page Application (SPA) routing in `tyrus:web`.

<SignatureBlock label="Signature">Router(props: any, ...children: VNode[])
Routes(props: any, ...children: VNode[])</SignatureBlock>

## Overview

- `<Router>` sets up browser history listeners (`popstate` and `hashchange`). It supports standard HTML5 history navigation (`pushState`) as well as hash-based routing (`#/path`) for local file previews.
- `<Routes>` inspects the reactive path signal and renders the matching nested [`<Route>`](./route.md). When the owning router subtree is disposed, its `popstate` and `hashchange` listeners are removed after the last active router is gone.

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

Route matching uses the normalized pathname: repeated and trailing slashes are collapsed, while query strings and fragments remain available through `location()` but do not affect matching. Dynamic segments are percent-decoded; a malformed escape is treated as a non-match, so a wildcard route can render its not-found view without throwing. Changing routes disposes the previous route component owner before rendering the next one. Persistent layout elements outside `<Routes>` (such as `<Header>` or a navigation sidebar) remain mounted and retain their internal state across page transitions.
