# Especificação e Plano de Implantação: Validator Decorations na rsts

> Estado: estão implementados a sintaxe, a AST, a validação semântica
> (alvo, argumentos, contradições, redundância e normalização), os diagnósticos,
> a formatação, o suporte de LSP (completion, hover e diagnostics), funções
> nativas geradas para interfaces e parâmetros decorados, a emissão de checks de
> validação em runtime para parâmetros nomeados, object literals tipados e object
> updates, com abort via `rsts_panic_validation` (mensagem em stderr e saída ≠ 0),
> e a base ABI para erro estruturado. Continuam pendentes: narrowing completo por
> fatos semânticos no Type Checker e as integrações externas (HTTP, `.env`,
> OpenAPI) e quick fixes do LSP.

## 1. Visão Geral e Filosofia de Design

- [ ] Implementar Validator Decorations como anotações nativas da linguagem rsts,
      resolvidas em tempo de compilação e injetadas no runtime.
- [ ] Eliminar a necessidade de bibliotecas externas, como Zod, e de chamadas
      manuais de parse para validação de dados.
- [ ] Garantir validação inegociável: a tentativa de instanciar um tipo ou
      receber um dado inválido deve interceptar o fluxo do programa
      imediatamente.
- [ ] Interpretar atributos pelo compilador e gerar funções físicas de validação
      no LLVM IR sem custo de reflection em runtime.
- [ ] Restringir o escopo inicial a propriedades de estruturas (`interface` e
      `type` object), parâmetros de função, handlers HTTP e variáveis de
      ambiente (`.env`).
- [ ] Converter validators em fatos semânticos no Type Checker, por exemplo
      `@notEqual(0)` implicar que `b != 0`, permitindo otimizações e diagnósticos
      de condições impossíveis.

## 2. Sintaxe e Locais Permitidos

- [X] Permitir decorators sem exigir ponto e vírgula para delimitá-los.
- [X] Usar o caractere `@` e delimitadores estruturais como âncoras sintáticas.
- [ ] Suportar validators em interfaces de variáveis de ambiente.

```rsts
interface Env {
    @port()
    PORT: i32;

    @url()
    DATABASE_URL: string;
}
```

- [X] Suportar validators em propriedades de `interface`.
- [X] Suportar validators em propriedades de `type` object.
- [X] Suportar mensagens customizadas opcionais nos validators.

```rsts
interface UserInput {
    @minLength(3, "O campo nome deve ter no mínimo 3 caracteres")
    name: string;

    @email()
    email: string;

    @cpf("CPF inválido")
    cpf: string;
}
```

- [X] Suportar validators em parâmetros de função.
- [X] Suportar validators em parâmetros de handlers HTTP.

```rsts
const divide = (a: f64, @notEqual(0) b: f64): f64 => a / b;
```

- [ ] Adiar decorators diretamente no retorno de funções, por exemplo
      `(): @min(0) i32`, até que campos e parâmetros estejam consolidados.

## 3. Catálogo Completo de Validators

> Nesta etapa, os itens marcados no catálogo estão registrados para sintaxe,
> assinatura e compatibilidade estática de tipo. A execução real das validações
> em runtime continua controlada pela seção "Codegen e Runtime".

### Numéricos

- [X] Implementar `@min(value, msg?)`.
- [X] Implementar `@max(value, msg?)`.
- [X] Implementar `@range(min, max, msg?)`.
- [X] Implementar `@positive()`.
- [X] Implementar `@negative()`.
- [X] Implementar `@nonNegative()`.
- [X] Implementar `@nonPositive()`.
- [X] Implementar `@equal(value, msg?)`.
- [X] Implementar `@notEqual(value, msg?)`.
- [X] Implementar `@integer()`.
- [X] Implementar `@safeInteger()`.
- [X] Implementar `@multipleOf(n)`, mapeando para `srem`/`frem` no LLVM IR
      quando aplicável.
- [X] Implementar `@powerOfTwo()`.
- [X] Implementar `@port()`, validando que o número é uma porta TCP/UDP válida
      (1 a 65535), estaticamente para literais e em runtime para valores
      dinâmicos.

### Strings

- [X] Implementar `@minLength(len, msg?)`.
- [X] Implementar `@maxLength(len, msg?)`.
- [X] Implementar `@length(exact, msg?)`.
- [X] Implementar `@notEmpty()`.
- [X] Implementar `@notBlank()`.
- [X] Implementar `@isTrimmed()`, validando que o texto já está sem espaços nas
      extremidades, sem transformar o valor.
- [X] Implementar `@isLowercase()`, validando que o texto já está em minúsculas,
      sem transformar o valor.
- [X] Implementar `@isUppercase()`, validando que o texto já está em maiúsculas,
      sem transformar o valor.
- [X] Implementar `@startsWith(prefix)`.
- [X] Implementar `@endsWith(suffix)`.
- [X] Implementar `@includes(value)`.
- [X] Registrar `@regex(/pattern/flags, msg?)`, validando assinatura, alvo e padrão
      literal em tempo de compilação quando possível e emitindo validação nativa
      em runtime.
- [X] Implementar `@email(msg?)`.
- [X] Implementar `@url()`.
- [X] Implementar `@uuid(version?)`, com suporte RFC 9562 de v1 a v8.
- [X] Implementar `@ip()`.
- [X] Implementar `@ipv4()`.
- [X] Implementar `@ipv6()`.
- [X] Implementar `@e164()`.

### Coleções, Enums e Nullability

- [X] Implementar `@minItems(v)`.
- [X] Implementar `@maxItems(v)`.
- [X] Implementar `@lengthItems(v)`.
- [X] Implementar `@notEmptyItems()`.
- [X] Implementar `@unique()`.
- [X] Implementar `@in(values)`.
- [X] Implementar `@notIn(values)`.
- [X] Implementar `@notNull()`.
- [X] Implementar `@required()` para fronteiras externas, como JSON body e
      `.env`, onde campo ausente deve ser reportado de forma explícita.
- [X] Implementar `@optional()` para alinhar com o Zod: marca um valor `T?` como
      explicitamente opcional (complemento de `@required`). Exige um alvo
      nullable (`T?`) e é permissivo em runtime (nunca aborta).

### Localizados para o Mercado Nacional

- [X] Fazer validators localizados aceitarem, por padrão, formato estrito apenas
      com dígitos e formato pontuado/mascarado (`format: "both"`).
- [X] Registrar `@cpf(msg?)` para string, deixando pendente a validação matemática real dos dígitos
      verificadores.
- [X] Registrar `@cnpj(msg?)` para string, deixando pendente a validação dos
      dígitos verificadores compatível com a nova regra alfanumérica.
- [X] Registrar `@cep(msg?)` para string e aceitar `00000000` ou `00000-000`
      em runtime.

## 4. Arquitetura do Compilador e Pipeline

### Parser

- [X] Adicionar suporte léxico ao caractere `@` quando necessário.
- [X] Adicionar nós de AST para decorators e seus argumentos.
- [X] Implementar a gramática simplificada:

```ebnf
Decorator          ::= "@" Identifier ("(" ArgumentList? ")")?
DecoratedProperty  ::= Decorator* Identifier ":" Type ";"?
ArgumentList       ::= Expression ("," Expression)*
```

- [X] Permitir múltiplos decorators no mesmo alvo.
- [X] Localizar ranges precisos do decorator para diagnósticos e LSP.
- [X] Preservar ranges explícitos de cada argumento na AST.

### Type Checker e Regras Semânticas

- [X] Validar a compatibilidade do decorator com o tipo estático do alvo.
- [X] Emitir `error[validator-decorations-invalid-target]` quando um validator for aplicado
      a um tipo incompatível, por exemplo `@min` em `string`.
- [X] Validar tipos e quantidade de argumentos de cada validator.
- [X] Emitir `error[validator-decorations-invalid-argument]` para argumentos inválidos.
- [X] Emitir `error[validator-decorations-unknown]` para validators inexistentes.
- [X] Normalizar a lista de decorators para que a ordem não altere o resultado.
- [X] Detectar contradições, como `@min(10)` combinado com `@max(5)`.
- [X] Emitir `error[validator-decorations-contradictory]` para regras incompatíveis.
- [X] Validar em tempo de compilação valores literais de object literals
      checados contra tipos decorados.
- [X] Validar em tempo de compilação argumentos literais passados para
      parâmetros decorados.
- [X] Emitir `error[validator-decorations-failed]` quando um literal violar um validator
      avaliável estaticamente.
- [X] Manter `validator-decorations-failed` como erro da linguagem, não como
      regra configurável do `rsts-lint`.
- [X] Emitir `error[validator-decorations-redundant]` para regras redundantes,
      como `@min(1)` combinado com `@min(5)`, sem permitir desativação via lint.
- [ ] Converter validators em fatos semânticos para narrowing quando a relação for objetiva.
- [X] Reaproveitar o fato objetivo `@notEqual(0)` no codegen para evitar checks
      redundantes de divisão/resto por zero no mesmo parâmetro.

### Codegen e Runtime

- [X] Emitir checks runtime internos para validators numéricos em parâmetros
      nomeados, object literals tipados e object updates.
- [X] Emitir checks runtime internos para validators diretos de string e
      formatos comuns em parâmetros nomeados, object literals tipados e object
      updates.
- [X] Emitir checks runtime internos para validators de tamanho de arrays e
      presença opcional em parâmetros nomeados, object literals tipados e object
      updates.
- [X] Emitir checks runtime internos para `@unique`, `@in` e `@notIn` em
      valores primitivos e strings.
- [X] Definir igualdade estrutural runtime para permitir `@unique` em arrays de objetos e tuplas.
- [X] Gerar uma função estática oculta de validação para cada estrutura com
      decorators.
- [X] Definir a convenção de nome para funções geradas, por exemplo
      `rsts_validate_UserInput`.
- [X] Inserir chamadas de validação em object literals atribuídos diretamente a
      tipos decorados.
- [X] Inserir chamadas de validação em object updates de tipos decorados.
- [X] Inserir chamadas de validação em parâmetros decorados.
- [ ] Inserir chamadas de validação em fronteiras externas, como HTTP e `.env`.
- [X] Definir um tipo estruturado de erro de validação no runtime.
- [X] Implementar panic/abort de validação para contextos internos em que dado
      inválido deve interromper o programa, via runtime `rsts_panic_validation`
      (mensagem em stderr e saída com status diferente de zero).
- [ ] Implementar retorno estruturado de erro para contextos HTTP.

```llvm
; Instanciação da Struct %UserInput
call void @rsts_validate_UserInput(%UserInput* %1, %Result* %res)
%is_err = call i1 @rsts_result_is_err(%Result* %res)
br i1 %is_err, label %validation_failed, label %validation_success

validation_failed:
  call void @rsts_panic_validation(%Result* %res)
  unreachable

validation_success:
  ; Segue a execução segura na Stack
```

## 5. Integrações de Ecossistema

### HTTP Runtime

- [ ] Interromper automaticamente a requisição quando um erro de validação
      ocorrer em payload de handler HTTP.
- [ ] Retornar HTTP `400 Bad Request` para erro de validação de entrada.
- [ ] Emitir payload estruturado de erro.

```json
{
  "error": "ValidationError",
  "message": "Invalid request body",
  "issues": [
    { "field": "email", "validator": "email", "message": "E-mail inválido" }
  ]
}
```

### Inicialização do `.env`

- [ ] Mapear variáveis de ambiente para a interface `Env`.
- [ ] Validar variáveis de ambiente antes do boot da aplicação.
- [ ] Emitir `error[env-validation]` no terminal quando a validação falhar.
- [ ] Impedir a inicialização do processo quando `.env` inválido for detectado.

### OpenAPI e Documentação

- [ ] Mapear validators para campos nativos do OpenAPI, como `minLength` e
      `minimum`.
- [ ] Emitir extensões `x-rsts-validator` para regras customizadas, como `@cpf`.
- [ ] Documentar diferenças entre validators que viram OpenAPI nativo e
      validators que exigem extensão.

### LSP e Editor

- [X] Implementar autocomplete de validators.
- [X] Implementar hover com descrição e assinatura dos validators.
- [X] Implementar diagnostics em tempo real para alvo inválido, argumento
      inválido e validator desconhecido.
- [X] Implementar diagnostics em tempo real para contradição e redundância.
- [ ] Implementar quick fixes para adicionar mensagens de erro ausentes quando
      houver política de projeto exigindo mensagens customizadas.
- [X] Fornecer mensagens de erro padrão quando o usuário não informar mensagem
      customizada.

## 6. MVP Recomendado

- [X] Implementar parser e AST para decorators em propriedades e parâmetros.
- [X] Implementar type checking de alvo e argumentos.
- [X] Implementar validators numéricos básicos: `@min`, `@max`, `@range`,
      `@notEqual`.
- [X] Implementar validators de string básicos: `@minLength`, `@maxLength`,
      `@notEmpty`, `@email`.
- [X] Implementar runtime nativo para `@regex`.
- [ ] Implementar codegen/runtime para retorno estruturado de validação explícita.
- [X] Implementar base ABI de erro estruturado no runtime.
- [X] Implementar codegen/runtime inicial para validators numéricos internos.
- [X] Implementar diagnostics, hover e completion no LSP.
- [X] Implementar exemplo executável em `../hello-rsts`.
- [X] Atualizar o `README.md` principal quando a superfície da linguagem estiver
      disponível.
