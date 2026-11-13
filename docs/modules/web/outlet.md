---
title: Outlet
description: Render matched nested route content in persistent layouts.
---

# Outlet

`<Outlet />` marks the insertion point where nested route branches render inside a persistent parent layout component.

<SignatureBlock label="Signature">Outlet(): VNode</SignatureBlock>

When building nested layouts, `<Outlet />` allows the enclosing layout (such as a sidebar, dashboard header, or breadcrumbs) to stay rendered while child routes update dynamically within the outlet slot.

## Usage

```tyrus
import { Outlet } from "tyrus:web";
import { Sidebar } from "./Sidebar";

export const DashboardLayout = () => {
    return (
        <div class="dashboard-shell">
            <Sidebar />
            <div class="dashboard-content">
                <Outlet />
            </div>
        </div>
    );
};
```
