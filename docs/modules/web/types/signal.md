---
title: Type Signal
description: Generic reactive value type returned by `signal`.
---

# Signal

`Signal<T>` is the type of the value returned first by `signal`. It is the value type `T` itself: read the signal by name, without calling it, and a read inside a reactive computation subscribes that computation.



<!-- @include: ../../../.fragments/modules/web/types/signal.md -->
