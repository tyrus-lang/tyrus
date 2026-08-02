---
title: notify
description: Show a native desktop notification through the native tyrus:os module.
---

# notify

`notify` shows a native desktop notification.

<!-- @include: ../../.fragments/modules/os/usage-notify.md -->

## Signature

```tyrus
notify(title: string, body: string, options?: NotifyOptions): void
```

`options` defaults to the platform's own defaults for every field when omitted. See [Interfaces and Enums](./types.md) for `NotifyOptions`'s fields and `NotifyUrgency`'s members.

::: tip No display server, no notification
On a headless machine (a CI runner, a container, a server with no desktop session) this is a silent no-op rather than an error — there is no notification daemon to show anything.
:::
