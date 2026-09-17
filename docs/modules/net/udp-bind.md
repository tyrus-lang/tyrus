---
title: udpBind
description: Bind an asynchronous UDP socket.
---

# udpBind

`udpBind` binds a local UDP socket and returns an explicit `UdpSocket` handle.

The returned socket can send and receive datagrams asynchronously. The handle must be closed when it is no longer needed.

<SignatureBlock>udpBind(address: string): Promise&lt;UdpSocket&gt; throws NetError</SignatureBlock>

<!-- @include: ../../.fragments/modules/net/udp-bind/udpbind.md -->

## Error Handling

::: danger error
<!-- @include: ../../.fragments/modules/net/udp-bind/error-handling.md -->
:::

Binding failures reject with `ERR_NET_INVALID_ADDRESS`, `ERR_NET_PERMISSION`, or another dedicated `ERR_NET_*` code.
