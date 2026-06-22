# Roadmap da linguagem rsts

Objetivo: oferecer binários nativos rápidos e segurança de memória inspirada em
Rust, preservando uma sintaxe familiar para quem desenvolve em TypeScript. O
foco inicial é software de backend e ferramentas de linha de comando, não o
JavaScript executado em navegadores.

## Implementado

- [x] Projetos com manifesto `rsts.json` e ponto de entrada configurável
- [x] Lexer e parser para arquivos `.rsts`
- [x] `rsts fmt` — formatador de código nativo com configuração `rsts-fmt.json`
- [x] Tipos `i32`, `i64`, `f32`, `f64`, `bool`, `string` e `void`
- [x] Variáveis imutáveis com `const` e mutáveis com `let`
- [x] Anotações de tipo obrigatórias em declarações, com contextual typing para callbacks
- [x] Operadores aritméticos `+`, `-`, `*`, `/`, `%`, `**`
- [x] Operadores relacionais `>`, `<`, `>=`, `<=`, `===`, `!==`
- [x] Operadores lógicos `&&`, `||`, `!`
- [x] Operadores de atribuição composta `+=`, `-=`, `*=`, `/=`, `%=`, `**=`
- [x] Operadores de atribuição lógica `&&=`, `||=`, `??=`
- [x] Funções com parâmetros e retorno tipados
- [x] Condicionais `if` / `else`
- [x] Laços `while`
- [x] Laços `for` no formato TypeScript
- [x] Escopos léxicos em blocos
- [x] Tipos opcionais `T?`, `null`, `??`, `?.` e unwrap `!`
- [x] Ownership básico e invalidação após move para valores não `Copy`
- [x] Empréstimos imutáveis `&T` e mutáveis `&mut T`
- [x] Verificações básicas de exclusividade de empréstimos em compilação
- [x] Geração de LLVM IR e binários nativos
- [x] Perfis debug (`-O0`) e release (`-O3`) com `--release`
- [x] `console.log`, `console.error` e `console.warn` básicos
- [x] Leitura e escrita síncrona com `readFileSync` e `writeFileSync` de `rsts:fs`
- [x] Módulos locais com imports nomeados, aliases, exports por declaração e detecção de ciclos
- [x] Módulos nativos com prefixo `rsts:`, começando por `rsts:fs`
- [x] Language Server básico com diagnósticos, hover, definição, completion e auto-import
- [x] Diagnósticos estruturados com código, arquivo, linha, coluna e trecho do código
- [x] Resolução de nomes, tabela de símbolos e spans para todos os nós semânticos
- [x] Verificação de tipos em expressões, operadores, atribuições, chamadas e retornos
- [x] Verificação de assinaturas importadas entre módulos
- [x] Interfaces estruturais, object literals e acesso tipado a propriedades
- [x] Comentários de linha `//` e de bloco `/* ... */`, incluindo syntax highlighting no VS Code
- [x] Métodos funcionais de arrays com callbacks síncronos tipados e inferência contextual

## Prioridade imediata: completude básica da linguagem

Antes de ampliar HTTP, banco de dados, concorrência ou outras plataformas,
fechar as construções cotidianas abaixo. Esses itens devem permanecer à frente
de funcionalidades grandes enquanto ainda houver lacunas básicas.

### Correções semânticas prioritárias

- [x] Garantir curto-circuito real de `&&`, `||` e `??`, sem avaliar o operando direito desnecessariamente
- [x] Tornar `?.` lazy no codegen e propagar `null` com o tipo opcional correto
- [x] Validar unwrap `!` em runtime e emitir erro controlado em vez de dereferenciar `null`
- [x] Definir e testar divisão por zero, overflow aritmético e casts fora do intervalo em debug e release
- [x] Auditar avaliação única e ordem esquerda-para-direita de operandos, argumentos e callbacks

### Expressões e operadores

- [x] Operadores unários numéricos `-value` e `+value`
- [x] Incremento e decremento prefixo e postfixo: `++value`, `value++`, `--value`, `value--`
- [ ] Operadores bitwise `&`, `|`, `^`, `~`, `<<`, `>>` e `>>>`, incluindo atribuições compostas
- [x] Operador condicional ternário `condition ? whenTrue : whenFalse`
- [ ] Operador `as` para type assertions (`value as Type`)
- [ ] Operadores de narrowing `typeof` e `in`, compartilhados pelo compilador e LSP
- [ ] `typeof` type query operator para reuso de tipos (`type T = typeof expr`)
- [ ] Literais numéricos hexadecimais, binários, octais, notação científica e separadores `_`
- [ ] Conversões numéricas explícitas, com regras documentadas para truncamento, sinal, overflow e divisão por zero

### Controle de fluxo

- [x] `break` e `continue` com validação de contexto
- [x] Encadeamento `else if`
- [ ] Laço `do ... while`
- [ ] Laço `for...of` para iteração sobre arrays
- [ ] `switch` com `case`, `default`, fallthrough explícito e análise de fluxo
- [ ] Código inalcançável e validação consistente de todos os caminhos de retorno

### Funções e declarações

- [x] Parâmetros opcionais, valores padrão e parâmetros rest
- [x] Inferência de retorno para funções nomeadas sem anotação explícita
- [x] Desestruturação de arrays e objetos em declarações e parâmetros
- [ ] Operadores spread e rest para arrays e objetos
- [ ] Type aliases, tipos literais, unions e narrowing correspondente
- [ ] Modificadores `readonly` para referências, propriedades e arrays

### Tipos e biblioteca essencial

- [x] API nativa de `string`: `length`, `charAt`, `charCodeAt`, `indexOf`, `lastIndexOf`, `includes`, `startsWith`, `endsWith`, `slice`, `substring`, `trim`, `trimStart`, `trimEnd`, `toLowerCase`, `toUpperCase`, `split`, `concat`, `replace`, `repeat`, `padStart` e `padEnd`
- [ ] Interpolação e conversão explícita para string de todos os tipos primitivos
- [ ] `Array.isArray` e métodos essenciais ainda ausentes, com matriz de compatibilidade documentada
- [ ] Objetos com propriedades opcionais, readonly, atualização imutável e verificação de excesso de propriedades
- [ ] Definir os equivalentes seguros de `unknown`, `never` e `undefined`, sem introduzir `any` implicitamente
- [ ] `as const` para literais profundamente imutáveis com tipo widening controlado
- [ ] Comentários de documentação `/** ... */` integrados a hover, completion e futura geração automática de documentação

### Ordem recomendada para os próximos ciclos

1. Corrigir short-circuit, optional chaining, unwrap, divisão por zero e ordem de avaliação.
2. ~~Operadores unários, incremento/decremento, `break`, `continue`, `else if`, ternário e literais numéricos completos.~~ ✅ concluído
3. ~~API nativa de `string`~~ ✅ concluída
4. Parâmetros opcionais/default/rest, inferência de retorno e desestruturação.
5. Bitwise, `do ... while`, `switch`, spread/rest e refinamento da análise de fluxo.
6. Type aliases, unions, tipos literais, `readonly`, `unknown` e `never`.

## Próximos fundamentos da linguagem

- [ ] Análise de fluxo para ownership, moves e nullability em todos os caminhos
- [ ] Lifetimes e validação de referências que escapam do escopo
- [ ] Destruição determinística (`Drop`) para valores com recursos
- [x] Arrays tipados, mutáveis e com indexação verificada em runtime
- [ ] Slices emprestados com integração ao borrow checker
- [ ] Tuplas e structs
- [ ] Enums algébricos nativos, fechados e nominais, sem reproduzir o objeto JavaScript emitido pelo TypeScript
- [ ] Variantes de enum unitárias, com payload posicional e com campos nomeados
- [ ] Representação LLVM discriminada (`tag` + payload), com layout estável somente quando declarado explicitamente para FFI ou persistência
- [ ] Proibir enums heterogêneos e conversões implícitas de inteiros ou strings; parsing, serialização e acesso ao nome da variante devem ser explícitos
- [ ] Pattern matching com checagem de exaustividade e detecção de braços inalcançáveis
- [ ] Generics, traits e bounds completos
- [x] Funções genéricas nomeadas com sintaxe `<T>`, argumentos explícitos, inferência por argumentos, constraints `extends` e substituição recursiva de tipos
- [x] Monomorfização LLVM sob demanda, com uma especialização reutilizável por combinação concreta de tipos
- [ ] Funções genéricas como valores, múltiplas constraints e bounds equivalentes a traits
- [x] Contextual typing de arrow functions em callbacks e valores de função, com inferência de parâmetros e retorno
- [ ] Closures com captura de ambiente completa
- [x] Closure conversion nativa para capturas por valor de tipos `Copy`, com representação `{ function, environment }` e chamadas indiretas via LLVM
- [x] ABI tipada para callbacks síncronos, com liberação de ambientes temporários e preservação de closures armazenadas
- [ ] Captura de recursos não-`Copy`, escolha entre move/borrow e validação de closures que escapam do escopo
- [ ] Compatibilidade progressiva com a superfície moderna do TypeScript 7, com matriz explícita de recursos suportados, divergentes e pendentes
- [ ] Imports default e por namespace, reexports e resolução de pacotes externos
- [ ] Visibilidade pública e privada
- [ ] Tratamento de erros com tipos equivalentes a `Result<T, E>` e `?`
- [ ] Operações `unsafe` isoladas e auditáveis para FFI e baixo nível

## Plataforma de backend

- [x] Métodos nativos de arrays: `push`, `unshift`, `reverse`, `includes`, `indexOf`, `lastIndexOf`, `slice`, `concat`, `fill`, `copyWithin`, `toReversed`, `with` e `join`
- [x] Métodos funcionais de arrays `map`, `filter`, `reduce`, `find`, `some`, `every` e `forEach`
- [ ] Estender ownership e lifetimes da ABI de closures para callbacks assíncronos ou que escapem da chamada
- [x] Inferência genérica contextual para callbacks e métodos de coleções, incluindo acumuladores heterogêneos em `reduce`
- [x] Conjunto funcional de arrays: `map`, `filter`, `reduce`, `reduceRight`, `find`, `findIndex`, `findLast`, `findLastIndex`, `some`, `every`, `forEach`, `sort`, `toSorted`, `flat` e `flatMap`
- [ ] Generalizar `flat` para profundidade determinada em runtime quando o sistema de tipos suportar representação existencial do resultado
- [ ] API `Temporal` nativa em Rust alinhada à especificação ECMAScript, sem dependência de Node.js
- [ ] Biblioteca padrão para strings, coleções e iteradores
- [ ] Abstração nativa de sistema de arquivos na biblioteca padrão, sem dependência de Node.js
- [ ] APIs de arquivos com erros tipados equivalentes a `Result`, sem encerrar o processo automaticamente
- [ ] Sistema de pacotes, resolução de dependências e lockfile
- [x] `rsts fmt` — formatador de código nativo (seguir `dprint` ou `rustfmt` como referência)
- [ ] Test runner, linter e gerador de documentação
- [ ] Modo de desenvolvimento com hot reload para HTTP e outros executáveis, avaliando `rsts dev` como interface principal e `rsts run --watch` como alternativa, com file watcher, debounce, recompilação incremental, reinício do processo e graceful shutdown
- [ ] Argumentos de linha de comando e variáveis de ambiente
- [ ] Diretórios, processos e sinais
- [x] Runtime HTTP nativo baseado em Axum, Hyper e Tokio, com roteador por método, fallback e processamento concorrente
- [x] API `HttpRouter` com `get`, `post`, `put`, `patch`, `delete`, `fallback` e `listen`
- [x] Métodos HTTP `head`, `options`, `connect`, `trace` e `all`
- [x] CORS configurável por roteador com preflight, credentials, headers expostos e cache
- [ ] Parâmetros de rota, query string, headers, cookies e respostas configuráveis
- [ ] Middleware, estado compartilhado, tratamento tipado de erros e graceful shutdown
- [ ] Geração automática de documentação OpenAPI e interface Swagger UI a partir de rotas e tipos HTTP
- [ ] TCP, UDP, DNS, HTTP e TLS
- [ ] Runtime assíncrono com `async` / `await`, timers e cancelamento
- [ ] Concorrência segura com threads, canais e tipos `Send` / `Sync`
- [ ] Drivers de banco de dados e pooling de conexões
- [ ] Serialização JSON e formatos comuns
- [ ] FFI C com ABI estável
- [ ] Builds reproduzíveis e compilação cruzada

## Desempenho e produção

- [x] Testes automatizados do lexer, parser, checker e codegen
- [x] Suíte de programas que devem falhar em compilação
- [ ] Benchmarks reproduzíveis contra Node.js, Rust e outras runtimes
- [ ] Configuração de otimização por projeto e perfil
- [ ] LTO, otimização orientada por perfil e redução do tamanho do binário
- [ ] Sanitizers e fuzzing do parser e do compilador
- [ ] Política de compatibilidade e versionamento da linguagem
- [ ] Especificação formal da sintaxe e da semântica
- [ ] Rename, referências, signature help, formatação e tokens semânticos via LSP

## Critério de segurança

Os itens atuais de ownership e borrowing são uma base, não equivalem ainda às
garantias completas do Rust. A linguagem só deverá se declarar segura para uso
em produção depois de validar lifetimes, destruição, concorrência, FFI, análise
de fluxo e todos os caminhos de controle com uma suíte ampla de testes negativos.

### Gerenciamento de Memória, Escopo e Ciclo de Vida (Lifetimes)
- [ ] Implementação de Non-Lexical Lifetimes (NLL) para reduzir falsos positivos no borrow checker
- [ ] Análise de fluxo de controle isolada por ramificação (`if`/`else`) para invalidação de ownership em moves
- [ ] Semântica de movimentação explícita vs Cópia implícita para tipos primitivos (`Copy` trait equivalente interno)
- [ ] Especificação e diferenciação semântica entre tipos `string` (owned/heap) e `&string` (fatia/borrowed)

### Especificação de Compatibilidade e Divergência com TS
- [ ] Publicação do Manifesto de Divergências (ex: abolição de `undefined`, `any` e herança de classes)
- [ ] Validação estrita de tipagem estrutural vs representação nominal no LLVM (geração de v-tables otimizadas)
- [ ] Suporte a Template Literals `` `text ${expr}` `` com otimização de alocação de buffer em tempo de compilação

### Ecossistema, Testes e DX de Sistemas
- [ ] Comando `rsts check` para verificação rápida de tipos e empréstimos sem codegen
- [ ] Comando `rsts test` nativo com runner integrado e asserções integradas à linguagem
- [ ] Sistema de documentação executável (testes integrados em blocos de comentários JSDoc `/** */`)
- [ ] Diagnósticos ricos no terminal com renderização de código afetado (span highlighting) e sugestões de correção (`help:`)

1. Ferramentas do ecossistema — muito ausentes
O roadmap foca quase tudo na linguagem em si, mas faltam:

 rsts new --lib para criar bibliotecas (não só executáveis)
 rsts check — valida sem compilar (igual cargo check, muito mais rápido no dia a dia)
 rsts clean — limpa o diretório target/
 rsts build --target wasm32 — compilação para WebAssembly (LLVM já suporta)
 Cache de compilação incremental — recompilar só o que mudou

 2. Diagnósticos e experiência do desenvolvedor
Tem LSP listado mas falta detalhar:

 Mensagens de erro com sugestões de correção, igual ao Rust (help:, note:)
 Span highlighting no terminal — mostrar o trecho exato do código que falhou com ^~~~
 Stack traces legíveis em panic (unwrap de null, divisão por zero)
 --emit ir para inspecionar o LLVM IR gerado (essencial para debug de codegen)

 3. Interoperabilidade que faz sentido para o público-alvo
Quem vem do TS/Node vai querer:

 Geração de .d.ts — para expor APIs rsts para projetos TypeScript consumirem
 Leitura de tsconfig.json para compatibilidade de tipos em projetos híbridos
 Chamada de funções C via FFI tem item, mas falta o inverso — expor funções rsts para C (extern "C")

 4. Segurança de memória — lacunas específicas
O critério de segurança no final menciona isso, mas vale explicitar no roadmap:

 Non-lexical lifetimes (NLL) — o borrow checker atual é léxico, o que gera falsos positivos desnecessários
 Análise de fluxo para moves dentro de if/else — cada caminho invalida ownership independentemente
 Detecção de use-after-free em ponteiros raw (quando FFI existir)

 5. Strings — incompleto para uso real
Tem a API de métodos listada, mas falta:

 Template literals com interpolação `hello, ${name}!` — está na sintaxe TS mas não no roadmap
 Strings multilinhas
 string vs &string bem definido — o roadmap não deixa claro quando uma string é owned vs borrowed

 6. Testes — mencionado mas vago

 rsts test como comando nativo
 Sintaxe de testes integrada à linguagem (sem framework externo)
 Testes de documentação (igual Rust — exemplos no /** */ que são compilados)

 7. Uma coisa que está faltando completamente
Plano de compatibilidade com o TypeScript. O público-alvo são devs TS. Faz sentido ter uma seção explícita dizendo:

"Esses recursos do TypeScript são intencionalmente diferentes em rsts e por quê"

Por exemplo: sem any, sem undefined, === obrigatório, tipos opcionais com T? em vez de T | null | undefined. Isso evita confusão e é um diferencial da linguagem.

1. Manifesto de compatibilidade com TypeScript

Criar uma seção explícita:

## Compatibilidade e divergências com TypeScript

- [ ] Matriz oficial: suportado, parcialmente suportado, divergente e não planejado
- [ ] Documentar ausência intencional de `any`
- [ ] Documentar ausência intencional de `undefined`
- [ ] Explicar `T?` como alternativa segura a `T | null | undefined`
- [ ] Explicar diferenças entre classes TS e modelo rsts
- [ ] Explicar diferenças entre enum TS e enum algébrico rsts
- [ ] Explicar regras de coerção: sem coerções implícitas perigosas
- [ ] Explicar igualdade: `===` e `!==` como padrão obrigatório

Isso é muito importante porque o público-alvo vem do TS, mas a linguagem não deve prometer “TypeScript nativo”. Melhor vender como:

Sintaxe familiar ao TypeScript, sem herdar suas partes inseguras.

2. Toolchain estilo Cargo

Essa parte está faltando bastante:

## Ferramentas do ecossistema

- [ ] `rsts new` para criar projetos executáveis
- [ ] `rsts new --lib` para criar bibliotecas
- [ ] `rsts init` para inicializar projeto em pasta existente
- [ ] `rsts check` para typecheck, borrow check e análise sem codegen
- [ ] `rsts build`
- [ ] `rsts run`
- [ ] `rsts clean`
- [ ] `rsts test`
- [ ] `rsts doc`
- [ ] `rsts add` para adicionar dependências
- [ ] `rsts update` para atualizar lockfile
- [ ] Cache incremental de compilação
- [ ] Diretório `target/` padronizado
- [ ] Lockfile `rsts.lock`

rsts check eu colocaria como prioridade alta. Ele muda completamente a experiência diária.

3. Diagnósticos de alto nível

Você já citou diagnósticos estruturados, mas eu detalharia:

## Diagnósticos e experiência de erro

- [ ] Mensagens com `error:`, `help:` e `note:`
- [ ] Span highlighting no terminal com `^~~~`
- [ ] Sugestões automáticas de correção
- [ ] Diagnósticos específicos para ownership, borrow e nullability
- [ ] Stack traces legíveis em panics controlados
- [ ] `RSTS_BACKTRACE=1` para depuração
- [ ] `--explain E0001` para explicar códigos de erro
- [ ] `--emit llvm-ir`
- [ ] `--emit ast`
- [ ] `--emit hir`
- [ ] `--emit mir` ou IR semântico próprio

Esse --explain E0001 seria excelente para parecer linguagem séria.

4. Strings e texto

Eu colocaria como prioridade básica:

## Strings e texto

- [ ] Template literals: `` `Olá, ${name}` ``
- [ ] Strings multilinhas
- [ ] Escapes Unicode
- [ ] Diferença formal entre `string`, `&string` e slices
- [ ] Conversão explícita para string
- [ ] Encoding UTF-8 documentado
- [ ] Iteração por bytes, chars e grapheme clusters

Importante: string.length em JS conta UTF-16 code units. Em Rust, string é UTF-8. rsts precisa decidir isso cedo.

5. Sistema de testes nativo
## Testes

- [ ] `rsts test`
- [ ] Funções de teste com atributo/decorator, exemplo: `@test`
- [ ] Asserções nativas: `assert`, `assertEqual`, `assertThrows`
- [ ] Testes que devem falhar em compilação
- [ ] Testes de documentação em blocos `/** */`
- [ ] Snapshot tests opcionais
- [ ] Cobertura de código

Testes que devem falhar em compilação são essenciais para borrow checker e type checker.

6. Interoperabilidade

Eu adicionaria:

## Interoperabilidade

- [ ] FFI C: chamar funções C
- [ ] FFI C: expor funções rsts para C com ABI estável
- [ ] Geração de headers `.h`
- [ ] Geração de bindings TypeScript `.d.ts`
- [ ] Exportar bibliotecas como `.so`, `.dll` e `.dylib`
- [ ] WebAssembly `wasm32`
- [ ] Geração de bindings JS para WASM

Eu não priorizaria tsconfig.json no começo. Talvez colocar como futuro, porque rsts não compila TS de verdade. Mas .d.ts e WASM fazem bastante sentido.

7. Pacotes e módulos
## Sistema de pacotes

- [ ] Registro de pacotes
- [ ] Dependências locais por path
- [ ] Dependências por Git
- [ ] Dependências versionadas
- [ ] SemVer oficial
- [ ] Lockfile determinístico
- [ ] Namespaces de pacotes
- [ ] Publicação com `rsts publish`

Sem isso, a linguagem fica difícil de crescer.

8. Especificação formal
## Especificação da linguagem

- [ ] Gramática oficial
- [ ] Especificação de tipos
- [ ] Especificação de ownership e borrowing
- [ ] Especificação de nullability
- [ ] Especificação de avaliação esquerda-para-direita
- [ ] Especificação de layout de memória
- [ ] Especificação de ABI
- [ ] Política de estabilidade

Isso é importante principalmente porque você está misturando sintaxe TS com semântica Rust.

9. Segurança e unsafe
## Modelo de segurança

- [ ] Blocos `unsafe`
- [ ] Regras do que é permitido em `unsafe`
- [ ] Lints para APIs unsafe
- [ ] Detecção de vazamento de referências
- [ ] Validação de ponteiros raw em debug
- [ ] Sanitizers em builds especiais
- [ ] Fuzzing do parser, checker e codegen
10. Itens que eu moveria para prioridade alta

Eu subiria estes:

- [ ] `rsts check`
- [ ] Template literals
- [ ] Type aliases
- [ ] Unions
- [ ] Tipos literais
- [ ] Narrowing
- [ ] `Result<T, E>` e operador `?`
- [ ] Pattern matching
- [ ] `switch` ou `match`
- [ ] Documentar divergências com TypeScript
- [ ] Diagnósticos com `help:` e `note:`

Na minha visão, o núcleo mais importante agora é:

type aliases + unions + narrowing + Result + match/pattern matching + rsts check + manifesto TS.

Isso daria identidade real para a linguagem: familiar como TypeScript, mas com segurança e ergonomia de sistemas.
