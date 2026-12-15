---
title: Primeros Pasos
description: Instala Tyrus y crea un proyecto con la CLI interactiva.
---

# Primeros Pasos

Instala Tyrus con el comando correspondiente a tu sistema operativo y crea un proyecto con la CLI interactiva.

## Instala Tyrus

### macOS, Linux y WSL

```sh
curl -fsSL https://tyruslang.org/install.sh | bash
```

### Windows PowerShell

```powershell
irm https://tyruslang.org/install.ps1 | iex
```

## Crea un Proyecto

Ejecuta:

```sh
tyrus new
```

La CLI pregunta el nombre y el target del proyecto. Para un proyecto de API, también pregunta si debe configurar una base de datos. Responde a las preguntas para generar el proyecto.

## Ejecuta el Proyecto

Desde el directorio del proyecto generado, el comando depende del target con el que se creó el proyecto:

| Target | Ejecutar una vez | Desarrollar con recarga |
| --- | --- | --- |
| `script` | `tyrus run` compila y ejecuta `src/main.tyr`. | `tyrus dev` compila y lo ejecuta de nuevo tras cada cambio. |
| `api` | `tyrus run` compila e inicia el servidor, que sigue respondiendo hasta que pulses Ctrl+C. | `tyrus dev` reinicia el servidor tras cada cambio y avisa cuando termina. |
| `web` | `tyrus run` compila la aplicación y la sirve en `http://localhost:7140`. | `tyrus dev` recompila tras cada cambio, abre la aplicación en el navegador y recarga la página. |

`tyrus run <nombre>` ejecuta un script declarado en `scripts` en `tyrus.json`. Los proyectos generados declaran `fmt`, `lint` y `test`, así que `tyrus run test` ejecuta las pruebas. No existe un script `dev`: el modo de desarrollo es el comando `tyrus dev`, y `tyrus run dev` informa qué scripts existen.

## Siguientes Pasos

Lee la [**guía de la CLI**](../tooling/cli.md) para conocer los comandos disponibles o continúa con [**Configuración del Proyecto**](./configuration.md).
