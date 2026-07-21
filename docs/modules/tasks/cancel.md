---
title: cancel
description: Cooperatively cancel a pending Promise through tyrus:tasks.
---

# cancel

`cancel` cooperatively changes a pending Promise to the cancelled state.

<!-- @include: ../../.fragments/modules/tasks/cancel.md -->

## Signature

```tyrus
cancel<T>(promise: Promise<T>, reason: string): boolean
```

It returns `true` only for the call that performs the transition; awaiting the cancelled Promise propagates `reason` through the normal asynchronous error path.
