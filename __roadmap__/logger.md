PLANO DE IMPLEMENTACAO COMPLETO: MOTOR DE LOGGING ESTRUTURADO (LOGGER) NO RSTS

Este documento consolida a especificacao tecnica, arquitetura de baixo nivel e integracoes do sistema de log nativo do rsts. O objetivo e fornecer um ecossistema de observabilidade de alta performance alimentado por Rust, totalmente declarativo via rsts.json e com suporte a scripts de infraestrutura autonoma via extensao .rsts.

---

1. ARQUITETURA DE BAIXO NIVEL E MOTOR EM RUST

O logger do rsts opera diretamente no core nativo em Rust para garantir escrita assincrona de I/O sem bloquear o fluxo principal da aplicacao.

- Motor de Captura: Baseado na crate 'tracing' e 'tracing-subscriber' para gerenciamento de escopo e filtragem de logs em nivel de CPU.
- Interceptacao HTTP Automatica: Uso do 'TraceLayer' (da crate 'tower-http') acoplado ao motor de rede do rsts. Ele grava sozinho o metodo, URI, status HTTP e latencia em milissegundos de todas as requisicoes.
- Captura de Erros Fatais: Registro automatico de panicos do sistema atraves de um hook customizado 'std::panic::set_hook'.
- Serializacao: Feita via 'serde_json' diretamente para o formato NDJSON (Newline Delimited JSON).

---

2. NIVEIS DE LOG (LOG LEVELS)

O sistema expoes 6 niveis estruturados de severidade. Configurar um nivel define um ponto de corte inclusivo (o nivel escolhido e todos os superiores sao processados; os inferiores sao descartados na CPU).

- fatal (60): Falha critica que derruba a aplicacao.
- error (50): Erro operacional que nao interrompe o app.
- warn (40): Comportamento inesperado que requer atencao.
- info (30): Mensagens informativas do ciclo de vida normal (Padrao).
- debug (20): Dados detalhado para diagnostico em desenvolvimento.
- trace (10): Rastreamento passo a passo absoluto do sistema.

---

3. COMPORTAMENTO DE SAIDA: TELA VS ARQUIVO

O comportamento visual muda dinamicamente com base no destino do log:

- Saida em Tela (stdout/stderr): Quando o rsts detecta um terminal interativo (TTY), o log e formatado de forma amigavel para humanos (estilo pretty), com cores e indentacao.
- Saida em Arquivo: Quando gravado em disco, o log e forcado como uma linha unica de JSON puro (NDJSON), ideal para ferramentas de indexacao (Datadog, Grafana Loki, AWS CloudWatch).

---

4. CONFIGURACAO CENTRALIZADA (RSTS.JSON)

Abaixo esta a estrutura exata do bloco 'logger' dentro do rsts.json, vindo desativado por padrao no boilerplate do projeto:

{
  "compilerOptions": {},
  "envSealed": true,
  "logger": {
    "active": true,
    "level": "info",
    "format": "json",
    "redact": [
      {
        "context": "user",
        "props": ["token", "password"]
      }
    ],
    "file": {
      "active": true,
      "path": "./logs/app.log.json",
      "rotate": {
        "maxSize": "10MB",
        "maxFiles": 5,
        "onRotate": {
          "active": true,
          "path": "./src/hooks/on-rotate.rsts"
        }
      }
    }
  }
}

Mecanica do Smart Redact (Redacao por Contexto):
O motor em Rust inspeciona recursivamente o objeto enviado ao log. Se a palavra chave definida em 'context' (ex: "user") for encontrada em qualquer escopo (rota, nome do modelo, chaves internas de req/res), o filtro limpa automaticamente todas as propriedades listadas em 'props' (ex: "token" e "password"), substituindo seus valores por "[REDACTED]" em todas as profundidades do JSON.

Mecanica de Rotacao Nativa:
Quando o arquivo ativo definido em 'file.path' atinge o 'maxSize', o Rust fecha o arquivo, renomeia adicionando um index incremental (ex: app.log.1.json) e abre um novo arquivo limpo. O 'maxFiles' limita a quantidade de arquivos historicos guardados para impedir o esgotamento do disco.

---

5. GANCHO DE AUTOMACAO (ON-ROTATE.RSTS)

Se 'onRotate.active' for verdadeiro, o interpretador nativo do rsts executa o script configurado imediatamente apos a rotacao fechar o arquivo historico. O script roda dentro do mesmo processo em Rust de forma assincrona e recebe o objeto global 'rotatedFile' com os metadados do arquivo gerado.

O exemplo abaixo demonstra o envio do arquivo JSON de log bruto diretamente para um Bucket de Logs da AWS S3 utilizando as credenciais permanentes validadas nativamente por Validator Decorations no rsts, seguido da auto-limpeza do disco em caso de sucesso (PUT 200 OK).

Codigo do Arquivo: ./src/hooks/on-rotate.rsts

import { fs } from "rsts:fs";
import { S3 } from "rsts:aws";

const { 
    AWS_ACCESS_KEY_ID, 
    AWS_SECRET_ACCESS_KEY, 
    AWS_REGION, 
    AWS_LOG_BUCKET_NAME 
} = process.env;

async function main() {
    try {
        const s3 = new S3({
            accessKeyId: AWS_ACCESS_KEY_ID,
            secretAccessKey: AWS_SECRET_ACCESS_KEY,
            region: AWS_REGION
        });

        // Le o arquivo de log JSON rotacionado em texto puro
        const logText = await fs.readTextFile(rotatedFile.path);

        // Upload com geracao de Signature V4 automatica pelo core em Rust
        const success = await s3.putObject({
            bucket: AWS_LOG_BUCKET_NAME,
            key: raw-logs/${rotatedFile.name},
            body: logText,
            contentType: "application/x-ndjson"
        });

        // Se a ingestao na AWS deu certo, limpa o arquivo do disco local imediatamente
        if (success) {
            await fs.remove(rotatedFile.path);
        } else {
            System.err("AWS Log Bucket ingestion failed.");
        }

    } catch (error) {
        System.err(Log transmission failure: ${error.message});
    }
}

---

6. SINTAXE DE CONSUMO NA APLICACAO (EXEMPLOS EM INGLES)

O desenvolvedor importa obrigatoriamente o utilitario do modulo rsts:utils para interagir manualmente com o motor de logs de dentro da sua API.

import { logger } from "rsts:utils";

// Exemplo 1: Log de texto simples
logger.info("Application context initialized successfully");

// Exemplo 2: Log estruturado com metadados para analise
logger.warn({ 
    userId: "usr_7712", 
    cartValue: 450.00 
}, "Checkout session retried by user");

// Exemplo 3: Captura manual de erros com passagem de contexto
try {
    executeFinancialTransaction();
} catch (error) {
    logger.error({ error, gateway: "stripe" }, "Payment processing failed");
}
