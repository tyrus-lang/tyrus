ESPECIFICAÇÃO TÉCNICA: OPERADOR PIPELINE COMPILADO (|>)

[ ESCOPO DO RECURSO ]
O operador pipeline (|>) é um açúcar sintático puro resolvido inteiramente em 
tempo de compilação pelo compilador em Rust. Ele permite a composição funcional 
linear de dados de cima para baixo (estilo Dataflow). O valor computado à esquerda 
do operador é injetado automaticamente como o PRIMEIRO argumento da função à direita.

--------------------------------------------------------------------------------
1. ANÁLISE LÉXICA (LEXER)
--------------------------------------------------------------------------------

O Lexer do rsts deve reconhecer a sequência de caracteres | seguida de > como 
um único Token composto e indivisível.

* Caractere Inicial: '|' (U+007C)
* Caractere Seguinte: '>' (U+003E)
* Tipo do Token gerado: Token::Pipe

Nenhum espaço em branco é permitido ENTRE o | e o >, mas espaços ao redor 
do token são válidos (ex: dado |> funcao ou dado|>funcao).

--------------------------------------------------------------------------------
2. ANÁLISE SINTÁTICA (PARSER) E ÁRVORE SINTÁTICA ABSTRATA (AST)
--------------------------------------------------------------------------------

Na gramática do rsts, o operador pipeline possui precedência associativa à esquerda. 
Isso significa que expressões encadeadas são aninhadas sequencialmente.
Exemplo: x |> a |> b é interpretado estruturalmente como (x |> a) |> b.

O nó da AST que representa essa operação no compilador em Rust deve ser modelado 
da seguinte forma dentro do seu enum de expressões:

#[derive(Clone, Debug, PartialEq)]
pub enum Expression {
    // ... outros nós (Literal, Identifier, CallExpression)
    PipelineExpression {
        left: Box<Expression>,  // O valor/dado a ser injetado
        right: Box<Expression>, // A função/alvo que vai receber o dado
        span: Span,             // Localização no código para relatório de erros
    },
}

--------------------------------------------------------------------------------
3. AS TRÊS REGRAS DE RESOLUÇÃO DO PARSER
--------------------------------------------------------------------------------

Ao encontrar um Token::Pipe, o compilador analisa o formato do nó à direita (right) 
e aplica uma das três estratégias de transformação de árvore sintática:

Regra A: Identificador Puro (Função Unária / Sem Argumentos)
* Se o lado direito for apenas o nome de uma função (Identifier ou MemberExpression), 
  o compilador o transforma em uma chamada de função (CallExpression) onde o 
  lado esquerdo se torna o único argumento.
* Código Fonte:   req.body.cpf |> utils.validar
* AST Convertida: CallExpression { callee: "utils.validar", arguments: [req.body.cpf] }

Regra B: Chamada de Função Existente (Injeção no Primeiro Argumento)
* Se o lado direito já for uma chamada de função que possui argumentos pré-definidos, 
  o compilador intercepta o vetor de argumentos e INJETA o lado esquerdo na PRIMEIRA 
  posição (Índice 0).
* Código Fonte:   "123456" |> styleText(["bold", "red"])
* AST Convertida: CallExpression { callee: "styleText", arguments: ["123456", ["bold", "red"]] }

Regra C: Integração com console.log
* Para manter a paridade exata de DX com o ecossistema web, se o lado direito for 
  console.log, o compilador o trata sob a Regra A, empurrando o dado direto para a saída.
* Código Fonte:   dadosSessao |> console.log
* AST Convertida: CallExpression { callee: "console.log", arguments: [dadosSessao] }

--------------------------------------------------------------------------------
4. CHECAGEM DE TIPOS (TYPE CHECKER)
--------------------------------------------------------------------------------

A validação de tipos de um PipelineExpression é feita em Rust de forma linear e estática:

1. O Type Checker infere qual é o tipo resultante da expressão da esquerda (left).
2. Ele analisa a assinatura de tipo da função da direita (right).
3. O build será BARRADO com erro de compilação se:
   - O tipo da esquerda não for compatível com o tipo exigido pelo PRIMEIRO argumento 
     da função da direita.
   - A função da direita não aceitar nenhum argumento.
4. O tipo final da expressão pipeline completa passa a ser, obrigatoriamente, 
   o tipo de retorno da função da direita.

--------------------------------------------------------------------------------
5. GERAÇÃO DE CÓDIGO (CODEGEN)
--------------------------------------------------------------------------------

Como o operador |> não existe nativamente de forma estável nas runtimes, o gerador 
de código do rsts desfaz o visual vertical e cospe código tradicional aninhado otimizado.

EXEMPLO DE FLUXO COMPLETO:

Código escrito no main.rsts:
--------------------------------------------------------------------------------
const resultado = req.body.cpf 
  |> styleText.green.bold 
  |> console.log;
--------------------------------------------------------------------------------

Resolução sequencial das transformações na AST interna do Rust:
Passo 1: req.body.cpf |> styleText.green.bold
         -> Torna-se: styleText.green.bold(req.body.cpf)
Passo 2: styleText.green.bold(req.body.cpf) |> console.log
         -> Torna-se: console.log(styleText.green.bold(req.body.cpf))

Saída gerada no binário final compilado:
O compilador remove a abstração do pipeline e emite as instruções diretas. No caso 
do styleText, o Codegen em Rust substitui as chamadas pelas strings ANSI brutas 
resolvidas em tempo de compilação, executando a chamada do console de forma direta 
e linear na CPU.

================================================================================
ADENDO DE IMPLEMENTAÇÃO (decisões confirmadas com o usuário)
================================================================================

Este adendo ajusta a especificação acima à arquitetura real do rsts e registra
tudo que é necessário para implementar. As decisões confirmadas foram:

- O desugar acontece SOMENTE depois do parser, dentro das passagens semânticas.
  O usuário nunca percebe: a sintaxe `|>` é preservada no código e no `rsts fmt`.
- Nome do token: `Token::PipeOperator`.
- O nó do AST NÃO tem `span` (o AST do rsts não usa spans; os ranges de
  diagnóstico vêm do stream de tokens na camada `analysis`).
- `console.log` e `styleText` eram só exemplos; `styleText` (ANSI/chalk) é outra
  feature e fica FORA deste trabalho.
- Precedência: baixa, associativa à esquerda, abaixo de ternário e acima de `??`.
- O `rsts-fmt` NÃO quebra linha por enquanto: imprime `left |> right` como veio.

--------------------------------------------------------------------------------
DECISÃO ARQUITETURAL CENTRAL: nó no AST + desugar nas passagens semânticas
--------------------------------------------------------------------------------

NÃO desugarar no parser. Motivo: o `rsts-fmt` formata a partir do AST do core
(`crates/rsts-fmt/src/lib.rs` chama `parser::parse_program()` e faz match em
`Expr::...`). Se o `|>` virasse `f(x)` no parse, o `rsts fmt` reescreveria
`x |> f` como `f(x)`, destruindo a sintaxe.

Solução: manter um nó `Expr::Pipeline { left, right }` e desugarar dentro de
cada passagem semântica através de UM helper único. O `rsts-fmt` imprime o nó
como `left |> right`.

--------------------------------------------------------------------------------
1. LEXER  (crates/rsts-core/src/lexer.rs)
--------------------------------------------------------------------------------

- O lexer é logos. Adicionar uma variante:  `#[token("|>")] PipeOperator`
  perto das definições de `|` / `||` / `|=` (linhas ~433, 487, 498).
- O maximal-munch do logos já dá prioridade a `|>` sobre `|`, `||`, `|=`; não é
  preciso ordenar manualmente. `Token::Pipe` (`|` = BitOr) permanece intocado.
- Rodar `cargo check` para confirmar que nenhum `match` exaustivo de `Token`
  quebrou (a maioria usa `matches!` ou wildcard).

--------------------------------------------------------------------------------
2. AST  (crates/rsts-core/src/ast.rs)
--------------------------------------------------------------------------------

- Adicionar ao enum `Expr` (perto de `BinOp`, ~linha 359):

    // left |> right   (açúcar de pipeline; desugarado nas passagens semânticas)
    Pipeline {
        left: Box<Expr>,
        right: Box<Expr>,
    },

- SEM campo `span`.
- Atualizar quaisquer helpers exaustivos de `Expr` no ast.rs (ex.: `expr_display`
  e `Display`/normalizações), imprimindo `left |> right`.
- Formas reais dos nós de chamada (já confirmadas):
    FnCall     { callee: String, type_args: Vec<Type>, args: Vec<Expr> }
    MethodCall { object: Box<Expr>, method: String, args: Vec<Expr> }
    FieldAccess{ object: Box<Expr>, field: String }
    OptionalMethodCall { object, method, args }

--------------------------------------------------------------------------------
3. PARSER e PRECEDÊNCIA  (crates/rsts-core/src/parser.rs)
--------------------------------------------------------------------------------

Cadeia atual: parse_expr -> parse_ternary -> parse_null_coalesce -> parse_or ->
parse_and -> parse_bitwise_or -> ... -> parse_unary -> parse_postfix ->
parse_primary.

Inserir `parse_pipe` ENTRE ternário e null-coalesce:
- `parse_ternary` (linha ~1038) passa a chamar `parse_pipe()` no lugar de
  `parse_null_coalesce()`.
- Novo `parse_pipe`:

    fn parse_pipe(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_null_coalesce()?;
        while matches!(self.peek(), Some(Token::PipeOperator)) {
            self.advance();
            let right = self.parse_postfix()?; // RHS = identificador / membro / call
            left = Expr::Pipeline { left: Box::new(left), right: Box::new(right) };
        }
        Ok(left)
    }

Consequências de precedência (documentar):
- `a + b |> f`     == `(a + b) |> f`   (esquerda captura tudo abaixo do ternário)
- `a ?? b |> f`    == `(a ?? b) |> f`
- `cond ? x |> f : y`  funciona (os ramos do ternário chamam parse_expr/parse_ternary)
- `a |> f ?? b`    -> ERRO de parse; escrever `(a |> f) ?? b`. Limitação aceita
  na v1 (o RHS do pipe é uma call-expression, não uma expressão binária).

--------------------------------------------------------------------------------
4. DESUGAR  (helper único, ex.: em ast.rs ou módulo novo `pipeline.rs`)
--------------------------------------------------------------------------------

Assinatura sugerida (retorna None quando o RHS não é chamável, para o chamador
emitir `pipe-not-callable`):

    pub fn desugar_pipeline(left: &Expr, right: &Expr) -> Option<Expr>

Regras (o `left` é sempre injetado na POSIÇÃO 0):
- right = Ident(name)                    -> FnCall { callee: name, type_args: [], args: [left] }
- right = FieldAccess { object, field }  -> MethodCall { object, method: field, args: [left] }
- right = FnCall { callee, type_args, args }
                                          -> FnCall { callee, type_args, args: [left, ...args] }
- right = MethodCall { object, method, args }
                                          -> MethodCall { object, method, args: [left, ...args] }
- right = OptionalMethodCall { ... }     -> injetar [left, ...args] (ou rejeitar na v1; decidir)
- qualquer outra coisa (literal, binop, arrow, etc.) -> None (não chamável)

Observações:
- `console.log`/`console.error` caem naturalmente em FieldAccess -> MethodCall
  com object = Ident("console"), que o special-case de `console` já trata.
- FnCall só aceita `callee: String`, então o RHS "função livre" precisa ser um
  identificador simples; alvos complexos usam a forma de membro (MethodCall).

--------------------------------------------------------------------------------
5. PASSAGENS SEMÂNTICAS (delegam ao desugar)
--------------------------------------------------------------------------------

Adicionar braço `Expr::Pipeline { left, right }` em cada match exaustivo de
`Expr`, desugarando e delegando. Se `desugar_pipeline` retornar None, emitir o
diagnóstico `pipe-not-callable` (com range no RHS) e devolver Error/Unknown.

Arquivos:
- crates/rsts-core/src/type_checker.rs   (check_expr): checa o desugar; erro
  `pipe-not-callable` quando None. Tipo final = tipo de retorno da chamada
  (sai de graça reusando a checagem de FnCall/MethodCall, inclusive aridade e
  tipo do 1º argumento).
- crates/rsts-codegen/src/expressions.rs (emit_expr e expr_type_hint): emite o
  desugar.
- crates/rsts-core/src/borrow_checker.rs : caminhar pelo desugar (move/borrow do
  argumento saem de graça).
- crates/rsts-core/src/definite_assignment.rs : idem.
- crates/rsts-core/src/analysis.rs (NodeSpanCollector: coletor por `seek` e o
  `synthetic_*`): registrar spans de left/right para hover/refs corretos.
- crates/rsts-lint/src/rules.rs : caminhar pelos filhos (evitar match não
  exaustivo).

--------------------------------------------------------------------------------
6. DIAGNÓSTICO NOVO
--------------------------------------------------------------------------------

`error[pipe-not-callable]: the right side of \`|>\` must be a function` — quando
o RHS não é identificador/membro/call. Range no RHS; help sugerindo
`value |> fn` ou `value |> obj.method(...)`. Seguir padrão rustc (code frame
`^^^^`, help). Erros de aridade/tipo do 1º argumento reusam os de FnCall.

--------------------------------------------------------------------------------
7. FORMATADOR  (crates/rsts-fmt/src/printer.rs e/ou lib.rs)
--------------------------------------------------------------------------------

Adicionar braço `Expr::Pipeline { left, right }` imprimindo `left` + ` |> ` +
`right`, sem quebra de linha (por enquanto). Sem nova opção de config nesta
fase.

--------------------------------------------------------------------------------
8. EDITOR (VS Code)  (editors/vscode/syntaxes/rsts.tmLanguage.json)
--------------------------------------------------------------------------------

Adicionar `|>` ao grupo de operadores, escopo dedicado, ex.:
  { "name": "keyword.operator.pipeline.rsts", "match": "\\|>" }
Colocar ANTES das regras de `|` para não conflitar. Validar com o tokenizador.

--------------------------------------------------------------------------------
9. TESTES (AGENTS.md: toda mudança comportamental tem teste)
--------------------------------------------------------------------------------

- Parser (tests/unit/parser.rs): associatividade à esquerda
  (`x |> a |> b` => Pipeline{Pipeline{x,a},b}); RHS ident/membro/call; precedência
  (`a + b |> f`); erro em `a |> f ?? b`.
- Semântico (tests/semantic_success.rs / semantic_failures.rs): tipo de retorno
  propagado; incompatibilidade do 1º argumento barra o build; `pipe-not-callable`
  com range publicado (incluir referência posterior ao mesmo identificador para
  travar regressão de range).
- Codegen (tests/unit/codegen.rs): `x |> f |> g` gera `g(f(x))`; injeção no 1º
  argumento com args pré-existentes.
- Borrow/definite-assignment: mover valor via pipe respeita ownership.
- fmt: `x |> f` preserva a sintaxe (round-trip), não vira `f(x)`.

--------------------------------------------------------------------------------
10. EXEMPLO E DOCS
--------------------------------------------------------------------------------

- Exemplo executável em ../hello-rsts/src/pipe/ (pasta temática, inglês, função
  exportada importada por src/main.rsts), usando funções rsts existentes (sem
  styleText).
- README.md: nova seção "Pipeline operator" (sintaxe, as duas formas de RHS,
  injeção no 1º argumento, precedência e a limitação do `?? `, o desugar
  invisível). Verificar necessidade de atualização da extensão VS Code
  (gramática/realce).

--------------------------------------------------------------------------------
11. ORDEM DE COMMITS (mensagens sem escopo, uma linha — regra do AGENTS.md)
--------------------------------------------------------------------------------

1. feat: adiciona token e nó AST do operador pipeline `|>`
2. feat: checagem de tipos e diagnóstico do operador pipeline
3. feat: geração de código do operador pipeline
4. feat: preserva `|>` no rsts-fmt
5. feat: realce do `|>` no editor, docs e exemplo hello-rsts

(Não commitar — apenas sugerir as mensagens, conforme AGENTS.md.)
