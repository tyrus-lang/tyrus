Peço desculpas pelo mal-entendido anterior. Aqui está o plano de implementação completo em texto puríssimo, sem nenhuma formatação Markdown (sem cerquilhas, sem asteriscos, sem traços e sem blocos de código encadeados), pronto para você copiar e colar inteiramente sem quebras visuais.
​PLANO DE IMPLEMENTACAO: OPERADOR DE PIPELINE HIBRIDO NO RSTS
​Este documento detalha o plano arquitetural a nivel de compilador para atualizar o operador de pipeline (|>) no compilador rsts. O objetivo e evoluir o comportamento atual no estilo F# (argumento implicito na primeira posicao) para um motor hibrido que suporta nativamente a sintaxe do estilo Hack por meio do placeholder % (Topic Token).
​ESPECIFICACAO DA SINTAXE PUBLICA (EXEMPLOS EM INGLES)
​O motor do compilador hibrido detectara automaticamente a presenca do token % no lado direito (RHS) da expressao de pipeline para determinar o caminho de compilacao apropriado.
​Caso A: Posicao Inicial Implicita (Estilo Fallback)
Se nenhum placeholder % estiver presente no RHS, o valor do lado esquerdo (LHS) e injetado automaticamente como o primeiro argumento da funcao alvo.
​Source Code:
const clamped = 80 |> clamp(30, 100);
​Compiled Output:
const clamped = clamp(80, 30, 100);
​Caso B: Placeholder Explicito (Estilo Hack)
Se um ou mais placeholders % forem detectados em qualquer lugar da arvore secundaria do RHS, o valor do LHS substituira os tokens % exatamente onde eles estao posicionados. Isso permite injecoes em qualquer indice de argumento, strings dinamicas ou expressoes matematicas complexas.
​Source Code (Middle Position Injection):
const clamped = 30 |> clamp(80, %, 100);
​Compiled Output:
const clamped = clamp(80, 30, 100);
​Source Code (Real-world Expression Evaluation):
const taxRate = "15.5%" |> parseFloat(%) / 100;
​Compiled Output:
const taxRate = parseFloat("15.5%") / 100;
​Source Code (Dynamic String Template Evaluation):
const apiUrl = userId |> https://api.titenq.com.br/v1/users/${%}/profile;
​Compiled Output:
const apiUrl = https://api.titenq.com.br/v1/users/${userId}/profile;
​LÓGICA DE TRANSFORMAÇÃO DA AST NO COMPILADOR (CORE EM RUST)
​Durante a etapa de compilacao (rsts build), o transformador de AST em Rust interceptara os nos de expressao de pipeline (PipelineExpr). Em vez de apenas mover o LHS para o primeiro slot do RHS, ele realizara uma varredura profunda de busca.
​O Algoritmo de Transformacao:
​Identificacao do No: Localizar BinaryExpr ou PipelineExpr onde o operador seja |>.
​Varredura da Subarvore RHS: Executar um padrao de visitante recursivo (trait Visitor) sobre o RHS para procurar o token identificador %.
​Decisao de Desvio: 
​Se % NAO for encontrado: Executa a Rotina de Injecao na Primeira Posicao.
​Se % FOR encontrado: Executa a Rotina de Substituicao de Placeholder.
​COMPILACAO SEGURA CONTRA EFEITOS COLATERAIS (VARIAVEIS TEMPORARIAS)
​Para evitar bugs graves causados pela duplicacao de expressoes (por exemplo, se o LHS for uma chamada de funcao como fetchData() e o % aparecer duas vezes no RHS), o compilador isolara pipelines complexos usando variaveis de escopo temporarias exclusivas.
​O Padrao de Geracao de Codigo Higienico:
​Transformacao para LHS Simples/Primitivo:
Se o LHS for um literal ou um identificador de variavel simples, a substituicao direta do no na AST e totalmente segura.
​Source:
const doubleCharge = 50 |> % + %;
​Target AST Output:
const doubleCharge = 50 + 50;
​Transformacao para LHS Complexo/Avaliado:
Se o LHS contiver uma expressao ou uma invocacao de funcao, o compilador gera uma variavel temporaria unica (_rsts_pipe_val_X) para garantir que o codigo do LHS seja executado exatamente uma vez.
​Source:
const userAccount = getActiveUser() |> validateAccount(%, %.balance > 0);
​Target AST Output (Hygienic Desugaring):
const _rsts_pipe_val_0 = getActiveUser();

const userAccount = validateAccount(_rsts_pipe_val_0, _rsts_pipe_val_0.balance > 0);
​ARQUITETURA DA IMPLEMENTACAO EM RUST
​Abaixo esta o layout conceitual da funcao do AST visitor que sera integrada ao pipeline de transformacao do rsts:
​pub fn transform_pipeline(lhs: Expr, rhs: Expr) -> Expr {
let mut placeholder_visitor = PlaceholderScanner::new();
rhs.visit_with(&mut placeholder_visitor);
​if placeholder_visitor.has_placeholder {
if lhs.is_pure_identifier_or_literal() {
return replace_placeholders_directly(rhs, lhs);
} else {
let temp_var = generate_unique_compiler_id();
return create_block_with_temp_variable(temp_var, lhs, rhs);
}
} else {
match rhs {
Expr::Call(mut call_expr) => {
call_expr.args.insert(0, ExprOrSpread { expr: Box::new(lhs), ... });
Expr::Call(call_expr)
},
_ => panic!("Syntax Error: Implicit pipeline RHS must be a call expression.")
}
}
}
​PADROES DE ERRO E RECUPERACAO DE SINTAXE
​O compilador deve impor regras rigidas para evitar configuracoes de codigo ambiguas:
​Regra 1: Validacao de Chamada Implicita: Se o usuario nao passar o token %, o RHS obrigatoriamente deve resolver para uma invocacao de funcao ou metodo valido (ex: value |> func()). Se o RHS for uma expressao matematica direta sem % (ex: value |> + 5), o compilador deve emitir um erro apontando o token exato.
​Regra 2: Formatacao de Erros com Clareza: Utilizando o styleText nativo, o compilador exibira mensagens detalhadas durante o rsts build:
​[rsts]: Compilation Error in src/index.ts
Invalid Pipeline Expression: A pipeline without a '%' placeholder must end with a function call.
Help: Did you mean "80 |> % + 5" instead of "80 |> + 5"?
