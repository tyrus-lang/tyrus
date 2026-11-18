---
title: Router and Routes
description: Declarative client-side Single Page Application routing container.
---

# Router and Routes

`Router` and `Routes` provide the foundation for client-side Single Page Application (SPA) routing in `tyrus:web`.

<SignatureBlock label="Signature">Router(props: { base?: string }, ...children: VNode[])
Routes(props: any, ...children: VNode[])</SignatureBlock>

## Overview

- `<Router>` sets up browser history listeners (`popstate` and `hashchange`). It supports standard HTML5 history navigation (`pushState`) as well as hash-based routing (`#/path`) for local file previews. Set the optional `base` prop when the application is deployed below a URL prefix; route declarations and `Link` destinations stay relative to the application root.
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

Route matching uses the normalized pathname: repeated and trailing slashes are collapsed, while query strings and fragments remain available through `location()` but do not affect matching. Dynamic segments are percent-decoded; a malformed escape is treated as a non-match, so a wildcard route can render its not-found view without throwing. A terminal wildcard (`*`) matches zero or more path segments and exposes the decoded remainder as `params["*"]`. `navigate` writes browser history entries, and back/forward navigation updates the active route while preserving query and fragment values for `location()`. Changing routes disposes the previous route component owner before rendering the next one. Persistent layout elements outside `<Routes>` (such as `<Header>` or a navigation sidebar) remain mounted and retain their internal state across page transitions.

## Nested Routes

Nest `<Route>` elements to compose layouts at multiple levels. Each parent layout renders `<Outlet />` where its active child should appear. The deepest matching route renders inside each ancestor outlet, and each route component receives the merged parameters captured by the matched chain.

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

Nested route paths are relative to their parent path; paths beginning with `/` remain absolute. A parent without a matching child can still match its own exact path. Changing the active chain disposes route component owners from the old chain and creates owners for the new chain. `renderToString` serializes nested outlets as static HTML and does not hydrate them in the browser.
