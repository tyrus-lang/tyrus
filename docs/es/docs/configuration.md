---
title: Configuración del Proyecto
description: Estructura del proyecto, tyrus.json, scripts de documentación y flujo de release.
---

# Configuración del Proyecto

Un proyecto tyrus generado tiene un manifiesto pequeño, un punto de entrada, archivos de entorno tipados opcionales y un directorio `target/` para artefactos generados.

## Estructura del Proyecto

```text
my-project/
├── tyrus.json
├── .env
├── .env.example
├── .gitignore
├── src/
│   └── main.tyr
└── target/
    ├── my-project.ll
    └── my-project
```

`src/main.tyr` es el archivo de entrada obligatorio y debe declarar `const main = (): void => { ... };`. La ruta y la firma de la función son fijas. `target/<name>.ll` es el LLVM IR generado. `target/<name>` es el binario nativo compilado.

## tyrus.json

```json
{
  "project": {
    "name": "my-project",
    "version": "0.1.0",
    "authors": ["Your Name"],
    "description": "My first tyrus project"
  },
  "build": {
    "optimize": false
  },
  "security": {
    "envFile": ".env",
    "envSealed": false
  },
  "dependencies": {}
}
```

`project` describe metadata del paquete. `build.optimize` selecciona el modo de optimización predeterminado. `security.envFile` habilita análisis tipado de entorno. `security.envSealed` cambia la carga de entorno en runtime por un artefacto sealed cifrado.

## Sitio de Documentación

La documentación del repositorio vive en `docs/` y se buildea con VitePress:

```bash
npm run docs:dev
npm run docs:build
npm run docs:build:versions
npm run docs:preview
```

La documentación actual se publica en `/`. Releases archivados se generan desde Git tags en rutas como `/v0.1.0/`. La metadata de versión vive en `docs/.vitepress/versions.ts`.
