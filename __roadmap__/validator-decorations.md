# Especificação e Plano de Implantação: Validator Decorations na rsts

> Estado: estão implementados a sintaxe, a AST, a validação semântica
> (alvo, argumentos, contradições, redundância e normalização), os diagnósticos,
> a formatação, o suporte de LSP (completion, hover e diagnostics), funções
> nativas geradas para interfaces e parâmetros decorados, a emissão de checks de
> validação em runtime para parâmetros nomeados, object literals tipados, object
> updates e variáveis de ambiente tipadas, com abort via
> `rsts_panic_validation` (mensagem em stderr e saída ≠ 0), e a base ABI para
> erro estruturado. Continuam pendentes: geração OpenAPI/Swagger, schemas HTTP recursivos e issues estruturadas detalhadas por campo/validator.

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
- [X] Implementar `@port()`, validando que o número é uma porta registrada entre 1024 e 49151, estaticamente para literais e em runtime para valores dinâmicos.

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
- [X] Reaproveitar o fato objetivo `@notEqual(0)` no codegen para evitar checks redundantes de divisão/resto por zero no mesmo parâmetro.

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
- [ ] Inserir chamadas de validação em fronteiras externas HTTP.
- [X] Inserir chamadas de validação em `.env` tipado, incluindo `@type`, validators e abort de startup via `rsts_panic_validation`.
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

- [X] Interromper automaticamente a requisição quando um erro de validação ocorrer em payload de handler HTTP no caminho de schemas HTTP por assinatura de handler.
- [X] Retornar HTTP `400 Bad Request` para erro de validação de entrada em schemas HTTP planos.
- [X] Emitir payload estruturado básico de erro para HTTP, sem abortar o processo.
- [X] Usar schemas/interfaces decoradas em uma pasta `schemas` como fonte de validação HTTP, no estilo de um provider de schemas: requests e responses são associados pela assinatura do handler (`(request: &CreateUserRequest): UserResponse`) e validados pelos campos decorados dos tipos declarados, sem introduzir decorators como `@body`, `@params` ou equivalentes nos handlers.
- [ ] Expandir schemas HTTP para arrays, objetos aninhados, campos opcionais e lista detalhada de `issues` por campo/validator.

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

- [X] Mapear variáveis de ambiente para `process.env` tipado a partir de `security.envFile`.
- [X] Validar variáveis de ambiente antes do boot da aplicação.
- [ ] Emitir `error[env-validation]` no terminal quando a validação falhar.
- [X] Impedir a inicialização do processo quando `.env` inválido for detectado.

### OpenAPI e Documentação

- [ ] Mapear validators para campos nativos do OpenAPI, como `minLength` e `minimum`.
- [ ] Emitir extensões `x-rsts-validator` para regras customizadas, como `@cpf`.
- [ ] Documentar diferenças entre validators que viram OpenAPI nativo e validators que exigem extensão.

### LSP e Editor

- [X] Implementar autocomplete de validators.
- [X] Implementar hover com descrição e assinatura dos validators.
- [X] Implementar diagnostics em tempo real para alvo inválido, argumento
      inválido e validator desconhecido.
- [X] Implementar diagnostics em tempo real para contradição e redundância.
- [X] Implementar quick fixes para adicionar mensagens de erro ausentes quando o usuário quiser explicitar uma mensagem customizada.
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

## 7. Plano de Fechamento: Validators de Formato e Documentos Brasileiros

> Objetivo imediato: fechar as brechas em que `@email`, `@cpf` e `@cnpj` aceitam valores inválidos, tanto na validação estática de literais quanto nos checks de runtime emitidos pelo codegen. O `@cnpj` deve seguir a nova regra brasileira alfanumérica: os 12 primeiros caracteres podem ser alfanuméricos e os 2 últimos caracteres continuam sendo dígitos verificadores numéricos.

### 7.1 Diagnóstico do Estado Atual

- [X] Confirmar com testes de regressão que `@email`, `@cpf` e `@cnpj` falham hoje para literais inválidos em object literals tipados e argumentos literais de parâmetros decorados.
- [X] Confirmar que `validate_literal_value` em `crates/rsts-core/src/validators.rs` cobre validators numéricos, strings simples, arrays e presença, mas ainda não avalia os validators de formato (`email`, `url`, `uuid`, `ip`, `e164`, `cep`, `cpf`, `cnpj`).
- [X] Confirmar que o codegen já emite chamadas runtime para `rsts_string_is_email`, `rsts_string_is_cpf` e `rsts_string_is_cnpj`, então a correção deve focar nos predicados runtime e em reaproveitá-los ou espelhá-los na validação estática.

### 7.2 Fonte Única de Validação de Formato

- [X] Criar helpers puros compartilháveis para validação de formato em Rust, evitando divergência entre validação estática e runtime.
- [X] Preferir funções internas sem FFI para a regra de negócio, por exemplo `is_email_text`, `is_cpf_text`, `is_cnpj_text`, `is_cep_text`, `is_e164_text`, `is_uuid_text`, `is_ip_text` e `is_url_text`.
- [X] Fazer os exports ABI de runtime (`rsts_string_is_*`) apenas converterem `*const c_char` para texto e chamarem esses helpers.
- [X] Fazer `validate_literal_value` chamar os mesmos helpers quando o valor decorado for uma string literal.
- [X] Manter os diagnósticos existentes (`validator-decorations-failed`) e as mensagens padrão já documentadas, sem criar códigos novos para esta etapa.

### 7.3 `@email`: Regra Mais Estrita

- [X] Substituir a validação atual, que só verifica presença de `@`, ponto no domínio e ausência de whitespace, por uma regra determinística mais restritiva.
- [X] Rejeitar e-mail vazio.
- [X] Rejeitar e-mail com mais de um `@`.
- [X] Rejeitar e-mail com local part vazia.
- [X] Rejeitar e-mail com domínio vazio.
- [X] Rejeitar e-mail com espaços ou caracteres de controle.
- [X] Rejeitar e-mail com ponto no começo ou no fim do local part ou domínio.
- [X] Rejeitar e-mail com pontos consecutivos.
- [X] Rejeitar e-mail com labels de domínio vazias.
- [X] Rejeitar e-mail com labels de domínio começando ou terminando com `-`.
- [X] Rejeitar e-mail com domínio sem pelo menos um ponto.
- [X] Rejeitar e-mail com TLD vazio ou com menos de 2 caracteres.
- [X] Aceitar local part ASCII com letras, números e caracteres comuns (`.`, `_`, `%`, `+`, `-`).
- [X] Aceitar domínio ASCII com labels alfanuméricas e `-`.
- [X] Documentar explicitamente no README que `@email` valida um subconjunto prático e previsível, não toda a gramática RFC completa.

### 7.4 `@cpf`: Validação Matemática Real

- [X] Normalizar CPF removendo pontuação aceita (`.` e `-`) e rejeitando qualquer outro caractere.
- [X] Aceitar CPF compacto no formato `00000000000`.
- [X] Aceitar CPF mascarado no formato `000.000.000-00`.
- [X] Rejeitar sequências com todos os dígitos iguais, como `00000000000` e `11111111111`.
- [X] Implementar o primeiro dígito verificador com pesos `10..2`.
- [X] Implementar o segundo dígito verificador com pesos `11..2`.
- [X] Aplicar a regra de módulo 11: resto menor que `2` vira `0`; caso contrário o dígito é `11 - resto`.
- [X] Cobrir CPFs válidos conhecidos e inválidos por formato, repetição e dígito verificador errado.

### 7.5 `@cnpj`: Nova Regra Alfanumérica

- [X] Normalizar CNPJ aceitando formato compacto e mascarado.
- [X] Aceitar CNPJ compacto novo no formato `AAAAAAAAAAAA00`, onde os 12 primeiros caracteres são alfanuméricos e os 2 últimos são dígitos.
- [X] Aceitar CNPJ mascarado novo no formato `AA.AAA.AAA/AAAA-00`.
- [X] Aceitar letras ASCII em maiúsculas e minúsculas nos 12 primeiros caracteres, normalizando para maiúsculas antes do cálculo.
- [X] Rejeitar letras ou símbolos nos 2 últimos caracteres.
- [X] Rejeitar qualquer caractere fora de `[0-9A-Za-z]` nas 12 primeiras posições após remover máscara.
- [X] Converter cada caractere base pelo valor `ASCII - 48` para cálculo do CNPJ alfanumérico.
- [X] Usar os pesos oficiais do CNPJ para os 12 caracteres base.
- [X] Calcular o primeiro dígito verificador do CNPJ alfanumérico.
- [X] Calcular o segundo dígito usando os 12 caracteres base mais o primeiro dígito.
- [X] Manter os dígitos verificadores finais como números de `0` a `9`.
- [X] Manter compatibilidade com CNPJs numéricos válidos existentes, pois eles são um subconjunto da nova regra alfanumérica.
- [X] Atualizar README e exemplos com CNPJ numérico válido.
- [X] Atualizar README e exemplos com CNPJ alfanumérico válido.
- [X] Atualizar README e exemplos com CNPJ inválido por letra nos dois últimos caracteres.
- [X] Atualizar README e exemplos com CNPJ inválido por dígito verificador.

### 7.6 Testes Automatizados

- [X] Adicionar testes unitários em `crates/rsts-runtime/src/strings.rs` para `rsts_string_is_email`.
- [X] Adicionar testes unitários em `crates/rsts-runtime/src/strings.rs` para `rsts_string_is_cpf`.
- [X] Adicionar testes unitários em `crates/rsts-runtime/src/strings.rs` para `rsts_string_is_cnpj`.
- [X] Cobrir casos válidos, inválidos por formato e inválidos por dígito nos testes de runtime.
- [X] Adicionar testes em `crates/rsts-core/tests/unit/type_checker.rs` cobrindo `validator-decorations-failed` para string literals inválidas em object literal atribuído a interface decorada.
- [X] Adicionar testes em `crates/rsts-core/tests/unit/type_checker.rs` cobrindo `validator-decorations-failed` para string literals inválidas em argumento literal passado para parâmetro decorado.
- [X] Adicionar testes em `crates/rsts-core/tests/unit/analysis.rs` garantindo que o range primário do erro aponta para o literal inválido ou para o campo literal correto, seguindo a regra do `AGENTS.md`.
- [X] Atualizar testes de codegen em `crates/rsts-codegen/tests/unit/codegen.rs` para garantir que as chamadas ABI continuam sendo emitidas para valores dinâmicos.
- [X] Adicionar teste executável no `../hello-rsts` em uma pasta temática de validator decorations, com exemplos válidos para `@email`, `@cpf` e `@cnpj`.

### 7.7 Documentação e Experiência de Editor

- [X] Atualizar a seção de Validator Decorations no `README.md` com as regras exatas de `@email`, `@cpf` e `@cnpj`.
- [X] Atualizar hover/completion dos validators se a descrição atual ficar vaga, especialmente para explicar o CNPJ alfanumérico.
- [ ] Garantir que a mensagem padrão continue em inglês e que mensagens customizadas com acentos sejam preservadas corretamente no terminal e no LSP.
- [X] Confirmar que erros, warnings e infos no editor possuem range preciso para cada novo caso coberto.

### 7.8 Ordem de Implementação Recomendada

1. Adicionar testes de regressão que reproduzem o bug atual.
2. Extrair helpers puros de validação de formato.
3. Implementar `@email` mais estrito.
4. Implementar CPF com dígitos verificadores.
5. Implementar CNPJ alfanumérico com dígitos verificadores numéricos.
6. Ligar os helpers em `validate_literal_value`.
7. Revalidar codegen/runtime para valores dinâmicos.
8. Atualizar README, hover/completion se necessário e exemplos em `../hello-rsts`.
9. Executar `cargo fmt --all -- --check`, `cargo test --workspace`, `cargo check --workspace --all-targets`, `npm run check` e `npm run build` quando houver mudança na extensão.

## 8. Code Review de Implementação em 2026-07-04

### 8.1 Estado Confirmado no Código

- [X] Parser, AST, ranges de decorators e argumentos, múltiplos decorators por alvo e decorators em propriedades/parâmetros estão implementados em `crates/rsts-core`.
- [X] Catálogo semântico de validators, assinaturas, alvo permitido, argumentos literais, mensagens padrão, normalização, redundância e contradições estão centralizados em `crates/rsts-core/src/validators.rs`.
- [X] Validação estática de literais cobre `@equal`, `@notEqual`, `@in`, `@notIn`, validators numéricos básicos, `@powerOfTwo`, tamanho/conteúdo de strings, `@email`, `@cpf`, `@cnpj`, `@cep`, tamanho/unicidade de arrays e presença opcional.
- [X] Codegen emite funções ocultas para interfaces nomeadas decoradas e parâmetros decorados, com nomes como `rsts_validate_<InterfaceName>` e `rsts_validate_param_<function>_<parameter>_<type>`.
- [X] Codegen emite checks runtime para object literals tipados, object updates, parâmetros decorados e variáveis de ambiente tipadas.
- [X] Runtime aborta falhas implícitas por `rsts_panic_validation`, escrevendo em stderr e encerrando com status diferente de zero.
- [X] ABI estruturada inicial existe em `RstsValidationIssue`, `RstsValidationError` e `rsts_validation_error_has_issues`, mas ainda não há fluxo de retorno estruturado conectado ao codegen.
- [X] `.env` tipado está implementado: `security.envFile`, `@type`, validators, `.env.example`, diagnóstico no LSP, validação em build, validação no startup do binário gerado e getters tipados de `process.env`.
- [X] LSP oferece diagnostics, hover e completion para validators e possui quick fix específico para comentar decorators crus em `.env` com `export`.
- [X] README documenta Validator Decorations, `.env` tipado e o intervalo atual de `@port()` como 1024..=49151.

### 8.2 Pendências em Fases

- [X] Fase 1: Fechar paridade entre validação estática e runtime para validators de string de formato: implementar validação estática de literais para `@url`, `@uuid`, `@ip`, `@ipv4`, `@ipv6`, `@e164` e `@regex`.
- [X] Fase 1: Mover os predicados puros de `@url`, `@uuid`, `@ip`, `@ipv4`, `@ipv6` e `@e164` para `crates/rsts-validators`, como já foi feito para `@email`, `@cep`, `@cpf`, `@cnpj` e processamento de `.env`, para evitar divergência entre análise semântica e runtime.
- [X] Fase 1: Completar codegen runtime para `@equal` em tipos numéricos e booleanos.
- [X] Fase 1: Completar codegen runtime para `@notEqual` em booleanos.
- [X] Fase 1: Completar codegen runtime para `@powerOfTwo` em inteiros nativos.
- [X] Fase 1: Definir e implementar semântica real de `@safeInteger`: inteiros nativos do rsts já são seguros pelo tipo; floats precisam ser finitos, integrais e exatamente representáveis como inteiro no tipo float usado.
- [X] Fase 1: Adicionar testes de regressão de codegen/runtime para cada lacuna acima com valor dinâmico, porque os testes estáticos de literal não detectam ausência de check emitido.

- [X] Fase 2: Implementar narrowing por fatos semânticos além do reaproveitamento pontual de `@notEqual(0)` no codegen de divisão/resto.
- [X] Fase 2: Transformar validators objetivos em fatos reutilizáveis no Type Checker: `@equal`, `@notEqual`, `@in`, `@notIn`, bounds numéricos, bounds de `length`/items e `@notNull`/`@required` agora alimentam narrowing e warnings `validator-decorations-impossible-condition` / `validator-decorations-redundant-condition` quando uma condição é provadamente falsa ou verdadeira.

- [X] Fase 3: Implementar retorno estruturado de validação para HTTP, sem abortar o processo em erro de payload de entrada.
- [X] Fase 3: Integrar schemas/interfaces decoradas da pasta `schemas` ao runtime HTTP para validar request e response e retornar `400 Bad Request` ou erro estruturado equivalente sem abortar o processo.
- [X] Fase 3: Definir como schemas de body/query/path/header/response serão associados às rotas, mantendo validators nos campos dos schemas e evitando decorators específicos como `@body` ou `@params` nos handlers; a associação inicial é inferida pela assinatura do handler.
- [ ] Fase 3 follow-up: Suportar schemas HTTP recursivos com arrays, objetos aninhados, opcionais, status customizável e issues estruturadas por campo/validator.

- [ ] Fase 4: Implementar geração OpenAPI a partir de interfaces, tipos e validators, mapeando validators nativos (`minLength`, `maximum`, `pattern`, etc.) e emitindo extensões `x-rsts-validator` para regras sem equivalente direto.

- [X] Fase 5: Ampliar quick fixes do LSP para validators fora de `.env`, incluindo sugestões para remover redundâncias, corrigir alvo incompatível quando houver tipo óbvio e adicionar mensagem customizada.
- [X] Fase 5: Avaliar uma política opcional de mensagens customizadas por fronteira externa, sem tornar mensagens customizadas obrigatórias para invariantes internas; decisão atual: não criar configuração obrigatória em `rsts.json` ainda, e oferecer quick fix manual "Add custom validator message" em diagnostics de validators.

### 8.3 Erros, Bugs e Inconsistências Encontrados

- [ ] Inconsistência corrigida neste documento: o plano antigo dizia que `@port()` aceitava 1..65535, mas o código, os testes e o README implementam 1024..=49151 como intervalo de portas registradas; manter esse intervalo ou renomear/redefinir o validator se a intenção voltar a ser porta TCP/UDP genérica.
- [X] Bug de paridade corrigido: `validate_literal_value` agora cobre `@url`, `@uuid`, `@ip`, `@ipv4`, `@ipv6`, `@e164` e `@regex`.
- [X] Bug de codegen corrigido: `@equal` agora emite check runtime para números e booleanos dinâmicos.
- [X] Bug de codegen corrigido: `@notEqual` agora emite check runtime para booleanos dinâmicos.
- [X] Bug de codegen corrigido: `@powerOfTwo` agora emite check runtime para inteiros nativos dinâmicos.
- [X] Bug/semântica incompleta corrigida: `@safeInteger` agora possui semântica nativa do rsts, com inteiros nativos seguros por tipo e floats validados por integralidade, finitude e representação inteira exata.
- [ ] Risco de documentação: o catálogo marca vários validators como implementados, mas alguns estão implementados apenas como registro/semântica estática parcial ou runtime parcial; cada item do catálogo deveria distinguir registro, validação estática de literal e codegen runtime.
- [X] Risco de consistência mitigado: `@url`, `@uuid`, `@ip`, `@ipv4`, `@ipv6` e `@e164` agora usam helpers puros compartilhados em `rsts-validators`.
- [ ] Risco de diagnóstico: falhas runtime de validators em campos de interface/object update reportam o nome simples do campo, não necessariamente o caminho completo do objeto; para HTTP/OpenAPI isso será insuficiente para issues estruturadas por campo.
- [ ] Inconsistência planejada: o item "Emitir `error[env-validation]`" ainda está pendente porque a implementação atual usa códigos específicos como `env-value-invalid`, `env-missing-type`, `env-missing-value`, `env-export-raw-decorator`, `env-undefined-reference` e `env-cyclic-reference`; decidir se `env-validation` deve existir ou se o plano deve ser renomeado para os códigos reais.

### 8.4 Sugestões de Melhoria e Segurança

- [ ] Criar uma matriz oficial por validator com colunas "registered", "target/args checked", "literal checked", "runtime checked", "env checked", "HTTP checked", "OpenAPI mapped" e "tests", para impedir que um validator seja considerado completo com apenas parte do pipeline.
- [ ] Adicionar testes negativos executáveis para valores dinâmicos, não só testes de IR, garantindo que binários gerados abortem para `@equal`, `@notEqual`, `@powerOfTwo`, `@safeInteger`, formatos e regex quando a entrada vier de variável/parâmetro.
- [ ] Centralizar todos os predicados puros em `rsts-validators` e fazer runtime/semantic analysis chamarem a mesma regra sempre que o validator for determinístico.
- [X] Separar explicitamente dois modos de falha no codegen para HTTP: invariantes internas continuam abortando com `rsts_panic_validation`, enquanto schemas HTTP usam predicates de validação e resposta HTTP estruturada sem encerrar o processo.
- [ ] Garantir que erros estruturados carreguem `target`, `validator`, `message`, range/caminho lógico e valor omitido/mascarado conforme sensibilidade, principalmente para `.env` e HTTP.
- [ ] Para `.env`, evitar ecoar valores sensíveis em mensagens futuras; a implementação atual de `env-value-invalid` pode incluir o valor inválido no diagnóstico de tipo, o que é útil para UX mas arriscado para secrets em logs de CI.
- [ ] Para HTTP, limitar tamanho e profundidade dos payloads antes de validação detalhada para evitar custo excessivo em validators como `@unique` estrutural.
- [ ] Para `@regex`, manter proibição de look-around/backreference enquanto o runtime usar o crate `regex`, e documentar que a validação é compatível com regex Rust, não JavaScript completo.
- [ ] Para `@unique` em arrays grandes, avaliar limite, estratégia O(n log n)/hash quando possível ou diagnóstico/perfil, porque a igualdade estrutural por pares pode ficar cara.
- [ ] Para `@in`/`@notIn`, validar que arrays de argumentos são homogêneos e compatíveis com o alvo, ou melhorar diagnósticos quando candidatos incompatíveis forem ignorados pelo codegen.
