---
title: parseSocketAddress
description: Parse an IPv4 or IPv6 socket address without performing I/O.
---

# parseSocketAddress

`parseSocketAddress` parses an address and port, including bracketed IPv6 notation.

The function validates the complete input without opening a socket. Invalid text produces an absent optional value.

<SignatureBlock>parseSocketAddress(value: string): SocketAddress?</SignatureBlock>

```tyrus
import { SocketAddress, parseSocketAddress } from "tyrus:net";

const address: SocketAddress? = parseSocketAddress("[2001:db8::10]:443");
if (address) {
    console.log(address.port); // 443
}
```

## Error Handling

::: danger error
```tyrus
import { parseSocketAddress } from "tyrus:net";

const address = parseSocketAddress("127.0.0.1:99999");
console.log(address ?? "missing"); // "missing"
```
:::

Invalid ports and malformed addresses produce the absent optional result; this function does not throw `NetError`.
