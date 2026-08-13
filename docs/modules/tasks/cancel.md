---
title: cancel
description: Cooperatively cancel a pending Promise through tyrus:tasks.
---

# cancel

`cancel` cooperatively changes a pending Promise to the cancelled state.

<SignatureBlock>cancel&lt;T&gt;(promise: Promise&lt;T&gt;, reason: string): boolean</SignatureBlock>



<!-- @include: ../../.fragments/modules/tasks/cancel.md -->
It returns `true` only for the call that performs the transition; awaiting the cancelled Promise propagates `reason` through the normal asynchronous error path.
