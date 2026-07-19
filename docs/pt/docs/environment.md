---
title: Variáveis de Ambiente
description: Arquivos .env tipados, validação, diagnósticos, artefatos sealed e acesso por process.env.
---

# Variáveis de Ambiente

Quando `tyrus.json` define `security.envFile`, o compilador lê esse arquivo `.env` e expõe variáveis por `process.env` com tipos estáticos. O binário não embute secrets. O compilador e o Language Server compartilham a mesma análise.

## Configuração

```json
{
  "security": {
    "envFile": ".env",
    "envSealed": false
  }
}
```

## .env Tipado

```dotenv
@type(string)
@in(["development", "production", "test", "staging"])
TYRUS_ENV=development

@type(u32)
@port("PORT must be a registered port between 1024 and 49151")
PORT=3000

@type(string)
SECRET=key=with=multiple=equals
```

O parser separa no primeiro `=`, exige valor, remove aspas opcionais, suporta interpolação `${VAR}`, ignora comentários e linhas em branco, aceita `export KEY=value` e trata `#` inline como parte do valor. Toda variável deve ter `@type`, raw ou comentado como `# @type(...)` para compatibilidade com outros loaders de `.env`.

## Acesso

```tyrus
const environment = process.env.TYRUS_ENV;
const port = process.env.PORT;
const { TYRUS_ENV, PORT } = process.env;
console.log(`[${environment}] listening on ${port}`); // "[development] listening on 3000"
```

Member access e destructuring são tipados a partir da declaração do `.env`. Acesso indexado como `process.env["PORT"]` é rejeitado para que o compilador preserve garantias estáticas.

## Argumentos de Linha de Comando

`process.argv` são os argumentos do processo como um `string[]`. Um programa tyrus é o próprio executável, então o índice `0` é o caminho do próprio programa e os argumentos do usuário começam no índice `1`.

<!-- @include: ../../.fragments/docs/environment/argv.md -->

Execute com `tyrus run -- tyrus`; argumentos depois de `--` vão para o programa, e não para o compilador. Ler um argumento que pode não existir continua explícito, porque `at()` devolve `string?`.

::: warning O índice 0 é o programa, não um interpretador
Um binário compilado não tem interpretador na frente, então o primeiro argumento do usuário fica no índice `1`. Código portado de um runtime onde o índice `0` é o interpretador e o índice `1` é o script precisa de `slice(1)` aqui, e não `slice(2)`.
:::

## Diagnósticos

Diagnósticos comuns incluem `env-missing-type`, `env-missing-value`, `env-unknown-type`, `env-undefined-reference`, `env-cyclic-reference`, `env-export-raw-decorator`, `env-index-access`, `env-syntax`, `env-duplicate-variable`, `env-value-invalid`, `env-undeclared-variable`, `env-not-configured`, `env-invalid-process-use` e `env-file-missing`.

Um diagnóstico de `.env` nunca imprime o valor que ele rejeita. Ele nomeia a variável e a regra que falhou, e seu code frame mostra o valor como `<redacted>` — e não uma máscara do mesmo tamanho, que ainda publicaria quantos caracteres o segredo tem. Um build que falha escreve seus diagnósticos direto num log de CI, e o code frame imprime a linha para a qual aponta, então uma mensagem cuidadosa sozinha não bastaria.

## Resolução em Runtime

Valores em runtime resolvem nesta ordem: o ambiente real do processo vence, e o arquivo `.env` é fallback. A inicialização valida presença, `@type` e Validator Decorations compatíveis antes do código do usuário rodar. Falhas imprimem em stderr e encerram com status diferente de zero.

## Env Sealed

Defina `security.envSealed` como `true` para criptografar a origem do env em `target/.env.sealed` com `age`. O binário gerado passa a exigir `.env.sealed` ao lado do executável e rejeita fingerprints ou chaves incompatíveis. Use `tyrus build --rotate-seal-key` para gerar um novo par de chaves e reseal.

## .env.example

tyrus mantém um espelho seguro `<envFile>.example` ao lado do arquivo de env, preservando ordem e decorators enquanto limpa valores após `=`. Esse arquivo deve ser commitado.
