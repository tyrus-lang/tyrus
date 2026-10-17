---
title: clipboardWrite
description: Escribe texto en el portapapeles del sistema mediante el módulo nativo tyrus:os.
---

# clipboardWrite

`clipboardWrite` escribe `text` en el portapapeles del sistema, reemplazando lo que había.

<SignatureBlock label="Firma">clipboardWrite(text: string): void</SignatureBlock>



<!-- @include: ../../../.fragments/modules/os/usage-clipboard-write.md -->
::: tip Sin portapapeles, sin error
En una máquina headless (un runner de CI, un contenedor, un servidor sin sesión gráfica), esto es un no-op silencioso en lugar de un error, no hay servicio de portapapeles al que escribir.
:::

::: warning X11: la escritura no es necesariamente duradera todavía cuando esta llamada retorna
En Linux bajo X11 (a diferencia de Wayland, macOS o Windows), el portapapeles no lo almacena centralmente el sistema operativo, el propio programa que escribió sigue sirviendo el contenido bajo demanda, delegando esa responsabilidad a un proceso en segundo plano de vida corta en cuanto termina. Leerlo de vuelta inmediatamente después, en el mismo programa, puede transitoriamente verse como ausente antes de que esa transición termine. Un pegado real (un humano presionando una tecla un instante después) nunca es lo bastante rápido para toparse con esto; solo una escritura-luego-lectura automatizada en el mismo instante sí.
:::
