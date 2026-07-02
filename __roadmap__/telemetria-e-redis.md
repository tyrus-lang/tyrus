================================================================================
          PLANO DE IMPLEMENTAÇÃO DE TELEMETRIA E REDIS - ECOSSISTEMA RSTS
================================================================================

--------------------------------------------------------------------------------
1. MONITORAMENTO E MÉTRICAS ISOLADAS AUTOMÁTICAS (`rsts:telemetry`)
--------------------------------------------------------------------------------

OBJETIVO:
Coletar dados de performance em tempo real (consumo de RAM, CPU, tempo de execução 
de queries do rsts:sqlite e latência de rotas do rsts:http) diretamente pela 
Runtime em Rust, expondo esses dados de forma segura para raspagem (scraping) 
do Prometheus/Grafana sem degradar o Event Loop da aplicação.

COMO IMPLEMENTAR USANDO O RUST PRONTO:
1. Envelopar as crates de alta performance de instrumentação do Rust: `tracing` 
   para logs estruturados e `metrics-exporter-prometheus` para a geração dos dados.
2. O servidor HTTP (`axum`) injeta automaticamente uma camada (Middleware) oculta 
   que cronometra cada requisição entrante.
3. Segurança Estrita da Rota: A rota `/metrics` é protegida nativamente pelo Rust 
   através de duas camadas configuradas no `rsts.json`:
   - Camada 1: Restrição de Rede (o Rust rejeita requisições que não venham de 
     IPs locais/Loopback como 127.0.0.1).
   - Camada 2: Validação de Token de Infraestrutura (exigência de chave estática).

EXEMPLO DE CONFIGURAÇÃO (rsts.json):
{
  "name": "sisged-api",
  "telemetry": {
    "enabled": true,
    "port": 9090,
    "token": "token_secreto_da_infra_2026"
  }
}

// FORMATO DE SAÍDA DA ROTA (Acessada externamente apenas com o Token):
// $ curl http://localhost:9090/metrics -H "X-RSTS-METRICS-TOKEN: token_secreto_da_infra_2026"
// # HELP rsts_http_requests_total Contador total de requisições HTTP recebidas
// rsts_http_requests_total{method="GET",status="200"} 1543
// # HELP rsts_sqlite_query_duration_seconds Tempo gasto nas queries do banco
// rsts_sqlite_query_duration_seconds{query="SELECT * FROM pacientes"} 0.0012


--------------------------------------------------------------------------------
2. CLIENTE E MENSAGERIA REDIS DE ALTA VELOCIDADE (`rsts:redis`)
--------------------------------------------------------------------------------

OBJETIVO:
Prover integração nativa com o ecossistema Redis para armazenamento em cache de 
altíssima velocidade, controle de sessões voláteis e mensageria baseada em eventos 
(PubSub) distribuídos entre múltiplos servidores, sem necessidade de drivers externos.

COMO IMPLEMENTAR USANDO O RUST PRONTO:
1. Envelopar a crate `redis` do Rust (com suporte a conexões assíncronas multiplexadas 
   em cima do `tokio` e gerenciamento de pool via `deadpool-redis`).
2. O rsts expõe métodos limpos para operações de chave/valor base (Chaves com tempo 
   de expiração - TTL) e métodos assíncronos de escuta e disparo de tópicos (PubSub).
3. Toda a serialização de dados de objetos rsts enviados para o Redis é gerenciada 
   em Rust na velocidade do código compilado.

EXEMPLO DE USO NO CÓDIGO (main.rsts):
import { rstsRedis } from "rsts:redis";

// Conecta ao servidor Redis utilizando a string de conexão segura
const cache = await rstsRedis.connect("redis://127.0.0.1:6379");

// 1. Operações básicas de Cache com Tempo de Expiração (TTL de 1 hora)
await cache.set("sessão:token:9921", { usuarioId: 45, cargo: "Enfermeiro" }, { expireIn: 3600 });
const dadosSessao = await cache.get("sessão:token:9921");

// 2. Arquitetura de Eventos Distribuídos (PubSub Nativo via Redis)
// Ideal para sincronizar o SisGeD e o PDV Master caso rodem em servidores separados
await cache.subscribe("pdv:venda_concluida", (mensagem) => {
    console.log(`Nova venda registrada no caixa ${mensagem.caixaId}. Atualizando estoque...`);
});

// Em outra rota ou arquivo, disparando o evento para a rede
await cache.publish("pdv:venda_concluida", { caixaId: 2, total: 350.00 });
