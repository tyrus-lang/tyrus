PLANO DE IMPLEMENTACAO: FUNCAO GLOBAL SLEEP NATIVA NO RSTS

Este documento especifica a inclusao da funcao global 'sleep' diretamente no core da runtime do rsts. O design elimina a necessidade do operador 'await' no espaco do usuario, delegando ao compilador e ao motor em Rust o gerenciamento do bloqueio ou suspensao do fluxo de execucao.

---

1. ARQUITETURA DE BAIXO NIVEL E COMPORTAMENTO EM RUST

Como o rsts nao opera sobre um laço de eventos (event loop) tradicional de Javascript, a execucao do 'sleep' pode ser tratada de forma síncrona/bloqueante direto na thread de execucao do bytecode, ou atraves de suspensoes controladas pelo interpretador.

- Mecanismo do Interpretador: Quando o executor do bytecode encontra a instrucao correspondente ao 'sleep', ele extrai o argumento de tempo (milissegundos).
- Execucao no Core: O core em Rust invoca diretamente a suspensao da thread atual utilizando 'std::thread::sleep(std::time::Duration::from_millis(ms))'.
- Performance: Nao ha instanciacao de estruturas de Promises ou microtasks. O interpretador pausa a execucao fisica da thread da aplicacao, poupando CPU ate que o tempo termine.

---

2. SINTAXE E ESCOPO GLOBAL (SEM AWAIT)

A funcao e tratada como uma Keyword global de primeira classe pelo compilador, ficando disponivel na raiz do escopo de qualquer arquivo da aplicacao, sem necessidade de imports.

Exemplo de uso no codigo do usuario:

fn carregarDados() {
    console.log("Iniciando leitura do disco...");
    
    // Execucao direta e sincrona. O compilador nao exige 'await'
    sleep(2000); 
    
    console.log("Leitura concluida apos 2 segundos.");
}

---

3. TRATAMENTO DE ERROS E PARAMETROS

- Validacao de Tipo: O compilador valida na fase de analise semantica se o argumento passado para 'sleep' e estritamente um valor numerico valido (inteiro positivo). Caso contrario, o processo de compilacao e abortado.
- Valores Invalidos: Se o usuario passar um numero negativo ou zero, o compilador emitira um erro ou o Rust ignorara a chamada instantaneamente (0ms), evitando panicos na runtime.
