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

O `tyrus new` também escreve `__tests__/` com um teste que passa, então o `tyrus test` reporta um resultado já na primeira execução.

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
| `tyrus test [<path>] [--release] [--filter <text>] [--bail] [--ci] [--color <when>]` | Executa todos os arquivos `*.test.tyr` e reporta os resultados. |

Passe um caminho de fonte para `tyrus run` para executar um arquivo separado sem alterar `src/main.tyr`. Isso é útil para experimentos rápidos e exemplos que contêm statements de topo:

```bash
tyrus run example.tyr
```

Sem um caminho, `tyrus run` continua compilando e executando `src/main.tyr`.

## Comandos de tooling

| Comando | Finalidade |
|---------|------------|
| `tyrus fmt [--check] [--stdout] [--init] [--default] [<path>...]` | Formata arquivos fonte. |
| `tyrus lint [--fix] [--format json] [--max-warnings <n>] [--explain <rule>] [--init] [--default] [<path>...]` | Reporta diagnósticos de lint. |
| `tyrus lsp` | Inicia o Language Server por stdio. |
| `tyrus repl` | Inicia o console interativo REPL. |

## Suítes de teste

Suítes são escritas com `describe`, `it` (ou seu alias `test`) e `expect` do módulo `tyrus:test`, em arquivos `*.test.tyr`. `beforeAll`, `afterAll`, `beforeEach` e `afterEach` registram hooks; `beforeEach` e `afterEach` também valem para todas as suítes aninhadas. Testes e suítes aninhadas executam na ordem em que foram escritos.

<!-- @include: ../../.fragments/tooling/cli/test-suites.md -->

Todo matcher pode ser invertido com `.not`, como em `expect(value).not.toBe(0)`. O valor passado a `expect` é avaliado exatamente uma vez. Um matcher que falha reprova o teste com uma mensagem que cita os valores comparados, como `expected 15 to be 10`.

| Matcher | Passa quando |
| --- | --- |
| `toBe(expected)`, `toEqual(expected)`, `toStrictEqual(expected)` | os valores são iguais: um escalar, um array de escalares elemento a elemento, ou um objeto campo a campo |
| `toBeTruthy()`, `toBeFalsy()` | o valor é truthy ou falsy |
| `toBeNull()`, `toBeUndefined()`, `toBeDefined()` | um valor opcional está ausente ou presente |
| `toBeGreaterThan(n)`, `toBeGreaterThanOrEqual(n)` | o número é maior que `n` (ou igual a ele) |
| `toBeLessThan(n)`, `toBeLessThanOrEqual(n)` | o número é menor que `n` (ou igual a ele) |
| `toBeCloseTo(n)` | o float está a no máximo `0.005` de `n` |
| `toHaveLength(n)` | a string ou o array tem comprimento `n` |
| `toContain(value)` | a string contém a substring, ou o array contém o elemento |
| `toMatch(text)` | a string contém `text` |
| `toThrow()`, `toThrow(message)` | chamar a função lança (e a `string` lançada é igual a `message`); a função precisa declarar `throws` e não receber argumentos |

`test.skip` e `describe.skip` mantêm um teste ou uma suíte registrados e listados sem executá-los, então o corpo ainda precisa compilar. `test.only` e `describe.only` focam um arquivo: quando algum teste está focado, só os testes focados executam e os demais contam como ignorados, e `.skip` prevalece sobre `.only`. `test.todo(name)` lista um teste que ainda não foi escrito. `it` aceita os mesmos modificadores.

<!-- @include: ../../.fragments/tooling/cli/test-modifiers.md -->

Um arquivo de teste é qualquer arquivo cujo nome termina em `.test.tyr`, onde quer que esteja no projeto. `__tests__/` é a pasta convencional para eles, mas não obrigatória: um teste também pode ficar ao lado do código que cobre. `tyrus test` encontra todos os arquivos de teste, ignorando `target/`, `node_modules/` e diretórios ocultos, compila cada um em um binário próprio e o executa em um processo próprio, então um arquivo que cai não interrompe os outros, e uma execução com mais de um arquivo termina com um resumo combinado. Passe um arquivo para executar só esse arquivo, ou um diretório para executar os arquivos de teste dentro dele.

Só um arquivo de teste pode importar `tyrus:test`. O import é recusado em qualquer outro lugar (`E0434`), inclusive em um módulo auxiliar que um teste importe, então o runner que o módulo arma nunca chega a um binário de produção. `@test` também não é uma forma de declarar testes, e é reportado como um erro que aponta para arquivos `*.test.tyr`.

<!-- @include: ../../.fragments/tooling/cli/test-options.md -->

`--filter <text>` mantém apenas os testes cujo caminho completo `suite > name` contém `<text>`; suítes que ficam sem testes não executam seus hooks. `--bail` para na primeira falha, embora os hooks `afterAll` da suíte em execução ainda rodem. `--ci` desliga as cores, implica `--bail` e se recusa a executar um arquivo que foca testes com `.only`. `--color` aceita `auto` (o padrão, baseado no terminal e em `NO_COLOR`), `always` ou `never`. `--jobs <n>` compila e executa essa quantidade de arquivos de teste ao mesmo tempo, com padrão igual ao número de processadores; `--sequential` é `--jobs 1`, e `--bail` o implica, já que parar na primeira falha significa pouco quando outros arquivos já estão rodando. A saída é agrupada por arquivo e impressa na ordem de descoberta, qualquer que tenha sido a ordem de término dos processos. `--watch` executa os testes e volta a executá-los sempre que um arquivo `.tyr` do projeto muda, redescobrindo os arquivos, de modo que um teste criado durante a observação é incluído; a saída de build é ignorada, um save é uma rodada, e `--ci` não pode ser combinado com ele.

Um teste que falha imprime sua mensagem abaixo do nome, e o processo encerra com status 1 quando qualquer teste falha.

<!-- @include: ../../.fragments/tooling/cli/test-report.md -->

## Asserções

Três asserções são nativas da linguagem e funcionam em qualquer lugar, inclusive em arquivos de teste: `assert(condition, message?)`, `assertEqual(a, b)` para valores escalares e `assertThrows(fn)`, que lança quando `fn` retorna sem lançar, com `assertThrows(fn, expectedMessage)` comparando também a `string` lançada. Dentro de um teste, uma asserção que falha reprova o teste com a sua mensagem.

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
