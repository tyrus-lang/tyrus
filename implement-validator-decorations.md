# Implementação de Validator Decorations na rsts

## Visão geral

Validator Decorations são anotações nativas da linguagem rsts para validar dados em tempo de compilação, tempo de execução e nas integrações oficiais da linguagem.

A proposta é oferecer uma experiência parecida com Zod, mas integrada diretamente ao compilador, ao type checker, ao LSP, ao HTTP runtime, ao `.env`, ao OpenAPI e à documentação.

Exemplo:

```rsts
const divide = (
    a: f64,
    @notEqual(0, "Não é possível divisão por zero") b: f64
): f64 => {
    return a / b;
};
```

Exemplo em interface:

```rsts
interface UserInput {
    @minLength(3, "Nome deve ter no mínimo 3 caracteres")
    name: string;

    @email("E-mail inválido")
    email: string;

    @min(18, "Usuário precisa ser maior de idade")
    age: i32;

    @cpf("CPF inválido")
    cpf: string;
}
```

Exemplo em HTTP:

```rsts
router.post("/users", (
    @body input: UserInput
): User => {
    return createUser(input);
});
```

Exemplo em `.env`:

```rsts
interface Env {
    @port()
    PORT: i32;

    @url()
    DATABASE_URL: string;

    @notEmpty()
    JWT_SECRET: string;
}
```

---

## Objetivos

- Validar `interface`, `type`, parâmetros de função, HTTP input e `.env`.
- Gerar validação nativa em runtime.
- Alimentar o type checker com informações úteis para narrowing.
- Gerar mensagens de erro estruturadas.
- Integrar com LSP.
- Integrar com OpenAPI.
- Substituir parte do uso de bibliotecas externas como Zod.
- Manter sintaxe familiar para quem vem do TypeScript.
- Permitir validators específicos do Brasil, como `@cpf`, `@cnpj` e `@cep`.

---

## Princípio de design

A rsts não deve apenas copiar o Zod.

Zod é uma biblioteca. rsts pode transformar validações em parte da linguagem.

Isso permite:

- validação runtime;
- otimização;
- narrowing;
- documentação automática;
- geração de OpenAPI;
- autocomplete;
- diagnostics;
- geração de código nativo;
- validação automática no HTTP;
- validação de `.env` antes da aplicação iniciar.

---

## Sintaxe base

### Validator sem mensagem

```rsts
@min(1)
age: i32;
```

### Validator com mensagem

```rsts
@min(18, "Idade mínima é 18")
age: i32;
```

### Validator sem argumentos

```rsts
@email()
email: string;
```

### Validator brasileiro

```rsts
@cpf("CPF inválido")
cpf: string;
```

---

## Locais onde decorators são permitidos

### 1. Propriedades de interface

```rsts
interface UserInput {
    @minLength(3)
    name: string;

    @email()
    email: string;
}
```

### 2. Propriedades de type object

```rsts
type UserInput = {
    @minLength(3)
    name: string;

    @email()
    email: string;
};
```

### 3. Parâmetros de função

```rsts
const divide = (
    a: f64,
    @notEqual(0, "Não é possível divisão por zero") b: f64
): f64 => {
    return a / b;
};
```

### 4. Handlers HTTP

```rsts
router.post("/users", (
    @body input: UserInput
): User => {
    return createUser(input);
});
```

### 5. `.env`

```rsts
interface Env {
    @port()
    PORT: i32;

    @url()
    DATABASE_URL: string;
}
```

### 6. Retorno de função, opcional/futuro

```rsts
const getPercent = (): @min(0) @max(100) i32 => {
    return 50;
};
```

Essa sintaxe pode ficar para uma fase posterior.

---

## Modelo mental

Validator Decorations são semelhantes a:

```ts
z.string().email().min(3)
```

Mas na rsts o compilador entende a semântica.

Exemplo com Zod:

```ts
z.number().refine(value => value !== 0)
```

Na rsts:

```rsts
@notEqual(0)
```

A diferença é que `@notEqual(0)` é conhecido pelo compilador.

Logo, dentro da função:

```rsts
const divide = (
    a: f64,
    @notEqual(0) b: f64
): f64 => {
    if (b === 0) {
        console.log("impossível");
    }

    return a / b;
};
```

O compilador pode emitir:

```text
warning[unreachable-condition]: `b` is guaranteed to be different from 0 here
```

---

## Validators iniciais

### Numéricos

```rsts
@min(value)
@max(value)
@range(min, max)
@positive()
@negative()
@nonNegative()
@nonPositive()
@notEqual(value)
@equal(value)
@integer()
@safeInteger()
@multipleOf(value)
@powerOfTwo()
@port()
```

### Strings

```rsts
@minLength(value)
@maxLength(value)
@length(value)
@notEmpty()
@notBlank()
@trimmed()
@lowercase()
@uppercase()
@startsWith(value)
@endsWith(value)
@includes(value)
@regex(pattern)
@email()
@url()
@uuid()
@ip()
@ipv4()
@ipv6()
```

### Valores opcionais/nullability

```rsts
@notNull()
@required()
@optional()
```

Observação: como a rsts já tem `T?`, `@optional()` deve ser avaliado com cuidado para não duplicar semântica da linguagem.

### Coleções

```rsts
@minItems(value)
@maxItems(value)
@lengthItems(value)
@notEmptyItems()
@unique()
```

### Enum e literal union

```rsts
@in(values)
@notIn(values)
```

Exemplo:

```rsts
@in(["admin", "user"])
role: string;
```

### Validadores brasileiros

```rsts
@cpf()
@cnpj()
@cep()
```

Com mensagem:

```rsts
@cpf("CPF inválido")
cpf: string;

@cnpj("CNPJ inválido")
cnpj: string;

@cep("CEP inválido")
cep: string;
```

---

## Validadores brasileiros

### `@cpf`

Deve validar:

- somente dígitos ou formato pontuado;
- tamanho correto;
- rejeição de sequências repetidas como `00000000000`;
- dígitos verificadores.

Exemplos aceitos:

```text
12345678909
123.456.789-09
```

Opções futuras:

```rsts
@cpf()
@cpf("CPF inválido")
@cpf({ format: "digits" })
@cpf({ format: "formatted" })
@cpf({ format: "both" })
```

Default recomendado:

```text
both
```

### `@cnpj`

Deve validar:

- somente dígitos ou formato pontuado;
- tamanho correto;
- rejeição de sequências repetidas;
- dígitos verificadores.

Exemplos aceitos:

```text
11222333000181
11.222.333/0001-81
```

Opções futuras:

```rsts
@cnpj()
@cnpj("CNPJ inválido")
@cnpj({ format: "digits" })
@cnpj({ format: "formatted" })
@cnpj({ format: "both" })
```

Default recomendado:

```text
both
```

### `@cep`

Deve validar:

- `00000000`
- `00000-000`

Exemplos aceitos:

```text
01001000
01001-000
```

Opções futuras:

```rsts
@cep()
@cep("CEP inválido")
@cep({ format: "digits" })
@cep({ format: "formatted" })
@cep({ format: "both" })
```

Default recomendado:

```text
both
```

---

## AST

Adicionar suporte a decorators em nós de declaração.

Exemplo de AST:

```ts
type ValidatorDecoration = {
    kind: "ValidatorDecoration";
    name: string;
    args: Expression[];
    span: Span;
};

type Parameter = {
    kind: "Parameter";
    name: string;
    type: TypeNode;
    decorators: ValidatorDecoration[];
    span: Span;
};

type InterfaceProperty = {
    kind: "InterfaceProperty";
    name: string;
    type: TypeNode;
    decorators: ValidatorDecoration[];
    span: Span;
};
```

---

## Parser

### Gramática sugerida

```ebnf
Decorator
    ::= "@" Identifier "(" ArgumentList? ")"

DecoratedParameter
    ::= Decorator* Identifier ":" Type

DecoratedProperty
    ::= Decorator* Identifier ":" Type ";"

ArgumentList
    ::= Expression ("," Expression)*
```

Exemplos válidos:

```rsts
@min(1)
age: i32;
```

```rsts
@min(1, "Valor mínimo é 1")
age: i32;
```

```rsts
@email()
email: string;
```

---

## Resolver

O resolver deve registrar decorators conhecidos em uma tabela interna.

Exemplo:

```text
min        → ValidatorSymbol
max        → ValidatorSymbol
email      → ValidatorSymbol
cpf        → ValidatorSymbol
cnpj       → ValidatorSymbol
cep        → ValidatorSymbol
notEqual   → ValidatorSymbol
```

Decorators desconhecidos devem gerar erro:

```text
error[unknown-validator]: unknown validator `@foo`

help: use one of the known validators: @min, @max, @email, @cpf, ...
```

---

## Type Checker

O type checker deve validar se o decorator é compatível com o tipo.

Permitido:

```rsts
@min(18)
age: i32;
```

Proibido:

```rsts
@min(18)
name: string;
```

Erro:

```text
error[invalid-validator-target]: @min can only be used with numeric types
```

Permitido:

```rsts
@email()
email: string;
```

Proibido:

```rsts
@email()
age: i32;
```

Erro:

```text
error[invalid-validator-target]: @email can only be used with string
```

Permitido:

```rsts
@cpf()
cpf: string;
```

Proibido:

```rsts
@cpf()
cpf: i64;
```

Erro:

```text
error[invalid-validator-target]: @cpf can only be used with string
```

---

## Validação dos argumentos

Cada validator deve declarar sua assinatura.

```ts
type ValidatorSignature = {
    name: string;
    targets: TypeKind[];
    args: ValidatorArg[];
};

type ValidatorArg = {
    type: TypeKind;
    optional: boolean;
};
```

Assinaturas:

```text
@min(value: number, message?: string)
@max(value: number, message?: string)
@notEqual(value: primitive, message?: string)
@email(message?: string)
@cpf(message?: string)
@cnpj(message?: string)
@cep(message?: string)
```

---

## Narrowing e análise semântica

O compilador deve converter alguns validators em fatos semânticos.

Exemplo:

```rsts
@notEqual(0)
b: f64
```

Fato semântico:

```text
b != 0
```

Exemplo:

```rsts
@min(18)
age: i32
```

Fato semântico:

```text
age >= 18
```

Exemplo:

```rsts
@notEmpty()
name: string
```

Fato semântico:

```text
name.length > 0
```

Esses fatos podem ser usados para:

- remover checks redundantes;
- avisar condições impossíveis;
- otimizar código;
- gerar documentação;
- melhorar autocomplete/hover.

---

## Codegen

### Parâmetros de função

Entrada:

```rsts
const divide = (
    a: f64,
    @notEqual(0, "Não é possível divisão por zero") b: f64
): f64 => {
    return a / b;
};
```

Geração conceitual:

```rsts
const divide = (a: f64, b: f64): f64 => {
    if (b === 0) {
        throw ValidationError {
            field: "b",
            validator: "notEqual",
            message: "Não é possível divisão por zero"
        };
    }

    return a / b;
};
```

No LLVM, isso deve ser inserido no início da função.

### Interface/type

Entrada:

```rsts
interface UserInput {
    @minLength(3)
    name: string;

    @email()
    email: string;
}
```

O compilador pode gerar uma função interna:

```rsts
UserInput.validate(input)
```

Conceitualmente:

```rsts
const validateUserInput = (input: UserInput): void => {
    if (input.name.length < 3) {
        throw ValidationError(...);
    }

    if (!isEmail(input.email)) {
        throw ValidationError(...);
    }
};
```

### HTTP

Entrada:

```rsts
router.post("/users", (
    @body input: UserInput
): User => {
    return createUser(input);
});
```

Fluxo:

```text
request body
  ↓
parse JSON
  ↓
validate UserInput
  ↓
handler
  ↓
response
```

Erro de validação deve retornar automaticamente:

```text
HTTP 400 Bad Request
```

Com payload estruturado:

```json
{
  "error": "ValidationError",
  "message": "Invalid request body",
  "issues": [
    {
      "field": "email",
      "validator": "email",
      "message": "E-mail inválido"
    }
  ]
}
```

### `.env`

Entrada:

```rsts
interface Env {
    @port()
    PORT: i32;

    @notEmpty()
    JWT_SECRET: string;
}
```

Fluxo:

```text
carregar .env
  ↓
converter valores
  ↓
validar Env
  ↓
iniciar aplicação
```

Erro:

```text
error[env-validation]: invalid environment variable `PORT`

help: expected a valid port between 1 and 65535
```

---

## Runtime de validação

Criar módulo interno:

```text
rsts:validation
```

Funções internas possíveis:

```rsts
isEmail(value: string): bool
isUrl(value: string): bool
isCpf(value: string): bool
isCnpj(value: string): bool
isCep(value: string): bool
matchesRegex(value: string, pattern: string): bool
```

Essas funções podem ser:

- intrinsics do compilador;
- funções nativas Rust embutidas;
- funções da standard library rsts.

---

## Tipo de erro

Criar erro estruturado:

```rsts
interface ValidationIssue {
    field: string;
    validator: string;
    message: string;
}

interface ValidationError {
    message: string;
    issues: ValidationIssue[];
}
```

Como a rsts usa `try/catch/finally`, validators devem lançar erro controlado:

```rsts
try {
    createUser(input);
} catch (error) {
    console.error(error);
} finally {
    cleanup();
}
```

---

## Configuração no `rsts.json`

Adicionar opções:

```json
{
  "validation": {
    "enabled": true,
    "mode": "always",
    "http": true,
    "env": true
  }
}
```

Modos sugeridos:

```text
always
debug
off
```

| Modo | Descrição |
|---|---|
| `always` | Valida em debug e release |
| `debug` | Valida apenas em debug |
| `off` | Não gera validações runtime |

Recomendação inicial:

```text
always
```

Principalmente para HTTP e `.env`.

---

## LSP

O Language Server deve oferecer:

- autocomplete de decorators;
- assinatura dos decorators;
- diagnóstico de decorator inválido;
- diagnóstico de tipo incompatível;
- hover explicando o validator;
- quick fix para mensagens ausentes;
- navegação para documentação do validator.

Exemplo de hover:

```text
@cpf(message?: string)

Validates a Brazilian CPF.
Accepts formatted or digits-only input by default.
```

---

## OpenAPI

Validators devem ser usados para gerar schema OpenAPI.

Exemplo:

```rsts
interface UserInput {
    @minLength(3)
    name: string;

    @email()
    email: string;

    @min(18)
    age: i32;

    @cpf()
    cpf: string;
}
```

OpenAPI conceitual:

```json
{
  "type": "object",
  "required": ["name", "email", "age", "cpf"],
  "properties": {
    "name": {
      "type": "string",
      "minLength": 3
    },
    "email": {
      "type": "string",
      "format": "email"
    },
    "age": {
      "type": "integer",
      "minimum": 18
    },
    "cpf": {
      "type": "string",
      "x-rsts-validator": "cpf"
    }
  }
}
```

Validators não nativos do OpenAPI devem usar extensão:

```text
x-rsts-validator
```

---

## Documentação automática

A geração de documentação deve mostrar:

```text
UserInput

name: string
  validators:
  - minLength(3)

email: string
  validators:
  - email

cpf: string
  validators:
  - cpf
```

---

## Diagnósticos

### Decorator desconhecido

```text
error[unknown-validator]: unknown validator `@cpfz`
  --> src/user.rsts:4:5
   |
 4 |     @cpfz()
   |     ^^^^^
   |
help: did you mean `@cpf`?
```

### Decorator incompatível com tipo

```text
error[invalid-validator-target]: @email can only be used with string
  --> src/user.rsts:5:5
   |
 5 |     @email()
   |     ^^^^^^^^
```

### Argumento inválido

```text
error[invalid-validator-argument]: @min expects a numeric literal
```

### Validação runtime

```text
ValidationError: Não é possível divisão por zero

function: divide
parameter: b
validator: notEqual
expected: value != 0
actual: 0
```

---

## Regras importantes

### Validators devem ser comutativos

A ordem abaixo deve gerar o mesmo resultado:

```rsts
@min(1)
@max(10)
age: i32;
```

```rsts
@max(10)
@min(1)
age: i32;
```

O compilador deve normalizar a lista de validators.

### Validators contraditórios

Proibir:

```rsts
@min(10)
@max(5)
age: i32;
```

Erro:

```text
error[contradictory-validators]: @min(10) conflicts with @max(5)
```

Proibir:

```rsts
@equal(1)
@notEqual(1)
value: i32;
```

### Validators redundantes

Avisar:

```rsts
@min(1)
@min(0)
age: i32;
```

Warning:

```text
warning[redundant-validator]: @min(0) is redundant because @min(1) is stricter
```

---

## Integração com `rsts-lint`

Algumas análises podem ficar no linter:

```text
redundant-validator
contradictory-validator
prefer-specific-validator
missing-validator-message
```

Exemplo:

```rsts
@regex("^[0-9]{5}-?[0-9]{3}$")
cep: string;
```

Sugestão:

```text
help: use @cep() instead of a manual regex
```

---

## Roadmap de implementação

### Fase 1 — Parser e AST

- Adicionar token `@`.
- Parsear decorators antes de propriedades e parâmetros.
- Armazenar decorators na AST.
- Garantir spans corretos.

### Fase 2 — Registro de validators

- Criar tabela de validators nativos.
- Definir tipo alvo de cada validator.
- Definir assinatura dos argumentos.
- Definir mensagem default.

### Fase 3 — Type checker

- Validar decorator existente.
- Validar compatibilidade com tipo.
- Validar argumentos.
- Detectar contradições simples.
- Detectar redundâncias simples.

### Fase 4 — Runtime

- Criar `ValidationError`.
- Criar `ValidationIssue`.
- Gerar validação para parâmetros.
- Gerar validação para interfaces/types.
- Criar funções internas para `email`, `url`, `cpf`, `cnpj`, `cep`.

### Fase 5 — HTTP

- Integrar validators com `@body`.
- Integrar validators com params e query.
- Responder 400 automaticamente em erro de validação.
- Permitir customização de resposta futuramente.

### Fase 6 — `.env`

- Ler `.env`.
- Converter tipos.
- Validar com interface declarada.
- Gerar erro estruturado antes da aplicação iniciar.

### Fase 7 — LSP

- Autocomplete.
- Hover.
- Signature help.
- Diagnostics.
- Quick fixes.

### Fase 8 — OpenAPI

- Gerar schema baseado em validators.
- Usar formatos OpenAPI nativos quando existirem.
- Usar `x-rsts-validator` para CPF, CNPJ, CEP e outros customizados.

### Fase 9 — Otimizações e narrowing

- Converter validators em fatos semânticos.
- Detectar condições impossíveis.
- Remover checks redundantes.
- Usar fatos no fluxo de controle.

---

## Testes positivos

```rsts
interface UserInput {
    @minLength(3)
    name: string;

    @email()
    email: string;

    @cpf()
    cpf: string;
}
```

```rsts
const divide = (
    a: f64,
    @notEqual(0) b: f64
): f64 => {
    return a / b;
};
```

```rsts
interface Env {
    @port()
    PORT: i32;
}
```

---

## Testes negativos

```rsts
interface UserInput {
    @email()
    age: i32;
}
```

```rsts
interface UserInput {
    @min(18)
    name: string;
}
```

```rsts
interface UserInput {
    @cpf()
    cpf: i64;
}
```

```rsts
interface UserInput {
    @min(10)
    @max(5)
    age: i32;
}
```

```rsts
const divide = (
    a: f64,
    @unknown() b: f64
): f64 => {
    return a / b;
};
```

---

## Lista inicial recomendada de validators

```text
@min
@max
@range
@positive
@negative
@nonNegative
@nonPositive
@notEqual
@equal
@integer
@multipleOf
@powerOfTwo
@port

@minLength
@maxLength
@length
@notEmpty
@notBlank
@trimmed
@lowercase
@uppercase
@startsWith
@endsWith
@includes
@regex
@email
@url
@uuid
@ip
@ipv4
@ipv6

@notNull
@required

@minItems
@maxItems
@lengthItems
@notEmptyItems
@unique

@in
@notIn

@cpf
@cnpj
@cep
```

---

## Decisões finais

- O nome `@notEqual` será usado no lugar de `@not`.
- `@notEqual(0)` é ideal para divisão por zero.
- Validators serão usados em `interface`, `type`, `.env`, parâmetros e HTTP.
- `@cpf`, `@cnpj` e `@cep` serão validators nativos.
- A rsts deve usar Zod como referência, mas ir além dele.
- Validators devem alimentar runtime, type checker, LSP, OpenAPI e documentação.
- O mecanismo principal de erro será compatível com `try/catch/finally`.

DOCUMENTO DE ESPECIFICACAO TECNICA: VALIDATION DECORATORS FOR RSTS (v0.2.0+)

Filosofia de Design

Validação Automática e Inegociável: O desenvolvedor não precisa chamar métodos de parse ou validate manualmente. A simples tentativa de instanciar ou receber um tipo inválido intercepta o fluxo do programa imediatamente.

Avaliação Estática de Metadados: Os atributos (marcados com @) são interpretados exclusivamente em tempo de compilação. O compilador usa essas informações para gerar funções de validação física no LLVM IR, eliminando qualquer tipo de custo ou reflexão pesada em tempo de execução.

Escopo Restrito: Os atributos de validação são aplicados estritamente a propriedades dentro de declarações estruturadas de objetos (interfaces e type aliases de objetos) e no arquivo .env*. Eles são bloqueados e rejeitados para tipos primitivos puros (aqui podemos pensar se a validação faz sentido para objetos com interface ou type mas a verificação pode ser feita na própria interface ou type).

Catalogo Completo de Atributos

2.1 Strings (Texto)
@min(length: i32, error?: string): Define o tamanho mínimo de caracteres permitido.
@max(length: i32, error?: string): Define o tamanho máximo de caracteres permitido.
@length(exact: i32, error?: string): Exige um comprimento exato para a string.
@regex(pattern: string, error?: string): Faz a validação usando uma Expressão Regular nativa. Pode usar o regex do Rust pra isso.
@startsWith(prefix: string) e @endsWith(suffix: string): Validam os prefixos e sufixos do texto.
@email(error?: string): Validação estrita de formato de e-mail baseada em padrões modernos.
@uuid(version?: i32): Suporte universal a identificadores RFC 9562 (do v1 ao v8).
@url: Validação de endereços web compatível com a especificação WHATWG URL.
@e164: Validação do padrão internacional de números de telefone (ex: +5521999999999).

2.2 Numbers (Numéricos: i32, f64)
@positive e @nonnegative: Exigem valores maiores que zero ou maiores e iguais a zero.
@negative e @nonpositive: Exigem valores menores que zero ou menores e iguais a zero.
@multipleOf(n: i32): Verifica se o número é perfeitamente divisível por n (mapeia direto para a instrução srem ou frem no LLVM IR).

2.3 Localizados (Exclusivos do rsts para o mercado nacional)
@cpf: Validação matemática real dos dígitos verificadores de um CPF brasileiro.
@cnpj: Validação matemática real dos dígitos verificadores de um CNPJ brasileiro, lembrando que a nova regra permite caracteres alfanuméricos.
@cep: Validação estrita do formato de código postal brasileiro (CEP).

2.4 Infraestrutura e Hardware (Exclusivos do rsts para Backend)
@port: Garante que o valor numérico preenche uma porta TCP/UDP válida (entre 1 e 65535).
@macAddress: Validação física de endereços MAC de placas de rede.
@filePath: Verifica se a string respeita as regras de caminhos de arquivos do sistema operacional alvo (regras POSIX/Linux vs Windows).

Gramatica do Parser (Sem Ponto e Virgula)

Para garantir a melhor experiência de desenvolvimento, o tokenizador e o parser do rsts não exigirão o uso de ponto e vírgula para separar ou delimitar os atributos. O compilador utiliza o próprio caractere @ e a abertura e fechamento de delimitadores estruturais como âncoras na máquina de estados.

Arquitetura do Token do Lexer:

enum TokenKind {
AtSign,
Identifier,
OpenParen,
CloseParen,
StringLiteral,
NumberLiteral,
}

Algoritmo de Parsing (Pseudocódigo em Rust):

fn parse_interface_property(&mut self) -> Result<PropertyNode, ParseError> {
let mut attributes = Vec::new();

while self.check(TokenKind::AtSign) {
    self.consume(TokenKind::AtSign)?;
    let name = self.consume_identifier()?;
    
    let mut args = Vec::new();
    if self.match_token(TokenKind::OpenParen) {
        while !self.check(TokenKind::CloseParen) {
            args.push(self.parse_literal_expression()?);
            if self.match_token(TokenKind::Comma) { continue; }
        }
        self.consume(TokenKind::CloseParen)?;
    }
    
    attributes.push(ValidationAttribute { name, args });
}

let prop_name = self.consume_identifier()?;
self.consume(TokenKind::Colon)?;
let prop_type = self.parse_type()?;
self.match_token(TokenKind::Semicolon);

Ok(PropertyNode { name: prop_name, data_type: prop_type, attributes })
}

Pipeline do Codegen (Geracao de Codigo LLVM IR)

Para cada interface declarada que possua um ou mais Validation Attributes, o compilador gerará nos bastidores uma função de validação estática atrelada ao símbolo daquele tipo.

Exemplo de entrada no arquivo .rsts:

interface CriarUsuarioDto {
@min(3, "Nome muito curto")
nome: string;
}

Código gerado na Runtime interna em Rust (Conceito):

#[repr(C)]
pub struct CriarUsuarioDto {
pub nome: RstsString,
}

impl CriarUsuarioDto {
pub fn rsts_validate(&self) -> Result<(), Vec> {
let mut errors = Vec::new();

    if self.nome.len() < 3 {
        errors.push("Nome muito curto".to_string());
    }
    
    if errors.is_empty() { Ok(()) } else { Err(errors) }
}
}

Intercepção no LLVM IR (Instanciação de Objetos Literais):
Quando o compilador encontra a criação de um objeto do tipo CriarUsuarioDto, ele insere uma instrução de desvio condicional (br) logo após a alocação de memória:

; ... Alocação da struct %CriarUsuarioDto ...
call void @rsts_validate_CriarUsuarioDto(%CriarUsuarioDto* %1, %Result* %res)
%is_err = call i1 @rsts_result_is_err(%Result* %res)
br i1 %is_err, label %validation_failed, label %validation_success

validation_failed:
; Executa o Panic da Runtime do rsts interrompendo o fluxo ou devolvendo o erro para a API
call void @rsts_panic_validation(%Result* %res)
unreachable

validation_success:
; Segue o fluxo normal de execução do programa de forma segura na Stack
