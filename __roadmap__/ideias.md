--------------------------------------------------------------------------------
1. EXPANSÕES DE PRODUTIVIDADE E FINANÇAS (`rsts:utils`)
--------------------------------------------------------------------------------

OBJETIVO:
Expandir o canivete suíço de utilitários nativos para cobrir manipulação de formatos 
de configuração modernos, precisão matemática bancária e geração de dados visuais, 
sem a necessidade de inflar o projeto com mini-bibliotecas do npm.

COMO IMPLEMENTAR USANDO O RUST PRONTO:
1. Submódulo `yaml` e `toml`: Envelopar as de crates de alta performance `serde_yaml` 
   e `toml`. O motor em Rust lê arquivos estruturados de texto nesses formatos 
   e faz o mapeamento estático direto para objetos nativos no ambiente do rsts.
2. Submódulo `currency`: Resolver o erro histórico do ecossistema JavaScript 
   de imprecisão em ponto flutuante (ex: 0.1 + 0.2). O Rust intercepta os valores 
   e processa toda a matemática financeira utilizando a crate `rust_decimal` 
   (base 10 exata), devolvendo strings formatadas no padrão internacional escolhido.
3. Submódulo `qrcode`: Envelopar a crate `qrcode` do Rust. Ela calcula a matriz 
   de dados em microssegundos e retorna o resultado diretamente em uma string 
   contendo uma tag SVG limpa e pronta para ser renderizada pela web ou front-end.

EXEMPLO DE USO NO CÓDIGO (main.rsts):
import { yaml, toml, currency, qrcode } from "rsts:utils";

// 1. Leitura de arquivos de configuração sem parsers manuais
const menus = yaml.parseFile("./menu.yaml");
const credenciais = toml.parseFile("./config.toml");

// 2. Precisão matemática e formatação financeira livre de bugs de float
// O Rust garante que os cálculos decimais sejam 100% exatos por baixo dos panos
const exibicaoPreco = currency.format(1550.50, "BRL"); // "R$ 1.550,50"
const valorLiquido = currency.subtract(0.3, 0.1); // Retorna exatamente 0.2

// 3. Geração instantânea de QR Code (Perfeito para PIX e Autenticações)
const qrcodeSvg = qrcode.toSvg("00020101021226870014br.gov.bcb.pix...", { size: 200 });


--------------------------------------------------------------------------------
2. MANIPULADOR UNIVERSAL DE ARQUIVOS COMPACTOS (`rsts:archive`)
--------------------------------------------------------------------------------

OBJETIVO:
Prover uma API unificada, limpa e de alto impacto para criação e extração de 
arquivos compactados em múltiplos formatos (zip, tar.gz, rar, etc.), eliminando 
gargalos de processamento assíncrono em JavaScript na manipulação de grandes lotes.

COMO IMPLEMENTAR USANDO O RUST PRONTO:
1. O módulo `rsts:archive` atuará como uma fachada única (Facade), unificando a 
   operação de múltiplas crates do Rust especializadas no background: crate `zip` 
   para arquivos .zip, crates `tar` e `flate2` para compressões .tar.gz, entre outras.
2. O Rust assume todo o gargalo de uso intensivo de CPU necessário para compactar, 
   indexar e ler cabeçalhos binários de arquivos em disco, retornando o controle 
   para a execução do script rsts de forma assíncrona imediata via Tokio.
3. Nomenclatura limpa de métodos industriais: `pack` para empacotar e `unpack` 
   para extrair estruturas.

EXEMPLO DE USO NO CÓDIGO (main.rsts):
import { archive } from "rsts:archive";

// 1. Empacotamento em múltiplos formatos com uma única chamada expressiva
// O Rust identifica a extensão desejada e aciona a crate correta internamente
await archive.pack("./pasta_documentos", "./dist/backup_plantao.zip");
await archive.pack("./arquivos_sistema", "./dist/distribuicao.tar.gz");

// 2. Desempacotamento e extração de arquivos recebidos por uploads
await archive.unpack("./anexos_enfermagem.zip", "./pasta_destino");

--------------------------------------------------------------------------------
1. UTILITÁRIOS DE USO GERAL NATIVOS (`rsts:utils`)
--------------------------------------------------------------------------------

OBJETIVO:
Acabar com a dependência de pequenos pacotes externos (como slugify, crypto-js ou 
funções manuais de máscara) no dia a dia do desenvolvedor. Centralizar funções 
críticas de transformação de texto, geração de hashes rápidos e aplicação de 
máscaras visuais em um único módulo nativo de alto desempenho.

COMO IMPLEMENTAR USANDO O RUST PRONTO:
1. O motor em Rust intercepta as chamadas dos submódulos do `rsts:utils` e processa 
   as operações diretamente em código nativo, garantindo alocação de memória limpa.
2. Submódulo `slug`: Implementar via Rust a remoção de caracteres especiais, 
   substituição de acentuações por equivalentes ASCII e conversão para caixa baixa, 
   gerando caminhos de URL limpos.
3. Submódulo `mask`: Desenvolver um iterador performático em Rust que percorre a 
   string bruta e substitui os marcadores de padrão (ex: '#') pelos caracteres 
   enviados, sem alocações redundantes na Heap.
4. Submódulo `hash`: Envelopar o algoritmo de criptografia rápida da crate `md5` 
   ou `sha2` do Rust para gerar hashes de string de forma instantânea em memória.

EXEMPLO DE USO NO CÓDIGO (main.rsts):
import { slug, mask, hash } from "rsts:utils";

// 1. Criação de slugs perfeita para geração de caminhos e rotas amigáveis
const urlAmigavel = slug.create("Relatório de Atividades Desenvolvidas!"); 
// Resultado: "relatorio-de-atividades-desenvolvidas"

// 2. Aplicação de máscaras visuais instantâneas para formatação de dados
const cpfMascarado = mask.apply("12345678901", "###.###.###-##");
// Resultado: "123.456.789-01"

const telefoneMascarado = mask.apply("21999999999", "(##) #####-####");
// Resultado: "(21) 99999-9999"

// 3. Geração de checagem ou hash de string rápido e direto
const tokenMd5 = hash.md5("minha-senha-secreta");


--------------------------------------------------------------------------------
2. LEITOR DE ARQUIVOS ESTRUTURADOS INTEGRADO (`rsts:fs`)
--------------------------------------------------------------------------------

OBJETIVO:
Facilitar a importação e o processamento de dados tabulares (como planilhas e 
listas de importação) diretamente para o ecossistema rsts, sem exigir bibliotecas 
pesadas de terceiros que causam vazamento de memória e lentidão em lote.

COMO IMPLEMENTAR USANDO O RUST PRONTO:
1. Envelopar as crates de alta performance e baixo consumo de recursos do Rust: 
   `calamine` (leitor de arquivos Excel nativo do Rust) e `csv` (leitor estruturado).
2. O Rust assume o processamento de CPU pesado de ler o arquivo em disco, interpretar 
   o formato binário das planilhas ou delimitadores e converter as linhas direto 
   em um Array de objetos JSON/estruturas nativas do rsts.

EXEMPLO DE USO NO CÓDIGO (main.rsts):
import { fs } from "rsts:fs";

// Lê uma planilha .xlsx por completo e retorna os dados mapeados em objetos
const dadosPlanilha = await fs.readExcel("./relatorio_plantao.xlsx", { sheet: "Planilha1" });

dadosPlanilha.forEach((linha) => {
    console.log(`Profissional: ${linha.nome} - Horas: ${linha.horas}`);
});

// Suporte também para processamento rápido de arquivos CSV delimitados
const dadosClientes = await fs.readCsv("./clientes.csv", { delimiter: ";" });


--------------------------------------------------------------------------------
3. FORMATADOR DE DATAS E FUSOS HORÁRIOS SEM SOBRECARGA (`rsts:time`)
--------------------------------------------------------------------------------

OBJETIVO:
Substituir o objeto Date nativo do motor com uma API simples, expressiva e imune 
a falhas clássicas de fusos horários, eliminando dependências como moment ou dayjs.

COMO IMPLEMENTAR USANDO O RUST PRONTO:
1. Envelopar a crate de manipulação cronológica padrão do Rust: `chrono` (e o suporte 
   a fusos horários `chrono-tz`).
2. O Rust realiza toda a matemática de tempo e parsing de strings de formato, 
   devolvendo o resultado imutável e estruturado para o ambiente rsts.

EXEMPLO DE USO NO CÓDIGO (main.rsts):
import { time } from "rsts:time";

// Captura do momento atual do sistema
const agora = time.now();

// Formatação legível e direta usando o padrão brasileiro
console.log(agora.format("DD/MM/YYYY às HH:mm")); // Ex: "29/06/2026 às 22:30"

// Manipulação matemática simples de períodos temporais
const vencimentoFatura = agora.add(15, "days");
const dataPassada = agora.subtract(2, "months");

if (agora.isAfter(vencimentoFatura)) {
    console.log("Período de vigência expirado.");
}


--------------------------------------------------------------------------------
4. GERADOR E VALIDADOR DE IDENTIFICADORES ÚNICOS (`rsts:id`)
--------------------------------------------------------------------------------

OBJETIVO:
Suportar a criação de identificadores únicos universais (não sequenciais) para 
entidades de banco de dados e sessões, sem forçar downloads de pacotes npm externos.

COMO IMPLEMENTAR USANDO O RUST PRONTO:
1. Envelopar a crate `uuid` (focada em algoritmos universais v4/v7) e implementar 
   o algoritmo rápido de CUID (Collision-resistant Unique Identifiers) nativamente em Rust.
2. Fornecer funções de validação sintática direta em código compilado no Rust.

EXEMPLO DE USO NO CÓDIGO (main.rsts):
import { id } from "rsts:id";

// Geração de UUID v4 ou CUID estável (perfeito para chaves primárias e URLs)
const novoIdSessao = id.uuid(); // Ex: "4f7b4c80-bd70-4d40-9852-c322bb197a9d"
const tokenWebSeguro = id.cuid();

// Validação instantânea de string recebida por requisições HTTP
if (id.validate(req.params.id)) {
    // ID é estruturalmente válido, prossegue com segurança
}

--------------------------------------------------------------------------------
1. MOTOR DE BANCO DE DADOS LOCAL NATIVO (`rsts:sqlite`)
--------------------------------------------------------------------------------

OBJETIVO:
Fornecer um banco de dados relacional embarcado e de configuração zero para o 
ecossistema rsts, eliminando a necessidade de drivers externos ou instalações 
complexas para aplicações locais, ferramentas de CLI e armazenamento em cache.

COMO IMPLEMENTAR USANDO O RUST PRONTO:
1. Envelopar (criar bindings para) a crate `rusqlite` ou usar o driver SQLite 
   da crate `sqlx` operando em modo offline/runtime.
2. O compilador rsts expõe uma API limpa no escopo global para manipulação de 
   dados, enquanto o Rust gerencia os ponteiros de conexão, controle de concorrência 
   de leitura/escrita e a persistência no arquivo em disco de forma nativa.

EXEMPLO DE USO NO CÓDIGO (main.rsts):
import { sqlite } from "rsts:sqlite";

// Inicializa ou abre o banco de dados em um único arquivo local
const db = sqlite.open("./dados.db");

// Executa comandos SQL diretamente com parâmetros protegidos contra injeção
db.execute(
    "CREATE TABLE IF NOT EXISTS configuracoes (chave TEXT PRIMARY KEY, valor TEXT)"
);
db.execute("INSERT OR REPLACE INTO configuracoes (chave, valor) VALUES (?, ?)", [
    "tema", 
    "dark"
]);

const config = db.queryOne("SELECT valor FROM configuracoes WHERE chave = ?", ["tema"]);
console.log(`Configuração recuperada: ${config.valor}`);


--------------------------------------------------------------------------------
2. AGENDADOR DE TAREFAS PERSISTENTE E RESILIENTE (`rsts:cron`)
--------------------------------------------------------------------------------

OBJETIVO:
Disponibilizar um sistema de agendamento de tarefas de background em tempo real, 
capaz de sobreviver a reinicializações do servidor ou quedas na aplicação, sem 
depender de filas em JavaScript que vazam memória.

COMO IMPLEMENTAR USANDO O RUST PRONTO:
1. Envelopar a crate `tokio-cron-scheduler` para o disparo preciso dos eventos.
2. Integrar esse agendador com o módulo `rsts:sqlite` criado no tópico anterior. 
   O Rust usará o banco SQLite interno em background para salvar o estado de cada 
   Job (se foi executado, se falhou ou se está pendente).
3. Ao iniciar, a Runtime do rsts lê o SQLite através do Rust, verifica se alguma 
   tarefa cronometrada deveria ter rodado enquanto o servidor estava offline e 
   faz o disparo imediato de recuperação (Missfire Handling).

EXEMPLO DE USO NO CÓDIGO (main.rsts):
import { cron } from "rsts:cron";

// O rsts registra o Job e o persiste de forma invisível no SQLite local
cron.schedule({
    name: "limpeza-logs-semanal",
    expression: "0 0 23 * * FRI", // Toda sexta-feira às 23h
    persistent: true // Se o servidor cair, o Rust sabe que precisa rodar este job ao subir
}, async () => {
    console.log("Executando faxina na tabela de logs...");
});


--------------------------------------------------------------------------------
3. SERVIDOR HTTP DE ALTA PERFORMANCE NATIVO (`rsts:http`)
--------------------------------------------------------------------------------

OBJETIVO:
Entregar um servidor web capaz de processar centenas de milhares de requisições 
por segundo com segurança estrita por Sandbox, servindo como o motor principal 
para APIs REST e aplicações web no rsts.

COMO IMPLEMENTAR USANDO O RUST PRONTO:
1. Utilizar a crate `axum` como framework HTTP por baixo dos panos, rodando em 
   cima do motor assíncrono da crate `tokio` e do servidor `hyper`.
2. O código rsts expõe métodos amigáveis para definição de rotas (`app.get`, 
   `app.post`), mas as requisições TCP brutas são interceptadas, tratadas e 
   roteadas em código de máquina nativo pelo Axum no Rust.
3. Integração total com o mecanismo de Sandbox: o Axum valida as permissões do 
   `rsts.json` e o contexto da Call Stack antes de permitir que uma rota passe 
   dados para uma biblioteca de terceiro.

EXEMPLO DE USO NO CÓDIGO (main.rsts):
import { rstsHttp } from "rsts:http";

const app = rstsHttp.createServer();

app.get("/api/status", (req, res) => {
    res.json({ online: true, runtime: "rsts" });
});

// O Axum do Rust assume o controle da porta 8080 com gerenciamento assíncrono total
app.listen(8080, () => {
    console.log("Servidor rsts HTTP iniciado com sucesso na porta 8080");
});


--------------------------------------------------------------------------------
4. CONEXÕES BIDIRECIONAIS MASSIVAS (`rsts:ws` - WEBSOCKETS)
--------------------------------------------------------------------------------

OBJETIVO:
Prover conexões persistentes de tempo real de altíssima escala (para chats, 
dashboards ao vivo ou atualizações de estoque instantâneas) com baixo consumo 
de memória RAM por conexão aberta.

COMO IMPLEMENTAR USANDO O RUST PRONTO:
1. Envelopar o suporte a WebSockets nativo da própria crate `axum` (através do 
   módulo `axum::extract::ws`) integrado à crate `tokio-tungstenite`.
2. O Rust lida com toda a infraestrutura complexa: gerencia o Handshake HTTP 
   para upgrade de protocolo, controla de forma automática o fluxo de Ping/Pong 
   (para fechar conexões mortas) e armazena os clientes em canais (`tokio::sync::broadcast`).
3. O rsts expõe apenas os listeners de eventos simples no código, deixando o 
   trabalho pesado de gerenciar o estado e fazer transmissões em massa com o Rust.

EXEMPLO DE USO NO CÓDIGO (main.rsts):
import { ws } from "rsts:ws";

// Vincula o servidor de WebSocket ao ecossistema HTTP nativo do rsts
ws.on("connection", (socket) => {
    console.log("Novo cliente conectado via WebSocket!");

    socket.on("mensagem", (dados) => {
        // Envia uma atualização para todos os clientes conectados (Broadcast)
        // Isso roda através de canais de transmissão ultra-rápidos do Rust em RAM
        ws.broadcast("estoque_atualizado", { item: dados.id, qtd: dados.novaQtd });
    });

    socket.on("close", () => {
        console.log("Cliente desconectado.");
    });
});

--------------------------------------------------------------------------------
1. ZERO-COST ORM NATIVO (TIPAGEM DIRETA DO BANCO DE DADOS EM TEMPO DE BUILD)
--------------------------------------------------------------------------------

OBJETIVO:
Eliminar a necessidade de ORMs externos pesados e lentos (como Prisma ou TypeORM). 
O próprio compilador rsts se conecta ao banco de dados durante a etapa de build/LSP 
para extrair os metadados das tabelas e injetar tipos estritos e estáticos direto 
no ambiente global de desenvolvimento.

ARQUITETURA NA RUNTIME (RUST):
1. O compilador lê a chave de conexão com o banco de dados contida no `rsts.json`.
2. Durante o processo de compilação ou análise do LSP, o motor em Rust utiliza as 
   crates `sqlx` ou `diesel` para inspecionar o esquema de tabelas (Schema) do 
   banco de dados alvo em tempo de desenvolvimento.
3. O compilador gera dinamicamente um arquivo de definição de tipos (`db.d.ts`) 
   dentro do cache interno da biblioteca padrão do rsts.
4. As queries em rsts são traduzidas para consultas SQL nativas e limpas preparadas 
   em Rust, rodando com latência próxima de zero (Zero-Overhead), sem nenhuma 
   camada de tradução JS intermediária em runtime.

EXEMPLO DE CONFIGURAÇÃO (rsts.json):
{
  "name": "sisged-api",
  "database": {
    "provider": "postgres",
    "url": "postgres://leandro:senha@localhost:5432/sisged_db"
  }
}

EXEMPLO DE USO NO CÓDIGO (main.rsts):
import { db } from "rsts:db";

// O compilador sabe exatamente que a tabela 'pacientes' existe e que 'id' é number
// Qualquer tentativa de buscar um campo inexistente gera Erro de Compilação no ato
const novoPaciente = await db.pacientes.create({
    data: {
        nome: "Carlos Alberto",
        registro_enfermagem: "COREN-RJ 123456",
        ativo: true
    }
});

const listaPacientes = await db.pacientes.findMany({
    where: { ativo: true }
});


--------------------------------------------------------------------------------
2. ISOLAMENTO DE THREADS COM MODELO DE ATORES (MULTITHREADING REAL E SEGURO)
--------------------------------------------------------------------------------

OBJETIVO:
Solucionar o gargalo histórico do Event Loop de thread única do ecossistema Node/Bun. 
Permitir que o código rsts despache tarefas pesadas de computação de CPU (como 
geração de relatórios, processamento de arquivos e auditorias) para Threads reais 
do processador de forma isolada e segura, utilizando o Modelo de Atores.

ARQUITETURA NA RUNTIME (RUST):
1. O rsts expõe uma API nativa de gerenciamento de Workers orientada a mensagens.
2. Cada Worker criado dispara uma Thread nativa real do Sistema Operacional gerenciada 
   pela API de concorrência e pelo pool de threads do `tokio` em Rust.
3. Cada Thread Worker roda uma instância isolada do interpretador rsts com sua 
   própria memória e caixa de entrada de mensagens (Inbox/Channel).
4. O isolamento garante segurança de memória total: threads não compartilham estados 
   brutos, comunicando-se estritamente através do envio de mensagens imutáveis.

EXEMPLO DE USO - O WORKER (processador_relatorio.rsts):
import { actor } from "rsts:core";

// Escuta mensagens enviadas pela thread principal
actor.onMessage(async (dadosDoRelatorio) => {
    // Processamento pesado de CPU isolado em uma Thread real do Linux Mint
    let resultado = executarCalculosAuditoriaPesados(dadosDoRelatorio);
    
    // Devolve o resultado processado para a thread principal
    actor.reply(resultado);
});

EXEMPLO DE USO - THREAD PRINCIPAL (main.rsts):
import { rsts } from "rsts:core";

app.post("/relatorios/gerar", async (req, res) => {
    const dados = req.body;

    // Despacha a execução para uma Thread nativa sem travar o servidor HTTP
    const worker = rsts.spawnWorker("./processador_relatorio.rsts");
    
    worker.send(dados);

    worker.onReply((resultadoFinal) => {
        res.json({ status: "sucesso", dados: resultadoFinal });
    });
});


--------------------------------------------------------------------------------
3. TESTES MUTANTES E MOCKS AUTOMÁTICOS DE SANDBOX (`rsts test`)
--------------------------------------------------------------------------------

OBJETIVO:
Revolucionar a experiência de testes criando uma CLI nativa (`rsts test`) que 
elimina totalmente configurações complexas de bibliotecas externas (Vitest/Jest). 
O sistema analisa as permissões do `rsts.json` para criar ambientes isolados e 
executa testes de mutação para garantir a real eficácia da cobertura de código.

ARQUITETURA NA RUNTIME (RUST):
1. O comando `rsts test` ativa um ambiente controlado de testes dentro do compilador.
2. Mocks de Sandbox Automáticos: Se o compilador identifica que o código de teste 
   tenta consumir uma biblioteca de terceiro configurada com `allow-net: false` 
   ou `allow-fs-read: false`, a própria runtime intercepta a chamada nativa 
   e injeta uma resposta mockada padrão, impedindo que o teste quebre a segurança.
3. Testes de Mutação Nativos: O compilador rsts altera temporariamente pequenos 
   operadores binários em memória do código fonte (ex: altera um `>` para `>=` ou 
   um `==` para `!=`) e roda os testes novamente. Se os testes continuarem 
   passando após a mutação, o compilador avisa que o teste do usuário está fraco.

EXEMPLO DE USO NO CÓDIGO (usuario.test.rsts):
import { test, expect } from "rsts:test";
import { verificarAcesso } from "./seguranca.rsts";

test("Deve validar o nível de acesso corretamente", () => {
    const temAcesso = verificarAcesso({ cargo: "Enfermeiro-Chefe" });
    expect(temAcesso).toBe(true);
});

// EXECUÇÃO NO TERMINAL:
// $ rsts test
// -> Executando Mocks Automáticos de Sandbox... Ok.
// -> Executando Análise de Testes Mutantes... 
// -> Alerta: Mutação no operador da linha 12 de 'seguranca.rsts' não falhou. 
// -> Melhore as asserções do seu teste!


--------------------------------------------------------------------------------
4. HOT-SWAPPING EM PRODUÇÃO (DEPLOY DE ATUALIZAÇÃO COM ZERO DOWNTIME)
--------------------------------------------------------------------------------

OBJETIVO:
Permitir que sistemas críticos de produção (como PDV Master ou SisGeD) sejam 
atualizados e corrigidos em tempo real no servidor, sem a necessidade de reiniciar 
o processo principal, garantindo 100% de disponibilidade (Zero Downtime) para os 
clientes conectados.

ARQUITETURA NA RUNTIME (RUST):
1. O processo principal do servidor `rsts` roda em Rust gerenciando o socket de rede 
   principal (Porta 80/443) de forma persistente a nível de Sistema Operacional.
2. Quando um novo binário gerado por `rsts build` é enviado para o servidor, a 
   Runtime em Rust aceita o novo arquivo e o carrega em um segmento de memória RAM 
   paralelo (Dynamic Hot Loading).
3. O gerenciador de tráfego interno do Rust (baseado no roteamento de canais do Tokio) 
   começa a direcionar todas as *novas* requisições HTTP entrantes para o novo código.
4. As requisições antigas que ainda estão sendo processadas pelo código anterior 
   são mantidas vivas até terminarem sua execução (Graceful Drain). Quando a última 
   conexão antiga morre, a memória do código anterior é desalocada de forma limpa.

EXEMPLO DE COMANDO NO TERMINAL:
# Compila o projeto gerando uma nova versão do binário otimizado
$ rsts build --release

# Atualiza o servidor em produção de forma invisível para os clientes conectados
$ rsts deploy --hot-swap ./dist/meu-app.bin
-> [rsts] Novo binário detectado. Carregando em memória secundária...
-> [rsts] Roteando novas requisições HTTP para a nova versão.
-> [rsts] Drenando conexões antigas ativas (3 restantes)...
-> [rsts] Hot-Swap concluído com sucesso! Zero pacotes perdidos. No downtime.
\