---
title: CLI
description: Interface de linha de comando do tyrus para scaffold, check, build, run, formatter, linter e integração com editor.
---

# CLI

A CLI Tyrus compila, executa, formata, analisa e cria scaffolds de projetos Tyrus.

## Criar um projeto

<!-- @include: ../../.fragments/tooling/cli-create-project.md -->

Use `--target` quando você já sabe o formato do projeto.

<!-- @include: ../../.fragments/tooling/cli-target-flags.md -->

Execute `tyrus new` sem informação suficiente para usar o fluxo interativo. A CLI pergunta o nome do projeto e o target, depois escreve a estrutura do projeto.

::: tip Projetos API
`tyrus new --target api` cria estrutura orientada a API e defaults de lint para camadas route, controller, service e repository.
:::

## Comandos comuns

<!-- @include: ../../.fragments/tooling/cli-common-commands.md -->

## Comandos de projeto

| Comando | Finalidade |
|---------|------------|
| `tyrus new [name] [--target script\|cli\|api]` | Cria um novo projeto, de forma interativa quando faltam informações. |
| `tyrus --init` | Adiciona chaves default ausentes em `tyrus.json` preservando valores existentes. |
| `tyrus info` | Imprime metadados do projeto. |
| `tyrus check` | Faz parse, type-check e borrow-check sem gerar binário nativo. |
| `tyrus build [--release] [--rotate-seal-key] [--pgo-generate\|--pgo-use]` | Compila o projeto. |
| `tyrus pgo-merge` | Funde os perfis que uma execução instrumentada escreveu num arquivo só. |
| `tyrus run [<path>] [--release] [--rotate-seal-key] [-- <args>...]` | Compila e executa `src/main.tyr`, ou o arquivo especificado como entrada independente; argumentos depois de `--` são repassados ao programa. |
| `tyrus test [--release]` | Executa funções marcadas para o test harness. |
| `tyrus watch [--run\|--test\|--command <cmd>] [--debounce <ms>] [--clear]` | Compila de novo sempre que um arquivo `.tyr` ou o `tyrus.json` muda; `--run` inicia o programa depois de cada build bem-sucedido, `--test` executa os testes e `--command` executa um comando de shell no lugar. |
| `tyrus dev [--debounce <ms>] [--clear]` | Compila de novo e reinicia o projeto depois de cada mudança de fonte usando o mesmo watcher e a mesma substituição graciosa de processo de `tyrus watch --run`. |

Passe um caminho de fonte para `tyrus run` para executar um arquivo separado sem alterar `src/main.tyr`. Isso é útil para experimentos rápidos e exemplos que contêm statements de topo:

<!-- @include: ../../.fragments/tooling/cli/project-commands.md -->

Sem um caminho, `tyrus run` continua compilando e executando `src/main.tyr`.

`tyrus watch` observa `src/` (e `tests/` com `--test`) e espera `--debounce` milissegundos, 300 por padrão, para que um save que toca vários arquivos inicie um único ciclo. Um build que falha imprime seus diagnósticos e continua observando. Com `--run`, o programa do ciclo anterior é encerrado antes do próximo build, então um servidor libera sua porta. `target/` e `.git` são sempre ignorados; liste outros caminhos num arquivo `.tyrusignore` na raiz do projeto, um por linha, onde `src/generated` ignora esse diretório e um nome solto como `fixtures` ignora qualquer diretório com esse nome. As linhas de status vão para o stderr, então a saída do programa ou do comando continua no stdout.

`tyrus dev` é o atalho focado em desenvolvimento para `tyrus watch --run`: aceita apenas `--debounce` e `--clear`, recompila depois de mudanças em `src/` ou no `tyrus.json`, encerra o programa anterior antes de iniciar a substituição e mantém o status do watcher no stderr.

## Comandos de tooling

| Comando | Finalidade |
|---------|------------|
| `tyrus fmt [--check] [--stdout] [--init] [--default] [<path>...]` | Formata arquivos fonte. |
| `tyrus lint [--fix] [--format json] [--max-warnings <n>] [--explain <rule>] [--init] [--default] [<path>...]` | Reporta diagnósticos de lint. |
| `tyrus lsp` | Inicia o Language Server por stdio. |
| `tyrus repl` | Inicia o console interativo REPL. |

## Asserções

Testes são funções marcadas com `@test`. Três asserções são nativas: `assert(condition, message?)`, `assertEqual(a, b)` para valores escalares e `assertThrows(fn)`, que falha o teste quando `fn` retorna sem lançar, com `assertThrows(fn, expectedMessage)` comparando também a `string` lançada.

<!-- @include: ../../.fragments/tooling/cli/assertions.md -->

::: warning `assertThrows` exige um efeito declarado
A função precisa declarar o que lança e não receber argumentos. Uma função sem cláusula `throws` é rejeitada em tempo de compilação: não haveria tipo para capturar, e a asserção passaria para uma função que nunca pode lançar.
:::

## Convenções de saída

Saída normal do programa pertence ao stdout. Saída de compilador, linter, falha de runtime, prompt e progresso pertence ao stderr para que programas gerados continuem amigáveis a pipes.

::: details Exemplo de CI
<!-- @include: ../../.fragments/tooling/cli-ci-example.md -->
:::

### Otimização guiada por perfil

O `-O3` adivinha quais desvios são tomados; um perfil sabe. Compilar contra um deles deixa o otimizador juntar os blocos quentes e afastar os frios, um caminho de erro, um desvio raro, que é a única coisa que o código-fonte sozinho não diz.

São três passos, porque um perfil precisa vir de uma execução real:

<!-- @include: ../../.fragments/tooling/cli/pgo-workflow.md -->

O ganho é de layout, então aparece onde há desvios a prever e não onde há contas a fazer: medido em **1,20x** num laço de validação com cinco desvios desiguais e caminhos de erro frios, e **1,03x** num laço aritmético simples. As duas flags exigem `--release`; um build instrumentado em `-O0` mede código que o otimizador nunca vê.

O `llvm-profdata` precisa vir do mesmo toolchain do driver do compilador, porque o perfil bruto carrega uma versão de formato ligada a ele. O correto é encontrado automaticamente; `TYRUS_LLVM_PROFDATA` sobrescreve a escolha.
