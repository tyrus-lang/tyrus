---
title: userInfo
description: Read the active user's login, home directory, and shell through the native tyrus:os module.
---

# userInfo

`userInfo` returns the active user's login, home directory, and shell in one call, as a native `UserInfo`.

<!-- @include: ../../.fragments/modules/os/usage-user-info.md -->

## Signature

```tyrus
userInfo(): UserInfo
```

See [Interfaces and Enums](./types.md) for `UserInfo`'s fields.
