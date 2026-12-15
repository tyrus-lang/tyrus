---
title: Primeiros Passos
description: Instale o Tyrus e crie um projeto com a CLI interativa.
---

# Primeiros Passos

Instale o Tyrus com o comando do seu sistema operacional e crie um projeto com a CLI interativa.

## Instale o Tyrus

### macOS, Linux e WSL

```sh
curl -fsSL https://tyruslang.org/install.sh | bash
```

### Windows PowerShell

```powershell
irm https://tyruslang.org/install.ps1 | iex
```

## Crie um Projeto

Execute:

```sh
tyrus new
```

A CLI pergunta o nome e o target do projeto. Para um projeto de API, também pergunta se deve configurar um banco de dados. Responda às perguntas para gerar o projeto.

## Execute o Projeto

No diretório do projeto gerado, o comando depende do target com que o projeto foi criado:

| Target | Executar uma vez | Desenvolver com reload |
| --- | --- | --- |
| `script` | `tyrus run` compila e executa `src/main.tyr`. | `tyrus dev` compila e executa de novo a cada mudança. |
| `api` | `tyrus run` compila e inicia o servidor, que continua respondendo até você pressionar Ctrl+C. | `tyrus dev` reinicia o servidor a cada mudança e avisa quando ele termina. |
| `web` | `tyrus run` compila a aplicação e a serve em `http://localhost:7140`. | `tyrus dev` recompila a cada mudança, abre a aplicação no navegador e recarrega a página. |

`tyrus run <nome>` executa um script declarado em `scripts` no `tyrus.json`. Projetos gerados declaram `fmt`, `lint` e `test`, então `tyrus run test` executa os testes. Não existe um script `dev`: o modo de desenvolvimento é o comando `tyrus dev`, e `tyrus run dev` informa quais scripts existem.

## Próximos Passos

Leia o [**guia da CLI**](../tooling/cli.md) para conhecer os comandos disponíveis ou continue com [**Configuração do Projeto**](./configuration.md).
