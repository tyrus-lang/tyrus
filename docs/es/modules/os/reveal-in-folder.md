---
title: revealInFolder
description: Abre el explorador de archivos de la plataforma en el directorio de una ruta mediante el módulo nativo tyrus:os.
---

# revealInFolder

`revealInFolder` abre el explorador de archivos de la plataforma en el directorio que contiene `path` (o en el propio `path`, si ya es un directorio).

<SignatureBlock label="Firma">revealInFolder(path: string): void</SignatureBlock>



<!-- @include: ../../../.fragments/modules/os/usage-reveal-in-folder.md -->
::: tip Mejor esfuerzo, no una selección garantizada
A diferencia de una integración nativa con Explorer/Finder, esto no garantiza que `path` termine preseleccionado, ningún crate cross-platform expone eso, y el mecanismo de "seleccionar en el explorador de archivos" de cada escritorio es una opción de línea de comandos diferente y no documentada. En una máquina headless, o si no hay explorador de archivos registrado, esto es un no-op silencioso en lugar de un error.
:::
