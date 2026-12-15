---
title: Getting Started
description: Install Tyrus and create a project with the interactive CLI.
---

# Getting Started

Install Tyrus with the command for your operating system, then create a project with the interactive CLI.

## Install Tyrus

### macOS, Linux, and WSL

```sh
curl -fsSL https://tyruslang.org/install.sh | bash
```

### Windows PowerShell

```powershell
irm https://tyruslang.org/install.ps1 | iex
```

## Create a Project

Run:

```sh
tyrus new
```

The CLI asks for the project name and target. For an API project, it also asks whether to configure a database. Answer the prompts to scaffold the project.

## Run the Project

From the generated project directory, the command depends on the target the project was created with:

| Target | Run once | Develop with reload |
| --- | --- | --- |
| `script` | `tyrus run` builds and runs `src/main.tyr`. | `tyrus dev` builds and runs it again after every change. |
| `api` | `tyrus run` builds and starts the server, which keeps answering until you press Ctrl+C. | `tyrus dev` restarts the server after every change and warns when it exits. |
| `web` | `tyrus run` builds the app and serves it at `http://localhost:7140`. | `tyrus dev` rebuilds after every change, opens the app in the browser, and reloads the page. |

`tyrus run <name>` runs a script declared under `scripts` in `tyrus.json`. Generated projects declare `fmt`, `lint`, and `test`, so `tyrus run test` runs the tests. There is no `dev` script: development mode is the `tyrus dev` command, and `tyrus run dev` reports which scripts exist.

## Next Steps

Read the [**CLI guide**](../tooling/cli.md) for available commands, or continue with [**Project Configuration**](./configuration.md).
