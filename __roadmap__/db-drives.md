Focado 100% nos bancos de dados! Aqui está o guia completo de implementação dos drivers nativos para o rsts utilizando a estratégia de Geração de Código Estática (Codegen).
​1. Mapeamento da Sintaxe (TS) para o Motor (Rust)
​O seu compilador vai interceptar o código escrito pelo desenvolvedor em .rsts e traduzir os nós da AST (Abstract Syntax Tree) diretamente para o equivalente em Rust utilizando os crates sqlx (para PostgreSQL e MySQL) e |mongodb` (para MongoDB).
​PostgreSQL & MySQL (sqlx)
​Quando o desenvolvedor escreve a importação e a query, o gerador de código do seu compilador faz a seguinte substituição de texto antes de compilar o binário final:
