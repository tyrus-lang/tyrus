PLANO DE IMPLEMENTAÇÃO: PARALELISMO E CONCORRÊNCIA (FASE 1)
​Este documento estabelece a especificação técnica oficial para o motor de concorrência e tarefas em background da linguagem rsts, focado em alta performance através do runtime Tokio (Rust), com importações explícitas e validações rígidas do compilador.
​O MÓDULO rsts:tasks
​Todo o ecossistema de paralelismo deixa de poluir o escopo global e passa a residir na Standard Library da linguagem. Para este MVP da Fase 1, o módulo exporta estritamente dois componentes fundamentais: spawn e channel.
​Exemplo de importação:
import { spawn, channel } from "rsts:tasks";
​O Mecanismo spawn:
O spawn deixa de ser uma palavra-chave reservada e passa a atuar como uma função de alta ordem. Ele recebe como argumento obrigatório uma função anônima assíncrona, isolando o escopo de execução em uma Task leve do Tokio.
​O Mecanismo channel:
Função que cria um canal de comunicação unidirecional e fortemente tipado para transferência de dados entre as threads leves.
​Retorno por Tupla: Devolve um array de duas posições.
​Ordem Estrita: A posição 0 é sempre a função de envio (send) e a posição 1 é sempre a função de recebimento (receive).
​Autonomia de Nomenclatura: O desenvolvedor pode batizar as funções usando desestruturação, mas o comportamento é ditado pela ordem das posições.
​Exemplo de criação do canal:
let [enviarDado, aguardarDado] = channel<string>();
​EXEMPLO DE USO REAL: FLUXO DE CHECKOUT ASSÍNCRONO
​Cenário prático onde a rota cria o pedido no banco de dados local enquanto, em paralelo, busca o token de pagamento em uma API externa lenta.
​import { db } from "rsts:db";
import { gatewayPagamento } from "../services";
import { spawn, channel } from "rsts:tasks";
​export async function finalizarCompra(req, res) {
// Cria o canal para transportar o Token (string) do Gateway externo
let [send, receive] = channel<string>();
​// Dispara a Task Paralela em outra CPU para bater na API externa
spawn(async () => {
let resultadoGateway = await gatewayPagamento.criarIntent(req.body.valor);
let tokenGerado = resultadoGateway.id_token;
​// Injeta o token gerado para dentro do canal
await send(tokenGerado);
});
​// Enquanto a API externa responde, a thread principal salva o pedido localmente
let novoPedido = await db.Pedido.create({
usuarioId: req.userId,
total: req.body.valor,
status: "AGUARDANDO_PAGAMENTO"
});
​// A thread principal pausa de forma assíncrona até o canal receber o token
let tokenDoGateway = await receive();
​// Vincula o token recebido ao pedido local
await db.Pedido.update(novoPedido.id, {
gatewayToken: tokenDoGateway
});
​return res.json({
sucesso: true,
pedidoId: novoPedido.id,
tokenPix: tokenDoGateway
});
}
​AS REGRAS RÍGIDAS DO SUPER LINTER DO SPAWN
​O compilador e o editor (LSP) realizam análise estática em tempo real para impedir o uso inadequado do paralelismo.
​ALERTAS DE ABUSO (ERROS FATAIS DE COMPILAÇÃO)
​Cenário A: Aguardar o Spawn Imediatamente (await spawn)
​Exemplo de código: await spawn(async () => { ... });
​Motivo do bloqueio: Anula o propósito do background e adiciona overhead.
​Ação do Linter: O build falha. O editor exibe um Quick Fix para remover a chamada do spawn e executar a função diretamente.
​Cenário B: Execução de Funções Síncronas (Bloqueantes)
​Exemplo de código: spawn(() => calcularFibonacci(45));
​Motivo do bloqueio: Funções sem a marcação async monopolizam a thread do Tokio e travam o loop de eventos.
​Ação do Linter: Erro de compilação. Exige que a função interna seja estritamente assíncrona.
​Cenário C: Explosão de Tarefas (Task Explosion)
​Exemplo de código: Chamar spawn() dentro de um laço while(true) ou loops numéricos massivos sem um ponto de escape ou delay.
​Motivo do bloqueio: Cria instâncias mais rápido do que a CPU processa, estourando a memória do servidor.
​Ação do Linter: Erro de compilação por risco de exaustão de recursos.
​Cenário D: Quebra de Atomicidade em Transações
​Exemplo de código: Tentar disparar um spawn(async () => { await db.User.create(...) }) dentro de um bloco fechado de db.transaction().
​Motivo do bloqueio: A thread paralela perde o ponteiro de isolamento da conexão daquela transação específica.
​Ação do Linter: Erro de compilação na análise de escopo.
​DIAGNÓSTICOS DE OPORTUNIDADE (WARNINGS)
​O linter monitora o encerramento de rotas ou funções que realizam Entrada e Saída (I/O) desnecessária antes de responder ao ciclo principal.
​Exemplo de código lento:
async function salvarLog(dados) {
await db.Log.save(dados);
await enviarNotificacaoSlack();
return true;
}
​Ação do Linter: Emite um aviso sugerindo a otimização no terminal:
[rsts lint warning]: A função enviarNotificacaoSlack não bloqueia o retorno de salvarLog. Sugestão: Envolva a chamada em spawn(async () => { ... }) para acelerar a resposta da aplicação.

PLANO DE IMPLEMENTAÇÃO: CONCORRÊNCIA E CONTROLE DE TEMPO (FASE 2)
​Este documento expande o módulo rsts:tasks da Standard Library, introduzindo o gerenciamento avançado de tempo, sincronização múltipla de tarefas assíncronas e travas universais do Linter contra o congelamento de threads físicas.
​NOVAS EXPORTAÇÕES DO MÓDULO rsts:tasks
​O módulo rsts:tasks passa a incorporar quatro ferramentas essenciais para o controle de fluxo assíncrono e paralelo:
​A. sleepTask(ms: i64)
Função puramente assíncrona que suspende a execução da tarefa atual pelo tempo determinado em milissegundos.
​Comportamento no Core: Em vez de congelar a thread do sistema operacional, ela cede o controle (yield) de volta ao Tokio, permitindo que a CPU processe outras tarefas ativas enquanto o cronômetro não zera.
​B. spawnAll(...tasks)
Mecanismo de sincronização coletiva (antigo join). Recebe um conjunto de tarefas paralelas e suspende o fluxo atual até que absolutamente todas as tarefas passadas tenham sido totalmente concluídas.
​Exemplo de sintaxe: let [resultadoA, resultadoB] = await spawnAll(taskA(), taskB());
​C. timeoutTask(ms: i64, task)
Mecanismo de segurança contra travamentos externos. Cancela a execução da tarefa passada por argumento caso ela não termine dentro do limite de milissegundos estipulado, disparando uma exceção tratável.
​D. spawnRace(...tasks)
Mecanismo de concorrência competitiva (antigo select). Dispara múltiplas tarefas em paralelo e devolve imediatamente o resultado da primeira tarefa que terminar a execução, abortando ou ignorando as demais.
​REGRAS UNIVERSAIS DO LINTER CONTRA BLOQUEIOS ASSÍNCRONOS
​As proteções contra travamentos de threads físicas deixam de ser exclusivas do escopo do "spawn" e passam a valer para qualquer função do projeto marcada com a palavra-chave "async".
​A. Bloqueio de Pausas do Sistema Operacional
O Linter intercepta e proíbe o uso de funções de pausa bruta vindas de módulos de baixo nível (como o sleepOs de rsts:os) dentro de qualquer contexto assíncrono.
​Ação do Linter: Erro Fatal de Compilação. O build é abortado com a sugestão de substituição pelo comando "await sleepTask()".
​B. Bloqueio de Laços de Espera (Busy Waiting)
O compilador analisa a estrutura interna de laços de repetição (while e for). Se detectar um laço que roda continuamente baseado apenas em validação de relógio (ex: checar Date.now()) sem nenhuma instrução de escape assíncrono ou "await" interno, o build é travado.
​Motivo: Evitar o cenário de CPU Starvation, onde uma tarefa consome 100 por cento de um núcleo da CPU inutilmente.
​C. Bloqueio de Estruturas Falsas de Espera
Tentativas de criar estruturas personalizadas de atraso de tempo (como objetos de Promise/Future vazios que usam bloqueios síncronos por debaixo dos panos para simular tempo) são identificadas e barradas na análise estática de fluxo do compilador.
​CENÁRIOS REAIS DE APLICABILIDADE NO ECOSSISTEMA
​O uso do sleepTask e das novas funções de sincronização é padronizado e documentado para três pilares de resiliência em produção:
​Cenário A: Mecanismo de Tentativas (Retry com Backoff)
Uso do sleepTask para gerenciar o tempo de descanso do sistema entre falhas de APIs externas (como falha no envio de e-mails), aguardando alguns segundos de forma leve antes de disparar a próxima tentativa.
​Cenário B: Consulta Repetitiva (Polling)
Uso do sleepTask dentro de loops controlados para consultar o status de transações de pagamento (como o Pix) de tempos em tempos sem sobrecarregar o processador ou o servidor do banco.
​Cenário C: Controle de Vazão (Rate Limiting)
Uso do sleepTask como limitador de velocidade no processamento de filas massivas (como disparos de webhooks ou notificações), garantindo que a aplicação respeite os limites de requisições por segundo de serviços terceiros.

PLANO DE IMPLEMENTAÇÃO: ESTADO COMPARTILHADO SEGURO (FASE 3)
​Este documento estabelece a especificação técnica para o gerenciamento de estado compartilhado entre tarefas paralelas na linguagem rsts através do tipo Mutex, garantindo exclusão mútua e desarmamento automático de travas por escopo.
​O TIPO DE DADO Mutex<T>
​Para cenários onde múltiplas tarefas paralelas (spawns) precisam ler e alterar a mesma informação na memória simultaneamente, o módulo rsts:tasks expõe o tipo de dado Mutex<T>.
​Características do Mutex:
​Container Protetor: Ele funciona como um wrapper de segurança em volta de um tipo primitivo, objeto ou array.
​Inicialização Obrigatória: Ele deve sempre nascer carregando um valor inicial através de sua factory function.
​Imutabilidade do Container: A variável que carrega o Mutex deve ser declarada como const, pois o container nunca muda, apenas o dado lá dentro.
​Sintaxe de inicialização:
const totalAcessos = Mutex<u32>(0);
​O MÉTODO OPERACIONAL .lock() E O CICLO DE VIDA DA TRAVA
​Para interagir com o valor protegido, a tarefa é obrigada a invocar o método assíncrono .lock(). O dado fica completamente inacessível para manipulação direta sem esta chamada.
​O fluxo de controle segue três regras rígidas:
​A. Espera Assíncrona (await)
A chamada deve ser precedida por await. Se outra tarefa estiver editando o dado naquele milissegundo, a tarefa atual pausa sua execução de forma leve até que a chave da memória seja liberada.
​B. Isolamento por Bloco (Atomicidade)
Uma vez obtido o controle, a tarefa atual tem exclusividade total sobre a propriedade .value do ponteiro retornado. Nenhuma outra thread consegue interceptar o dado entre as linhas de execução do bloco atual.
​C. Destrancamento Automático por Escopo (Unlock Automático)
O desenvolvedor não precisa (e não deve) chamar um método de destrancamento. O compilador do rsts monitora o ciclo de vida da variável de controle. Assim que o fluxo atinge o caractere de fechamento de chave ( } ) do bloco onde o lock foi gerado, o rsts realiza o unlock automaticamente nos bastidores.
​EXEMPLO TÉCNICO DE USO
​Exemplo de duas tarefas paralelas atualizando o mesmo contador global de forma segura sem risco de Data Race:
​import { spawn, Mutex } from "rsts:tasks";
​async function main() {
// Inicializa o guardião protetor com um inteiro de 32 bits sem sinal
const totalAcessos = Mutex<u32>(0);
​// Tarefa Paralela A
spawn(async () => {
// Solicita a trava e isola o escopo da Tarefa A
let guardaA = await totalAcessos.lock();
guardaA.value += 1;
guardaA.value += 5;
// O rsts identifica o fim do bloco e faz o unlock automático aqui
});
​// Tarefa Paralela B
spawn(async () => {
// Aguarda a Tarefa A terminar (se ela estiver executando) e assume o controle
let guardaB = await totalAcessos.lock();
guardaB.value += 10;
// Unlock automático disparado aqui
});
}

PLANO DE IMPLEMENTAÇÃO: OTIMIZAÇÃO E AÇÕES NÃO-BLOQUEANTES (FASE 4)
​Este documento estabelece a especificação técnica para a Fase 4 do ecossistema de concorrência da linguagem rsts, introduzindo o guardião de leitura/escrita (RwLock) e os métodos de checagem não-bloqueante (os três "Try").
​O NOVO TIPO DE DADO RwLock<T>
​Para otimizar cenários onde a memória sofre muitas leituras simultâneas e poucas escritas, o módulo rsts:tasks exporta o tipo RwLock<T> (Read-Write Lock).
​Diferente do Mutex tradicional, o RwLock divide o seu acesso em dois métodos bloqueantes que exigem o uso de "await":
​A. .read()
Permite o acesso simultâneo de múltiplas tarefas em paralelo. Contanto que nenhuma tarefa esteja alterando o dado, infinitas tarefas podem ler o valor ao mesmo tempo.
​B. .write()
Solicita acesso exclusivo para alteração do dado. Bloqueia completamente o ecossistema até que a tarefa termine e saia do escopo.
​Exemplo de uso básico do RwLock (Modo Bloqueante):
​import { spawn, RwLock } from "rsts:tasks";
​async function main() {
const config = RwLock<string>("producao");
​// Tarefa de Leitura (Várias podem rodar juntas)
spawn(async () => {
let leitura = await config.read();
console.log(leitura.value);
// Destranca a leitura automaticamente no fim do bloco
});
​// Tarefa de Escrita (Bloqueia o mundo até terminar)
spawn(async () => {
let escrita = await config.write();
escrita.value = "homologacao";
// Destranca a escrita automaticamente no fim do bloco
});
}
​OS MÉTODOS NÃO-BLOQUEANTES (OPERADOS VIA "TRY")
​Para evitar que uma tarefa fique aguardando em modo de espera, a Fase 4 introduces variantes que testam a disponibilidade do dado instantaneamente.
​Esses métodos NÃO usam "await". Se o recurso estiver livre, eles retornam o guardião do dado. Se estiver ocupado, retornam o valor booleano "false" imediatamente.
​A. Mutex.tryLock()
Tenta obter controle exclusivo sobre o Mutex. Falha se qualquer outra tarefa estiver segurando a trava do Mutex no momento.
​B. RwLock.tryRead()
Tenta ler o valor do RwLock. Só falha se houver alguma tarefa realizando uma operação de escrita (.write) naquele milissegundo.
​C. RwLock.tryWrite()
Tenta obter controle exclusivo de escrita no RwLock. Falha se houver qualquer tarefa lendo (.read) ou outra tarefa escrevendo (.write).
​TABELA DE COMPATIBILIDADE DE ACESSO
​Comportamento do motor rsts ao processar os métodos "Try":
​Se o estado atual do RwLock for LIVRE: .tryRead()  -> Retorna o guardião de leitura (Sucesso) .tryWrite() -> Retorna o guardião de escrita (Sucesso) 
​Se o estado atual do RwLock for LENDO (Uma ou mais tarefas): .tryRead()  -> Retorna o guardião de leitura (Sucesso) .tryWrite() -> Retorna false imediatamente (Falha) 
​Se o estado atual do RwLock for ESCREVENDO (Uma tarefa exclusiva): .tryRead()  -> Retorna false imediatamente (Falha) .tryWrite() -> Retorna false imediatamente (Falha) 
​EXEMPLO PRÁTICO DOS MÉTODOS "TRY" (NÃO-BLOQUEANTES)
​Exemplo demonstrando a lógica de desvio quando um recurso está ocupado sem prender a execução no await:
​import { spawn, Mutex, RwLock } from "rsts:tasks";
​async function rotinas() {
const indicador = Mutex<u32>(10);
const cacheDados = RwLock<string>("dados_antigos");
​// Exemplo com Mutex.tryLock()
spawn(async () => {
let guarda = indicador.tryLock();
​if (guarda === false) {
console.log("Mutex ocupado. Pulando esta execução para poupar CPU.");
} else {
guarda.value += 1;
// Unlock automático do Mutex aqui
}
});
​// Exemplo com RwLock.tryRead()
spawn(async () => {
let leitura = cacheDados.tryRead();
​if (leitura === false) {
console.log("Alguém está escrevendo no cache. Usando fallback local.");
} else {
console.log(Cache lido com sucesso: ${leitura.value});
// Liberação automática da leitura aqui
}
});
​// Exemplo com RwLock.tryWrite()
spawn(async () => {
let escrita = cacheDados.tryWrite();
​if (escrita === false) {
console.log("Cache sendo usado para leitura. Faxina adiada.");
} else {
escrita.value = "dados_novos";
// Liberação automática da escrita aqui
}
});
}

PLANO DE LIMITAÇÃO DE CONCORRÊNCIA E RECURSOS (FASE 5)
​Este documento estabelece a especificação técnica para a Fase 5 da linguagem rsts, introduzindo o controle de concorrência coletiva via Semaphore, os métodos de captura de permissões (bloqueante e de escape) e as diretrizes globais de dimensionamento de threads do motor.
​O TIPO DE DADO Semaphore
​Para proteger o servidor contra esgotamento de recursos (como excesso de conexões abertas ao banco ou leitura simultânea de arquivos pesados), o módulo rsts:tasks expõe o tipo Semaphore.
​Diferente do Mutex (que permite apenas 1 acesso), o Semaphore funciona como um distribuidor de ingressos, permitindo que um limite numérico "N" de tarefas rodem em paralelo.
​O Semaphore expõe dois métodos de captura:
​A. .acquire() [Bloqueante]
Exige o uso de "await". Solicita um ingresso ao Semáforo. Se todas as vagas estiverem preenchidas, a tarefa atual pausa sua execução até que uma vaga seja liberada.
​B. .tryAcquire() [Não-Bloqueante]
NÃO usa "await". Tenta capturar uma vaga instantaneamente. Se houver vagas, retorna o guardião da permissão. Se o semáforo estiver lotado, ignora a espera e retorna o booleano "false" imediatamente.
​C. Liberação Automática (Release)
Assim como os locks, o desenvolvedor não chama um método de devolução. O rsts monitora o escopo. Quando a tarefa atinge o fechamento de chaves ( } ) do bloco onde a permissão foi gerada, o ingresso é devolvido automaticamente ao Semáforo.
​Sintaxe de inicialização:
const limiteRequisicoes = Semaphore(5); // Permite até 5 tarefas juntas
​CONFIGURAÇÃO GLOBAL DE THREADS (RSTS_THREADS)
​O motor rsts (Tokio) gerencia tarefas leves sobre um pool fixo de threads físicas do Sistema Operacional. O ajuste desse pool é feito globalmente:
​Variável de ambiente padrão: RSTS_THREADS=N
​Comportamento de Fábrica: Se omitida, o rsts detecta e usa exatamente o número de núcleos (cores) lógicos da CPU da máquina.
​Aviso de Inicialização do Runtime / Editor:
Se o desenvolvedor configurar manualmente um valor de RSTS_THREADS maior do que a quantidade de cores físicos detectados pelo sistema, a CLI/Linter do rsts deve obrigatoriamente exibir um alerta em cor AMARELA no terminal:
"[Warning] RSTS_THREADS (X) excede os cores físicos disponíveis (Y). Isso causará degradação de performance devido a Context Switching excessivo."
​DIRETRIZES DE CÁLCULO PARA A DOCUMENTAÇÃO
​Para guiar o desenvolvedor no ajuste fino do servidor, a documentação oficial deve apresentar o seguinte direcionamento analítico para a configuração de threads:
​A. Cenário Padrão (Aplicações Web / APIs Gerais):
A configuração ideal deve respeitar rigorosamente a arquitetura do processador:
Fórmula: RSTS_THREADS = Número de Cores Lógicos da CPU
Justificativa: Evita o custo computacional de pausar e retomar threads físicas (Context Switching), maximizando a vazão do escalonador assíncrono.
​B. Cenário Excepcional (Aplicações com Bloqueio de CPU Pesado):
Caso o projeto execute processamento matemático bruto ou criptografia pesada de forma síncrona fora do ecossistema assíncrono, a recomendação é isolar essas rotinas e reduzir o RSTS_THREADS para manter cores livres para o Sistema Operacional não engasgar.
​EXEMPLO PRÁTICO NO CÓDIGO (MÉTODOS ACQUIRE E TRYACQUIRE)
​Exemplo de controle de fluxo de um lote de tarefas usando travas coletivas bloqueantes e de escape rápido:
​import { spawn, Semaphore } from "rsts:tasks";
​async function processarDownloads() {
// Configura um gargalo de segurança de no máximo 2 downloads concorrentes
const travaDownload = Semaphore(2);
​// Tarefa A (Ocupa a Vaga 1)
spawn(async () => {
let permissaoA = await travaDownload.acquire();
// Executa download pesado 1...
// Vaga 1 liberada automaticamente no fechamento do bloco
});
​// Tarefa B (Ocupa a Vaga 2)
spawn(async () => {
let permissaoB = await travaDownload.acquire();
// Executa download pesado 2...
// Vaga 2 liberada automaticamente no fechamento do bloco
});
​// Tarefa C (Tenta entrar, mas fica aguardando no await)
spawn(async () => {
let permissaoC = await travaDownload.acquire(); // Espera na fila
// Só executa quando a Tarefa A ou B terminar
});
​// Tarefa D (Ação não-bloqueante com tryAcquire)
spawn(async () => {
let tentativa = travaDownload.tryAcquire(); // Sem await
​if (tentativa === false) {
console.log("Servidor lotado. Download descartado para evitar sobrecarga.");
} else {
// Entra direto caso alguma vaga tenha acabado de liberar
console.log("Download extra iniciado.");
// Liberação automática aqui
}
});
}

PLANO DE IMPLEMENTAÇÃO: COORDENAÇÃO E CICLO DE VIDA (FASE 6)
​Este documento estabelece a especificação técnica para a Fase 6 da linguagem rsts, introduzindo o gerenciamento do ciclo de vida de tarefas através de JoinHandle, canais de comunicação unidirecionais (Channels) e multiplexação de eventos assíncronos via select.
​CANAIS DE COMUNICAÇÃO (channel)
​Para permitir que tarefas paralelas se comuniquem enviando mensagens em vez de compartilhar posições de memória, o módulo rsts:tasks expõe a factory function channel<T>().
​A função retorna uma tupla imutável com duas pontas de um cano lógico:
const [tx, rx] = channel<string>();
​A. tx (Transmitter - Emissor)
Responsável por injetar dados no canal.
​.send(valor): Método assíncrono (bloqueante) que insere o dado na fila.
​.trySend(valor): Variante não-bloqueante. Retorna false se o buffer estiver cheio.
​B. rx (Receiver - Receptor)
Responsável por extrair dados do canal.
​.recv(): Método assíncrono que aguarda e remove o dado mais antigo da fila.
​.tryRecv(): Variante não-bloqueante. Retorna false se a fila estiver vazia no instante da chamada.
​.close(): Encerra o canal, impedindo novos envios.
​RETORNO DE TAREFAS (JoinHandle)
​O comando spawn() deixa de ser puramente "dispara e esquece" e passa a retornar uma estrutura de controle do tipo JoinHandle<T>, onde T é o tipo retornado pela função interna da tarefa.
​Métodos expostos pelo JoinHandle:
​.join(): Aguarda de forma assíncrona o encerramento da tarefa e extrai o seu valor de retorno final.
​.abort(): Interrompe e cancela imediatamente a execução da tarefa paralela em andamento.
​MULTIPLEXAÇÃO DE EVENTOS (select)
​A função select() monitora simultaneamente múltiplos blocos operacionais assíncronos passados através de um objeto com chaves customizadas pelo desenvolvedor.
​Dinâmica de Funcionamento:
​A operação assíncrona que resolver PRIMEIRO ganha a corrida.
​O select() encerra e cancela imediatamente todas as outras operações perdedoras daquele bloco.
​Retorna um objeto contendo apenas a chave da operação vencedora com o seu respectivo valor preenchido.
​EXEMPLO REAL: PROCESSAMENTO DE PAGAMENTO COM TIMEOUT
​Cenário prático de uma API que dispara a cobrança em um gateway de cartão e desiste caso o banco demore mais de 3 segundos para responder:
​import { spawn, select, sleepTask, channel } from "rsts:tasks";
​async function processarPedido() {
const [tx, rx] = channel<string>();
​// O spawn inicia o processamento e devolve o JoinHandle
const gatewayPagamento = spawn(async () => {
// ... Código interno simulando comunicação com a API do banco ...
await sleepTask(1500);
​// Envia o comprovante de sucesso pelo transmissor
await tx.send("PAGAMENTO_APROVADO");
​return "Transação ID #98231";
});
​// O select cria uma corrida entre o receptor do canal e o timeout
const resultado = await select({
comprovante: rx.recv(),
timeout: sleepTask(3000) // Limite de 3 segundos
});
​// Avaliação da corrida assíncrona
if (resultado.timeout) {
console.log("Erro: O banco demorou demais. Cancelando operação.");
await gatewayPagamento.abort(); // Cancela a tarefa para liberar memória
} else {
console.log(Status do Gateway: ${resultado.comprovante});
​// Captura de forma segura o ID da transação retornado pelo spawn
const logBanco = await gatewayPagamento.join();
console.log(Salvo no log do sistema: ${logBanco});
}
}
