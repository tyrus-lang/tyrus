PLANO DE IMPLEMENTAÇÃO TÉCNICA: O ECOSSISTEMA @CHUNK NO rsts
​Este documento consolida a especificação de design, comportamento do compilador, validações de editor (LSP) e exemplos práticos para o recurso de processamento em lotes da linguagem rsts. O foco central é entregar máxima performance nativa em Rust mantendo uma Developer Experience (DX) intuitiva para devs vindos do TypeScript.
​VISÃO GERAL E CASOS DE USO (DX)
​O @chunk foi projetado para mitigar estouros de memória RAM e sobrecarga de I/O em ambientes de produção ao lidar com volumetria de dados. Ele elimina o boilerplate matemático de fatiamento (.slice(), contadores e loops while complexos).
​Principais Cenários de Aplicação:
​Inserções em Massa no Banco de Dados (Bulk Inserts): Divisão de arrays gigantescos (ex: 20.000 registros) em lotes menores para não travar o pool de conexões do driver.
​Consumo de APIs de Terceiros (Webhooks/Notificações): Adaptação a limites estritos de payloads externos (ex: limite de 500 tokens por requisição do Firebase).
​Relatórios e Scripts de Background: Processamento em ondas controladas para garantir previsibilidade e isolamento de falhas.
​ANÁLISE ESTÁTICA E COMPORTAMENTO DO EDITOR (LSP)
​Para evitar erros em tempo de execução e garantir que o código se comporte exatamente como o desenvolvedor espera, o Language Server (LSP) do rsts valida a estrutura em tempo real no editor, aplicando a linha ondulada vermelha antes mesmo do build.
​Regras de Validação do LSP:
​Checagem de Tipo Obrigatório: O configurador @chunk(size) na assinatura da função exige que ao menos um dos parâmetros recebidos seja do tipo Array. Se não for, o editor barra imediatamente: ↳ Erro: [rsts] @chunk(size) requires at least one parameter to be of an Array type.
​Inferência de Alvo: Se a função receber múltiplos parâmetros (ex: fn processar(lista: Item[], token: string)), o LSP identifica o argumento do tipo Array automaticamente como o alvo do fatiamento, mantendo os outros estáticos.
​Exigência de Marcador Interno: Se a função decorada contiver múltiplas linhas, o LSP obriga a presença de um modificador de instrução @chunk ou de um bloco chunk { ... }. Caso contrário, dispara o erro: ↳ Erro: [rsts] Multi-line function decorated with @chunk(size) requires an internal chunk marker or block.
​SINTAXE E ARQUITETURA DE CÓDIGO (EXEMPLOS PRÁTICOS)
​O ecossistema se divide em três abordagens cirúrgicas para dar total flexibilidade ao desenvolvedor.
​Cenário A: Linha Única (Automação Implícita)
​Se o corpo da função possuir apenas uma instrução, não há necessidade de marcadores internos. O compilador assume que o fatiamento deve envelopar o escopo inteiro de forma automatizada.
​@chunk(100)
fn salvarTudo(usuarios: Usuario[]) {
db.salvar(usuarios); // O rsts chunka automaticamente aqui
}
​Cenário B: Modificador de Instrução (Statement Modifier)
​Para funções de múltiplas linhas onde ações globais (como logs de auditoria) devem rodar apenas uma vez, o desenvolvedor usa o @chunk como um prefixo colado na linha exata que manipulará os dados pesados.
​@chunk(100)
fn processarNovosAssinantes(usuarios: Usuario[]) {
console.log("Iniciando processo para " + usuarios.length + " usuários.");
​@chunk
db.salvarUsuarios(usuarios); // APENAS esta linha roda em lote (de 100 em 100)
​console.log("Processamento finalizado com sucesso.");
}
​Cenário C: Bloco de Lote (chunk Expression)
​Quando múltiplas operações precisam acontecer dentro do mesmo lote antes de avançar para o próximo, utiliza-se a estrutura de bloco. Isso resolve o problema de logs repetitivos e gerencia fluxos mistos (ações em lote + ações individuais).
​Se houver 401 usuários, o bloco abaixo rodará exatamente 5 vezes (4 lotes de 100 e 1 lote residual de 1).
​@chunk(100)
fn rotinaDeVendas(usuarios: Usuario[]) {
console.log("Iniciando processamento..."); // Roda 1 vez
​chunk {
db.salvar(usuarios); // 1. Operação em LOTE: Salva os 100 usuários de uma vez no banco
​for (let usuario of usuarios) {
email.enviarBoasVindas(usuario.email); // 2. Operação INDIVIDUAL: Loop tradicional rodando APENAS nos 100 itens do lote atual
}
}
​console.log("Todos os lotes foram processados!"); // Roda 1 vez
}
​ENGENHARIA DO COMPILADOR (MAPEAMENTO RUST)
​Por baixo dos panos, o compilador do rsts reescreve o código gerando loops altamente otimizados baseados no método .chunks() nativo do Rust.
​Reconexão de Escopo Dinâmico:
​Fora do Bloco/Linha Marcada: A variável do array mantém sua referência original e estática (permitindo ler o .length total do payload).
​Dentro do Bloco/Linha Marcada: O identificador do array é temporariamente mascarado pelo slice da iteração atual, assumindo o tamanho limite definido no configurador (max 100). Ao sair do bloco, ele recupera o estado original instantaneamente.
​Abstração de Compilação do Bloco chunk (Mental):
​fn rotina_de_vendas(usuarios_completo: Vec<Usuario>) {
println!("Iniciando processamento...");
​for batch in usuarios_completo.chunks(100) {
let usuarios = batch;
​db::salvar(usuarios);
​for usuario in usuarios {
email::enviar_boas_vindas(&usuario.email);
}
}
​println!("Todos os lotes foram processados!");
}
