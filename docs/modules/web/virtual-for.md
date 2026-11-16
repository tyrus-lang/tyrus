---
title: Virtualized Lists
description: A `<VirtualFor>` renders only the visible portion of a large collection, plus a configurable overscan. Rows must have a fixed positive height so the spacer geometry remains exact while scrolling.
---

# Virtualized Lists

A `<VirtualFor>` renders only the visible portion of a large collection, plus a configurable overscan. Rows must have a fixed positive height so the spacer geometry remains exact while scrolling.

Use `keyBy` to give every row a stable identity. The value must be an own property containing a unique string or finite number. Invalid dimensions, missing keys, duplicate keys, and a missing render function are reported as runtime errors.

This first version supports fixed-height rows and a fixed viewport height. For variable-height content, use `<For>` or measure and normalize row heights before rendering. The component uses the browser scroll container and does not install timers or global listeners.

The example below keeps only a small window of 10,000 records in the DOM. The callback receives the original collection index, including after scrolling.

```tyr
import { VirtualFor, VirtualForProps } from "tyrus:web";

type Row = { id: i32, label: string };
const rows: Row[] = [{ id: 0, label: "Record 0" }, { id: 1, label: "Record 1" }];

export const LargeList = () => (
    <VirtualFor each={rows} itemHeight={36} height={360} overscan={4} keyBy="id" aria-label="Records">
        {(row: Row, index: usize) => <div class="row">{index}: {row.label}</div>}
    </VirtualFor>
);
```

`VirtualForProps` describes the component properties. `itemHeight` and `height` must be positive safe integers in pixels, and `overscan` must be an integer from 0 to 1000. The scroll container is a keyboard-focusable region.
