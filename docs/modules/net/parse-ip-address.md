---
title: parseIpAddress
description: Parse an IPv4 or IPv6 address without performing I/O.
---

# parseIpAddress

## Name

`parseIpAddress` parses a textual IPv4 or IPv6 address and returns an `IpAddress?`.

## Description

The function validates the complete input without contacting the network. Invalid text produces an absent optional value.

## Signature

<SignatureBlock>parseIpAddress(value: string): IpAddress?</SignatureBlock>

## Code example

```tyrus
import { IpAddress, parseIpAddress } from "tyrus:net";

const address: IpAddress? = parseIpAddress("192.0.2.10");
if (address) {
    console.log(address.family);
}
```

## Error example

```tyrus
import { parseIpAddress } from "tyrus:net";

const address = parseIpAddress("not-an-ip");
console.log(address ?? "missing");
```

Invalid input is represented by the absent optional result; this function does not throw `NetError`.
