PLANO DE IMPLEMENTACAO: OBJETO GLOBAL ARGS COM VALIDACAO ESTRITA (RSTS)

Este documento especifica a inclusao do objeto global protegido 'args' no core do rsts. Diferente de abordagens baseadas em arrays posicionais, esta implementacao converte os argumentos do terminal em um mapeamento de chaves e valores literais, injetando tambem os metadados de execucao do binario.

---

1. ARQUITETURA INTERNA E CAPTURA EM RUST

Quando o binario compilado do rsts e executado, o core em Rust captura o caminho do executavel e processa a lista de argumentos lineares, transformando-os em um 'HashMap<String, String>' antes de disponibiliza-lo no interpretador.

- Metadados do Binario: O Rust utiliza 'std::env::current_exe()' para resolver o caminho absoluto do executavel. O nome do arquivo vira a propriedade '__filename' e a pasta pai vira o '__dirname'.
- Processamento de Argumentos: O motor ignora o indice 0 do terminal usando '.skip(1)' e itera sobre os argumentos fornecidos pelo usuario.

---

2. REGRAS ESTRITAS DE VALIDACAO DA CLI

Para garantir a consistencia do ecossistema do rsts, o parser em Rust aplica regras severas de validacao de sintaxe. Se o usuario passar argumentos externos, eles devem seguir o padrao 'chave=valor'.

- Formato Obrigatorio: Cada argumento deve conter exatamente um caractere '=' separando a chave do valor. A ausencia do '=' dispara um erro critico.
- Proibicao de Espacos: Nao sao permitidos espacos em branco antes ou depois do sinal de igual (ex: 'port = 8080' ou 'port= 8080'). O terminal do OS quebraria isso em blocos separados, o que viola o validador.
- Tratamento de Strings: Todos os valores sao injetados como strings puras. Conversões para tipos como number ou boolean ficam a cargo do desenvolvedor no codigo do script.
- Excecao de Tolerancia: Se a lista de argumentos estiver vazia (ex: o usuario deu dois cliques no .exe no Windows), o rsts NAO crasha. Ele apenas gera o objeto contendo os metadados '__filename' e '__dirname', permitindo que o script use fallbacks.

Se qualquer regra de formato for violada, o rsts aborta a execucao imediatamente:
CLI Error: Invalid argument format. Expected strict key=value without spaces.
Process exited with code 1.

---

3. COMPORTAMENTO SINTATICO E EXEMPLOS DE USO (ENGLISH ONLY)

Execution Command in Terminal (Windows or Linux):
./my-app port=8080 env=production

Code inside the application (.rsts):

fn main() {
    // Destructuring the global 'args' object directly by key names
    const { port, env, __filename, __dirname } = args;

    console.log(`Executable Name: ${__filename}`); // "my-app" or "my-app.exe"
    console.log(`Directory Path: ${__dirname}`);   // "/usr/local/bin" or "C:\apps"
    console.log(`Port Variable: ${port}`);         // "8080"
    console.log(`Environment: ${env}`);           // "production"
}
REFERENCIA COMPLETA: O QUE O NODE.JS ENTREGA NA EXECUCAO

Para fins de comparacao e mapeamento de compatibilidade, abaixo esta a lista exaustiva de como o Node.js expoem metadados, argumentos e informacoes do sistema durante a execucao de um processo.

---

1. O ARRAY PROCESS.ARGV (ARGUMENTOS BRUTOS)

O Node.js nao limpa nem trata os dados do terminal. Se o usuario executar:
node /home/user/app.js port=8080 env=production

O 'process.argv' entrega um array indexado:
- process.argv[0] -> String contendo o caminho do executavel do Node.js (ex: "/usr/bin/node").
- process.argv[1] -> String contendo o caminho do arquivo JavaScript executado (ex: "/home/user/app.js").
- process.argv[2] -> String bruta da primeira flag ("port=8080").
- process.argv[3] -> String bruta da segunda flag ("env=production").

---

2. VARIAVEIS GLOBAIS DE ESCOPO DE MODULO (COMMONJS)

Injetadas em tempo de execucao de forma magica em cada arquivo isolado:
- __filename -> Caminho absoluto completo ate o arquivo atual.
- __dirname  -> Caminho absoluto ate a pasta onde o arquivo atual reside.
- module     -> Objeto de controle do modulo atual (metadados, id, exports).
- exports    -> Referencia direta ao module.exports para exportacao de funcoes/classes.
- require    -> Funcao nativa para importar outros modulos e dependencias.

---

3. PROPRIEDADES E METODOS DO OBJETO GLOBAL 'PROCESS'

O Node.js expoem o estado do Kernel do Sistema Operacional e da Engine V8 atraves deste objeto global pesado:

Metadados do Processo e Sistema:
- process.env          -> Objeto contendo todas as variaveis de ambiente da maquina (USER, PATH, HOME, etc.).
- process.pid          -> Numero identificador do processo (PID) gerado pelo Kernel do OS.
- process.platform     -> String indicando o sistema operacional ("linux", "win32", "darwin").
- process.arch         -> String indicando a arquitetura do processador ("x64", "arm64").
- process.cwd()        -> Funcao que retorna o Current Working Directory (onde o terminal estava aberto).
- process.title        -> String indicando o nome do processo no Gerenciador de Tarefas do OS.
- process.version      -> String com a versao atual do Node.js instalado.
- process.versions     -> Objeto com as versoes de todos os nucleos internos (v8, openssl, zlib, uv).

Controle de Ciclo de Vida e Fluxo:
- process.exit(code)   -> Encerra o processo imediatamente utilizando o codigo informado (0 para sucesso, 1 para erro).
- process.kill(pid)    -> Envia um sinal de encerramento do sistema operacional para outro processo ativo.
- process.nextTick(fn) -> Joga uma funcao para o topo da fila de microtasks do Event Loop do Node.js.

Streams Nativas de I/O (Input/Output):
- process.stdout       -> Stream de escrita correspondente a saida padrao do terminal (usado pelo console.log).
- process.stderr       -> Stream de escrita correspondente a saida de erro do terminal (usado pelo console.error).
- process.stdin        -> Stream de leitura para capturar dados digitados pelo usuario em tempo real no terminal.

Metricas de Hardware e Telemetria:
- process.memoryUsage() -> Retorna um objeto com o consumo de RAM em bytes (heapTotal, heapUsed, rss, external).
- process.cpuUsage()    -> Retorna o tempo de uso de CPU gasto pelo processo atual em microssegundos.
- process.uptime()      -> Retorna um numero com a quantidade de segundos em que o processo esta rodando.
