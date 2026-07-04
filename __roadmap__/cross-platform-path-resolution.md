PLANO DE IMPLEMENTACAO: RESOLUCAO TRANSPARENTE DE CAMINHOS (CROSS-PLATFORM PATH RESOLUTION)

Este documento especifica a arquitetura interna do motor de I/O do rsts para garantir portabilidade absoluta de scripts entre diferentes sistemas operacionais (Linux, Windows e macOS). A solucao e 100% interna e invisivel para o desenvolvedor, eliminando a necessidade de modulos auxiliares como 'path'.

---

1. ARQUITETURA CONTEXT-AWARE NO CORE EM RUST

O interpretador do rsts nao tenta adivinhar se uma string genetica e um caminho de arquivo baseado na presenca de barras. A normalizacao ocorre estritamente por contexto:

- No arquivo de configuracao (rsts.json): O parser em Rust sabe quais chaves representam caminhos (ex: 'logger.file.path') atraves do mapeamento estatico da Struct de configuracao.
- No codigo da aplicacao (.rsts): As funcoes nativas do modulo de sistema de arquivos ('rsts:fs', como 'fs.readTextFile', 'fs.remove', etc.) tratam o argumento de entrada obrigatoriamente como um path no core em Rust.

---

2. FLUXO DE SANITIZACAO E NORMALIZACAO DE BARRAS

Toda string identificada como um caminho de arquivo passa por um pipeline de tratamento no Rust antes de ser submetida as chamadas de sistema (syscalls) do sistema operacional hospedeiro.

Passo 1: Resolucao de Separadores (Target-Based)
- Se o binario do rsts estiver rodando em ambiente Linux ou macOS (POSIX): O core executa uma substituicao estatica de todas as contrabarras ('\') por barras normais ('/'). Isso neutraliza caminhos escritos no padrao Windows que quebrariam no Linux.
- Se o binario estiver rodando em ambiente Windows: O core mantem a string original, visto que o kernel do Windows ja aceita nativamente tanto '/' quanto '\' em suas APIs de file system modernas.

Passo 2: Resolucao de Caminhos Relativos (Canonicalize)
Para garantir que marcadores de navegacao como './' (diretorio atual) e '../' (voltar um diretorio) nao quebrem caso o binario seja executado de fora do diretorio raiz do projeto, o core submete o path a funcao nativa do Rust: 'std::fs::canonicalize'.

O Rust limpa os redundantes, resolve os links simbolicos e computa o caminho absoluto real baseado no Working Directory valido.

---

3. EXEMPLO VISUAL DO FLUXO INTERNO

Cenario: O desenvolvedor escreve um script no Windows usando contrabarras e decide rodar o mesmo arquivo em um servidor de producao Linux.

Codigo do usuario (.rsts):
fs.readTextFile("src\\hooks\\app.log.json");

Fluxo interno no motor em Rust (rodando no target Linux):
1. Captura do argumento da funcao 'fs.readTextFile' -> "src\\hooks\\app.log.json"
2. Invocacao do Sanitizer de Path (Detectado target Linux) -> .replace('\\', "/")
3. Resultado intermediario -> "src/hooks/app.log.json"
4. Invocacao do motor nativo -> std::fs::canonicalize("src/hooks/app.log.json")
5. Path absoluto definitivo entregue ao Linux -> "/home/user/projeto/src/hooks/app.log.json"

---

4. TRANSPARENCIA PARA O USUARIO (ZERO FRICCAO)

- Sem Importacoes: O desenvolvedor nao importa 'path' ou 'fs/promises'. Ele lida com strings limpas.
- Estilo Livre: O padrao universal de barras normais ('/') passa a funcionar em qualquer lugar, e os vicios de contrabarra ('\') trazidos do Windows sao limpos em background.
- Sem Quebras de Infraestrutura: Garante que ferramentas de CLI e scripts de automacao (como ganchos de logs) rodem de forma identica em containers Docker (Linux) e maquinas de desenvolvimento locais.
