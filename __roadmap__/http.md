================================================================================
       REVISÃO E INTEGRAÇÃO DE RECURSOS WEB E CACHE - ECOSSISTEMA RSTS
================================================================================

--------------------------------------------------------------------------------
1. GATEWAY DE CACHE DE ROTAS AUTOMÁTICO (`rsts:http` + Cache)
--------------------------------------------------------------------------------

OBJETIVO:
Otimizar a performance de rotas que realizam consultas pesadas ou repetitivas ao 
banco de dados (como listagens de produtos ou medicamentos). O próprio motor em 
Rust intercepta a requisição e devolve a resposta direto da memória RAM, sem 
executar o código rsts e sem tocar no banco de dados durante o tempo estipulado.

COMO IMPLEMENTAR USANDO O RUST PRONTO:
1. Integrar diretamente com o pool do `rsts:redis` se configurado.
2. O servidor Axum verifica a existência da configuração de tempo de cache na rota. 
   Se o dado estiver no cache do Moka/Redis, a resposta HTTP é devolvida no ato.
3. Se o cache expirou, o Rust processa o código rsts normalmente, captura a 
   resposta final e atualiza o cache de forma invisível em background.

EXEMPLO DE USO NO CÓDIGO (main.rsts):
import { rstsHttp } from "rsts:http";

const app = rstsHttp.createServer();

// O Axum gerencia este cache na memória RAM do Rust de forma ultra-veloz
app.get("/api/produtos/lista", { cacheInRam: "5m" }, async (req, res) => {
    // Este bloco de código pesado só será executado 1 vez a cada 5 minutos
    const produtos = await db.produtos.findMany(); 
    res.json(produtos);
});


--------------------------------------------------------------------------------
2. COMPONENTES AVANÇADOS DE CLIENTE E PROTEÇÃO (`rsts:http`)
--------------------------------------------------------------------------------

OBJETIVO:
Consolidar o módulo rsts:http como o ambiente definitivo para operações web. 
Integrar um cliente de requisições HTTP externo de alta velocidade e um sistema 
nativo de limitação de taxa (Rate Limit) configurável de forma global e por rota.

COMO IMPLEMENTAR USANDO O RUST PRONTO:
1. Submódulo `fetch` (Cliente HTTP): Envelopar a crate `reqwest` do Rust. Toda 
   chamada externa utiliza pooling de conexões TCP nativo e suporte a compressão 
   (gzip/brotli) gerenciados pelo Tokio, operando de forma assíncrona isolada.
2. Submódulo `rateLimit` (Proteção de Rotas): Envelopar a crate `axum-rate-limit` 
   ou `tower-governor` usando o algoritmo de balde de fichas (Token Bucket). 
   O Rust gerencia os limites por IP em RAM e barra abusos (Status 429) antes do 
   código rsts gastar processamento.

EXEMPLO DE CONFIGURAÇÃO GLOBAL (rsts.json):
{
  "name": "pdv-master-api",
  "http": {
    "rateLimit": {
      "enabled": true,
      "requestsPerMinute": 60,
      "trustedProxies": ["127.0.0.1"]
    }
  }
}

EXEMPLO DE USO NO CÓDIGO (main.rsts):
import { rstsHttp, fetch } from "rsts:http";

const app = rstsHttp.createServer();

// 1. Uso do Fetch Nativo (Baseado no Reqwest do Rust)
app.get("/api/cep/:codigo", async (req, res) => {
    const resposta = await fetch.get(`https://api.viacep.com.br/ws/${req.params.codigo}/json`);
    res.json(resposta.json());
});

// 2. Customização do Rate Limit por Rota Específica
// Substitui a configuração global do rsts.json apenas para esta rota crítica de login
app.post("/api/auth/login", { requestsPerMinute: 5 }, async (req, res) => {
    // Código de autenticação protegido contra ataques de força bruta
});

// 3. Desativação Completa do Rate Limit para Rotas de Webhook Externos
app.post("/api/webhooks/pix", { rateLimit: false }, async (req, res) => {
    // Rota livre para receber notificações massivas do banco parceiro
});
