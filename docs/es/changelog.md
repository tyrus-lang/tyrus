---
title: Changelog
description: Notas de release para cambios de lenguaje, compilador, runtime, tooling y documentación de tyrus.
---

# Changelog

El changelog resume cambios visibles al usuario por release. Debe cubrir sintaxis del lenguaje, type checking, borrow checking, comportamiento de runtime, comandos de la CLI, reglas del formatter, reglas del linter, comportamiento del LSP, módulos nativos, templates de proyecto generados y actualizaciones de documentación.

## v0.1.0

Target inicial de documentación para el lenguaje y el tooling de tyrus.

### Documentación

- Agregado el sitio de documentación con VitePress, dark theme por default y toggle de tema controlado por el usuario.
- Agregado inglés como locale default de la documentación, con rutas en portugués brasileño y español preparadas para contenido localizado.
- Agregada metadata de versión para builds de documentación actuales y archivados futuros.
- Agregadas páginas para fundamentos del lenguaje, módulos nativos, tooling, ejemplos y mantenimiento de la documentación.

### Tooling

- Documentados los puntos de entrada de la CLI, formatter, linter y Language Server.
- Agregada validación de CI para el build de la documentación.

### Runtime y Lenguaje

- Documentado el comportamiento estable y experimental actual sin declarar compatibilidad completa con otros lenguajes.
