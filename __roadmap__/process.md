PESQUISA CONSOLIDADA: OBJETO PROCESS NO NODE.JS LTS

Este documento traz o mapeamento completo do objeto 'process' global do Node.js LTS, dividindo seus recursos por categorias, identificando o que está obsoleto e detalhando como o Rust pode otimizar drasticamente cada um deles no ecossistema do rsts.

---

1. RECURSOS ATUAIS (SEPARADOS POR CATEGORIAS)

CATEGORIA A: ARGUMENTOS E DIRETÓRIOS
- process.argv: Array com os argumentos passados na linha de comando.
- process.argv0: O nome original do executável que iniciou o processo.
- process.cwd(): Retorna o diretório de trabalho atual (Current Working Directory).
- process.chdir(dir): Altera o diretório de trabalho atual do processo.

CATEGORIA B: FLUXOS DE ENTRADA/SAÍDA (I/O)
- process.stdout: Stream de saída padrão (console.log usa por baixo).
- process.stderr: Stream de erro padrão (console.error usa por baixo).
- process.stdin: Stream de entrada padrão (leitura de dados do teclado/terminal).

CATEGORIA C: METADADOS E METRICAS DE SISTEMA
- process.pid: O ID numérico do processo atual no Sistema Operacional.
- process.ppid: O ID numérico do processo pai.
- process.platform: Identifica o SO (ex: 'linux', 'win32', 'darwin').
- process.arch: Identifica a arquitetura da CPU (ex: 'x64', 'arm64').
- process.env: Objeto contendo as variáveis de ambiente.
- process.uptime(): Retorna há quantos segundos o processo está rodando.

CATEGORIA D: PERFORMANCE E MEMÓRIA
- process.memoryUsage(): Retorna o uso de memória (Heap, RSS, External).
- process.availableMemory(): Memória ainda disponível para o processo (Node moderno).
- process.constrainedMemory(): Limite de memória se rodando em containers (ex: Docker).
- process.cpuUsage(): Retorna o tempo de CPU consumido pelo usuário e sistema.
- process.hrtime.bigint(): Medição de tempo de alta precisão em nanosegundos (BigInt).

CATEGORIA E: CONTROLE E EVENTOS DE CICLO DE VIDA
- process.exit(code): Finaliza o processo imediatamente com o código informado.
- process.exitCode: Define qual será o código de saída padrão quando o loop acabar.
- process.kill(pid, signal): Envia um sinal do SO para outro processo específico.
- process.nextTick(callback): Adiciona o callback na fila de microtasks do event loop.
- Eventos Globais: process.on('uncaughtException'), process.on('unhandledRejection'), process.on('exit'), process.on('beforeExit').

---

2. O QUE ESTÁ OBSOLETO OU DESENCORAJADO (DEPRECATED)

- process.mainModule: Totalmente obsoleto com a chegada dos ES Modules (import/export). Não deve existir no rsts.
- process.binding(): Antigo método interno para expor código C++ nativo para o JavaScript. Foi removido/protegido porque expunha vulnerabilidades e foi substituído por N-API e Addons modernos.
- process.config: Objeto gigante que trazia as configurações de como o binário do Node original foi compilado em C++. Inútil para scripts de usuário.
- process.umask(): Desencorajado ou modificado em sistemas POSIX porque altera as permissões globais de criação de arquivos do processo inteiro, causando condições de corrida (race conditions) em ambientes concorrentes.
- process.nextTick(): Embora ainda muito usado no Node por legado, o uso moderno favorece a API global padronizada dos navegadores: queueMicrotask().

---

3. COMO MELHORAR E OTIMIZAR ESSAS APIS USANDO O RUST

A) Otimização do process.cwd() e process.chdir():
No Node, ler o cwd exige uma conversão da string do sistema operacional para uma string gerenciada pela V8 Heap. No Rust, 'std::env::current_dir()' e 'std::env::set_current_dir()' conversam direto com as estruturas de caminhos ('PathBuf') do Kernel de forma atômica e com custo zero de alocação de memória se tratados puramente no core.

B) Otimização Máxima de I/O (stdout/stderr):
No Node, escrever no stdout passa por um fluxo complexo de streams assíncronas no JS. No Rust, o seu compilador pode travar o buffer nativo do terminal usando 'std::io::stdout().lock()' para escritas em lote. Isso faz com que scripts CLI que cospem muitos logs rodem até 10x mais rápido que no Node tradicional.

C) Métricas de Memória e CPU Sem Alocação (Zero-Cost):
Quando você chama 'process.memoryUsage()' no Node, o runtime precisa parar momentaneamente para criar um novo objeto JavaScript na Heap, alocando mais memória RAM apenas para te dizer quanta memória você está usando. No Rust, coletar dados do sistema (/proc no Linux ou APIs do Windows) preenche estruturas estritas com inteiros primitivos ('u64'), consumindo exatamente zero bytes adicionais de RAM incremental.

D) Tipagem Forte no process.platform e process.arch:
O Node retorna strings puras dinâmicas nestas propriedades. No rsts, usando a União Discriminada (que escolhemos para o readdir), o seu compilador pode limitar estritamente as strings aceitas de acordo com as plataformas que o Rust suporta compilar por padrão:

interface Process {
    platform: "linux" | "windows" | "macos" | "freebsd";
    arch: "x64" | "arm64" | "x86";
}

---

4. EXEMPLO DE IMPLEMENTAÇÃO DO PROXIMO PASSO (PROCESS.CWD)

Como você já tem o 'process.env' funcionando, a inclusão do 'cwd()' no objeto 'process' global fica extremamente direta no seu compilador:

import { process } from "os"; // Ou mantido de forma 100% global pelo rsts

fn main() {
    // Captures the current folder execution path directly from Rust's syscall
    const currentPath = process.cwd();
    
    println(`The script is executing inside: ${currentPath}`);
}
