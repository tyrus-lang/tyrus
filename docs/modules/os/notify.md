---
title: notify
description: Show a native desktop notification through the native tyrus:os module.
---

# notify

`notify` shows a native desktop notification.

<SignatureBlock label="Signature">notify(title: string, body: string, options?: NotifyOptions): void</SignatureBlock>



<!-- @include: ../../.fragments/modules/os/usage-notify.md -->
`options` defaults to the platform's own defaults for every field when omitted.

### NotifyOptions Fields

| Field | Type | Meaning |
|-------|------|---------|
| `icon` | `string?` | The name or path of an icon to show alongside the notification. |
| `urgency` | `NotifyUrgency?` | See [NotifyUrgency](#notifyurgency-members). Defaults to `Normal`. |
| `timeout` | `u32?` | How long the notification stays visible, in milliseconds, before the desktop environment dismisses it automatically. |

### NotifyUrgency Members

| Member | Meaning |
|--------|---------|
| `Low` | Low priority, the desktop environment may not show it at all in "do not disturb" mode. |
| `Normal` | Default priority. |
| `Critical` | High priority, some desktop environments keep it on screen until dismissed. |

::: tip No display server, no notification
On a headless machine (a CI runner, a container, a server with no desktop session) this is a silent no-op rather than an error, there is no notification daemon to show anything.
:::
