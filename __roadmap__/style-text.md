ESTILIZAÇÃO DE TEXTO NATIVA NO RSTS: AS TRÊS SINTAXES DO styleText

O `styleText` importado de `rsts:utils` é universal e totalmente polimórfico em 
tempo de compilação. O compilador em Rust aceita três assinaturas de código para 
que nenhum padrão de mercado gere erros de sintaxe ou de tipagem.

1. SINTAXE PADRÃO NODE.JS (Função com String ou Array)

O desenvolvedor pode passar os modificadores como uma única string ou dentro de 
um array no primeiro argumento. O texto sempre fica no último argumento.

import { styleText } from "rsts:utils";

// Passando estilo único como string
console.log(styleText("green", "✔ Sucesso!"));

// Passando múltiplos estilos como Array (Idêntico ao Node.js nativo)
console.log(styleText(["bold", "red", "bgBlack"], " ✖ ERRO CRÍTICO "));


2. SINTAXE PADRÃO CHALK (Propriedades Encadeadas por Ponto)

Se o desenvolvedor preferir a fluidez de digitar com pontos acumulativos, o parser 
do rsts aceita o encadeamento direto, disparando a estilização ao fechar a função.

import { styleText } from "rsts:utils";

// Modificadores colados por ponto (Idêntico ao Chalk)
console.log(styleText.green.bold("✔ Conectado ao banco local"));
console.log(styleText.yellow.underline("Aviso: Sincronização pendente."));

3. SINTAXE COMPANHEIRA COM PIPELINE (`|>`)

Combinando com o poder funcional do rsts, o pipeline joga a string da esquerda 
para dentro do argumento de texto da direita automaticamente. Funciona tanto com 
a sintaxe do Node quanto com a do Chalk.

import { styleText } from "rsts:utils";

// Exemplo A: Jogando a string para o formato de pontos (Chalk)
const logFormatado = "SisGeD inicializado!" |> styleText.green.bold;
console.log(logFormatado);

// Exemplo B: Jogando a string para o formato de array (Node)
// O compilador resolve transformando em: styleText(["cyan", "italic"], "Texto")
"Dados migrados do SQLite" 
  |> styleText(["cyan", "italic"]) 
  |> console.log;

RESOLUÇÃO NA AST DO RUST (Por baixo dos panos)

Não importa qual das três o usuário escolha, o seu checador de tipos em Rust mapeia 
todas elas para a mesma estrutura interna na árvore sintática:

ColorNode {
    styles: ["bold", "red", "bgBlack"],
    text: "Mensagem do console"
}

O gerador de código (Codegen) limpa tudo e injeta apenas as constantes ANSI brutas. 
O resultado é um código limpo, flexível para quem escreve e incrivelmente rápido 
para a CPU rodar.

================================================================================
ADENDO DE IMPLEMENTAÇÃO (decisões confirmadas com o usuário)
================================================================================

Decisões confirmadas:
1. HÍBRIDO: os códigos ANSI (abre/fecha) são calculados em compile-time; o
   embrulho passa por um helper de runtime que respeita `NO_COLOR`/`FORCE_COLOR`
   e TTY (não vaza ANSI para pipe/arquivo).
2. Estilos SEMPRE literais (string literal ou array de string literals). Estilo
   vindo de variável em runtime é erro de compilação.
3. Usar a crate `anstyle` para gerar as sequências ANSI em compile-time.

--------------------------------------------------------------------------------
DECISÃO ARQUITETURAL CENTRAL: sem novo nó de AST
--------------------------------------------------------------------------------

`styleText` NÃO vira um nó novo no AST. As três sintaxes já parseiam como
`FnCall`/`MethodCall`/`Pipeline` (confirmado). O `styleText` é reconhecido pela
FORMA da expressão enraizada no identificador especial `styleText` importado de
`rsts:utils` — exatamente como `console`/`process` são builtins reconhecidos por
nome. Consequência: `rsts-fmt`, `borrow_checker`, `definite_assignment` e `lint`
NÃO precisam de mudança (continuam vendo FnCall/MethodCall normais). Apenas o
type checker e o codegen tratam a forma de modo especial.

Formas (AST confirmada):
- Node:  `FnCall(styleText, [formato, texto])`  (formato = StrLit ou ArrayLit de StrLit)
- Chalk: `MethodCall(obj = cadeia FieldAccess enraizada em styleText, method = ultimo_estilo, [texto])`
- Pipe Chalk: `x |> styleText.a.b` → desugar → `MethodCall(styleText.a, b, [x])` (= forma Chalk)
- Pipe Node:  `x |> styleText([...])` → desugar → `FnCall(styleText, [x, [...]])` (TEXTO no índice 0)

--------------------------------------------------------------------------------
1. IMPORT / MÓDULO  (crates/rsts-core/src/module_loader.rs)
--------------------------------------------------------------------------------

- Adicionar `rsts:utils` a `native_builtins`, exportando `styleText` com um tipo
  sentinela, ex.: `Type::Named("__StyleText")`, target `__rsts_style` (só para o
  símbolo existir; a resolução real é por forma no type checker/codegen).
- Assim `import { styleText } from "rsts:utils"` registra o identificador. O
  shadowing (usuário declara um `styleText` próprio) desliga o tratamento
  especial, como em `process`/`console`.

--------------------------------------------------------------------------------
2. HELPER COMPARTILHADO  (crates/rsts-core, ex.: src/style_text.rs)
--------------------------------------------------------------------------------

Uma função pura reusada por type checker E codegen, para não duplicar a lógica
das três formas:

    pub struct StyleTextCall<'a> {
        pub styles: Vec<(String, Range<usize>)>, // nome + range de cada estilo
        pub text: &'a Expr,                       // expressão do texto
        pub call_range_hint: Range<usize>,        // p/ diagnósticos gerais
    }

    /// Reconhece as três formas enraizadas em `styleText`. Retorna None quando a
    /// expressão não é um uso de styleText.
    pub fn as_style_text(expr: &Expr, is_style_text_ident: &impl Fn(&str) -> bool)
        -> Option<StyleTextCall<'_>>

Regras internas:
- FnCall(styleText, [a, b]): DESAMBIGUAÇÃO por conteúdo (resolve o conflito do
  pipe): se `a` é ArrayLit de StrLit (ou StrLit de estilo válido) → formato = a,
  texto = b; senão se `b` é ArrayLit/StrLit-de-estilo → formato = b, texto = a
  (caso pipe); senão (dois strings) → posicional: formato = a, texto = b.
  `styleText` com != 2 args após desugar → erro de aridade.
- MethodCall(obj, method, [texto]) onde `obj` é cadeia `FieldAccess` enraizada em
  `styleText`: coleta os nomes de campo da cadeia + `method` como estilos (na
  ordem), `texto` = args[0].
- Estilos precisam ser literais; formato não-literal (ex.: `styleText(minhaVar, t)`)
  → não reconhece como estilo válido e o type checker emite erro.

--------------------------------------------------------------------------------
3. CONJUNTO DE ESTILOS + CÓDIGOS ANSI (crate `anstyle`, compile-time)
--------------------------------------------------------------------------------

- Mapear os nomes do Node (`util.inspect.colors`) → `anstyle::Style`:
  modificadores (reset, bold, dim/faint, italic, underline, blink, inverse,
  hidden, strikethrough, doubleunderline) e cores fg/bg + variantes bright
  (`red`, `redBright`, `bgRed`, `bgRedBright`, `gray`/`grey`, ...).
- `anstyle` é dependência do rsts-core (ou rsts-codegen). Para cada estilo,
  o open vem de `Style::render()`; nomes do Node que `anstyle` não cobrir
  (ex.: `framed`, `overlined`) ficam numa pequena tabela manual complementar ou
  como não suportados na v1 (documentar).
- CLOSE (v1): `\x1b[0m` (reset total). Simples e correto para uso não-aninhado.
  LIMITAÇÃO vs Node: aninhamento (`styleText("red", styleText("bold", x) + y)`)
  não preserva o estilo externo após o reset interno. Follow-up: close por
  atributo (códigos 22/23/24/39/49...) para paridade total de nesting.

--------------------------------------------------------------------------------
4. TYPE CHECKER  (crates/rsts-core/src/type_checker.rs)
--------------------------------------------------------------------------------

Reconhecer o sentinela `__StyleText` nas posições:
- `check_expr` de `FnCall`/`MethodCall`: se `as_style_text(...)` casar, validar e
  retornar `Type::Str`. Validações + diagnósticos:
  - estilo desconhecido → `styletext-unknown-style` (range no literal do estilo,
    help listando estilos próximos/válidos).
  - formato não-literal → `styletext-non-literal-style` (range no argumento).
  - texto ausente / aridade errada → `styletext-arity` (ex.: `styleText(["red"])`
    sem texto).
  - texto não-string → `E0308`/`styletext-invalid-text`.
- `FieldAccess` cujo objeto tem tipo `__StyleText` → retorna `__StyleText` (os
  estilos acumulam; permite o encadeamento `styleText.green.bold`). Um
  `styleText.green` sem chamada/pipe final → erro `styletext-incomplete`.
- Uso de `styleText` como valor solto (não chamado/encadeado) → erro claro.
- Respeitar shadowing (usuário declarou `styleText`).

Como o pipe desugara ANTES de delegar (já implementado), as formas de pipe
chegam ao type checker já como MethodCall/FnCall e caem nas regras acima.

--------------------------------------------------------------------------------
5. CODEGEN  (crates/rsts-codegen)
--------------------------------------------------------------------------------

- `emit_expr` de `FnCall`/`MethodCall`: se `as_style_text` casar, computar em
  compile-time via `anstyle` o `open` (concatenação das sequências dos estilos)
  e `close` (`\x1b[0m`), emitir string constants e chamar o runtime:
      rsts_style(open_ptr, text_ptr, close_ptr) -> *mut c_char
  onde `text_ptr` é o resultado de emitir a expressão do texto (pode ser
  dinâmica). `expr_type_hint` de styleText → `Type::Str`.
- Declarar o extern com `declare_libc_fn`.

--------------------------------------------------------------------------------
6. RUNTIME  (crates/rsts-runtime/src/style.rs)
--------------------------------------------------------------------------------

    #[no_mangle]
    pub unsafe extern "C" fn rsts_style(open, text, close: *const c_char) -> *mut c_char

- Decide UMA vez (OnceLock<bool>) se a cor está ativa:
  `NO_COLOR` setado → false; `FORCE_COLOR` setado → true; senão
  `std::io::IsTerminal` no stdout. (Crate opcional `supports-color`/`anstream`;
  `std::io::IsTerminal` é stable e suficiente.)
- Cor ativa → devolve `open + text + close`; inativa → cópia de `text`.
- String heap C, como os demais helpers de string.
- Lembrete AGENTS.md: após mudar rsts-runtime, regenerar a staticlib com build
  `--workspace`.

--------------------------------------------------------------------------------
7. PIPE (já funciona) — documentar as combinações
--------------------------------------------------------------------------------

- `x |> styleText.green.bold` → Chalk natural. ✓
- `x |> styleText(["cyan","italic"])` → desugar dá `styleText(x, [...])`; a
  desambiguação por conteúdo (array = formato) resolve corretamente. ✓
- `x |> styleText("green")` (formato string bare via pipe) → NÃO suportado
  (ambíguo com o texto). Recomendação documentada: usar array
  (`|> styleText(["green"])`) ou a forma Chalk (`|> styleText.green`).

--------------------------------------------------------------------------------
8. DIAGNÓSTICOS (códigos estáveis, estilo rustc: range + help)
--------------------------------------------------------------------------------

`styletext-unknown-style`, `styletext-non-literal-style`, `styletext-arity`,
`styletext-invalid-text`, `styletext-incomplete`. Cada novo diagnóstico com
teste cobrindo o range publicado (regra do AGENTS.md).

--------------------------------------------------------------------------------
9. TESTES, EXEMPLO, DOCS, EDITOR
--------------------------------------------------------------------------------

- Semânticos (tests/semantic_*): as três formas bem-tipadas → string; estilo
  desconhecido; formato não-literal; texto ausente; shadowing.
- Codegen (tests/unit/codegen.rs): IR chama `rsts_style` com as sequências
  esperadas; texto dinâmico funciona.
- Runtime (#[cfg(test)]): `NO_COLOR` desliga; `FORCE_COLOR` liga; wrap correto.
- E2E no hello-rsts: pasta `../hello-rsts/src/style-text/` (inglês, função
  exportada importada por main.rsts) exercitando Node + Chalk + pipe.
- README: seção "Text styling (`styleText`)" com as três sintaxes, o conjunto de
  estilos, `NO_COLOR`/TTY, a exigência de literais e a limitação de nesting.
- VS Code: `styleText` é builtin (como `console`) — avaliar realce
  (`variable.other.object`/nome de função) na gramática e completar os nomes de
  estilo no `.green`/`["..."]` se fizer sentido (opcional na v1).

--------------------------------------------------------------------------------
10. ORDEM DE COMMITS (mensagens em inglês, sem escopo, uma linha — AGENTS.md)
--------------------------------------------------------------------------------

1. feat: recognize styleText from rsts:utils and its three syntaxes
2. feat: type-check styleText styles and text with diagnostics
3. feat: compile-time ANSI codegen and NO_COLOR-aware runtime for styleText
4. feat: styleText editor highlight, docs and hello-rsts example

(Não commitar — apenas sugerir as mensagens.)
