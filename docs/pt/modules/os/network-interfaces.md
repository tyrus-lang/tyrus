---
title: networkInterfaces
description: Liste as interfaces de rede ativas e seus endereços IP locais através do módulo nativo tyrus:os.
---

# networkInterfaces

`networkInterfaces` devolve um `NetworkInterface` para cada endereço IP local encontrado em cada placa de rede ativa — uma placa com endereço IPv4 e IPv6 contribui com duas entradas.

<!-- @include: ../../../.fragments/modules/os/usage-network-interfaces.md -->

## Assinatura

```tyrus
networkInterfaces(): NetworkInterface[]
```

Veja [Interfaces e Enums](./types.md) para os campos de `NetworkInterface`.
