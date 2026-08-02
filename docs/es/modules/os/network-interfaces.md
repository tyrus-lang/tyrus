---
title: networkInterfaces
description: Lista las interfaces de red activas y sus direcciones IP locales mediante el módulo nativo tyrus:os.
---

# networkInterfaces

`networkInterfaces` devuelve un `NetworkInterface` por cada dirección IP local encontrada en cada adaptador de red activo — un adaptador con dirección IPv4 e IPv6 aporta dos entradas.

<!-- @include: ../../../.fragments/modules/os/usage-network-interfaces.md -->

## Firma

```tyrus
networkInterfaces(): NetworkInterface[]
```

Consulta [Interfaces y Enums](./types.md) para los campos de `NetworkInterface`.
