---
title: Route
description: Declare URL path patterns and associated view components.
---

# Route

`<Route>` declares a route pattern and assigns a component or virtual DOM element to render when the browser location matches the pattern.

<SignatureBlock label="Signature">Route(props: RouteProps)</SignatureBlock>

`<Route>` is designed to be placed directly as a child of [`<Routes>`](./router.md).

## RouteProps

| Prop | Type | Description |
|------|------|-------------|
| `path` | `string` | The URL path pattern to match against (e.g. `"/"`, `"/users"`, `"/users/:id"`, or `"*"`). |
| `component` | `unknown?` | Component function to instantiate when the route is active. |
| `element` | `unknown?` | Component function or JSX element to render when active. |

## Path Patterns

### Exact Matching

```tyrus
<Route path="/" component={HomePage} />
<Route path="/dashboard" component={DashboardPage} />
```

### Dynamic Parameters

Use a leading colon (`:paramName`) to capture dynamic URL segments:

```tyrus
<Route path="/users/:id" component={UserProfilePage} />
```

Inside `UserProfilePage`, read the captured parameter via [`params()`](./router-primitives.md) or via the `params` prop from `RouteProps`:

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

### Wildcard Fallback

Use `*` to catch any route that did not match an earlier pattern, commonly used for 404 pages:

```tyrus
<Route path="*" component={NotFoundPage} />
```

## Route-Based Chunks

Web builds emit each imported module that exports a component used by a route as a separate JavaScript chunk. The route component and its matching scoped stylesheet load on first render; the initial view shows a loading status, and a failed download shows a retry button. Shared modules and the reactive runtime stay in `app.js`, and route chunks import their shared symbols from that entry. Generated files are written to `target/web/chunks/` and `dist/chunks/`; `module-graph.json` lists each lazy chunk and stylesheet. Chunk filenames include a content fingerprint so changed route code or styles receive new URLs.

This split is automatic for route `component={...}` references to imported Tyrus module exports. Inline components, `element={...}`, and non-route imports remain in the initial bundle.

Use `<Link to="/reports" prefetch={true}>Reports</Link>` or the same prop on `<NavLink>` to start loading a matching route chunk on pointer hover or keyboard focus. Prefetching is opt-in; without the prop, route code is downloaded only when that route renders. Concurrent prefetch and navigation share one in-flight load.

```tyrus
import { Link } from "tyrus:web";

export const ReportsLink = () => <Link to="/reports" prefetch={true}>Reports</Link>;
```

## Browser Integration Check

After building the example application in `../tyrus-web`, run `npm run web:browser:test` from the Tyrus repository. The check requires Google Chrome or Chromium (set `CHROME_BIN` when it is not on `PATH`) and verifies signal-driven DOM updates, route owner disposal and remount, initial chunk isolation, prefetch reuse, recoverable download failure and retry, and the separate development inspector window. When the app bundle includes development instrumentation, it also checks that source maps resolve positions from the app entry and a lazy route chunk to Tyrus files.
