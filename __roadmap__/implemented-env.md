O Fluxo de Arquitetura do Ecossistema rsts
1. O Arquivo de Configuração do Projeto (rsts.json)
O cérebro que comanda a infraestrutura e os caminhos do projeto.

JSON
{
  "name": "sisged-api",
  "version": "1.0.0",
  "security": {
    "envFile": ".env",
    "libs": {}
  }
}
2. O Arquivo de Ambiente (.env)
O contrato tipado e validado direto nas regras do rsts.

Snippet de código
@type(string, "A variável de ambiente RSTS_ENV é obrigatória")
RSTS_ENV=development

@type(u32, "A porta precisa ser um número positivo")
@min(1024, "Use portas seguras acima de 1024")
@max(49151, "Portas acima de 49151 são efêmeras")
PORT=3000

SECRET=chave=com=multiplos=iguais

3. O Código Fonte (main.rsts)

O código final do usuário, 100% livre de códigos de carregamento como loadEnvFile. Apenas consumo puro e tipado.

TypeScript
// main.rsts
const ambiente = process.env.RSTS_ENV;
const porta = process.env.PORT; // O compilador rsts já garante o tipo u32/number aqui

const { RSTS_ENV, PORT } = process.env;

console.log(`[${ambiente}] Aplicativo rsts rodando na porta ${porta}`);
O Ciclo Automatizado do Compilador (Rust)
Quando o desenvolvedor altera o .env ou o rsts.json, o motor do rsts em Rust (via LSP no editor ou CLI no terminal) faz a mágica acontecer:

Separação Inteligente: Divide a chave e o valor no primeiro =, blindando o sistema contra segredos complexos (como o seu exemplo SECRET=chave=com...).

Sincronização Invisível: Gera ou atualiza o arquivo espelho (ex: .env.example) limpando os valores após o =, mas mantendo os decorators (@type, @min) e a ordem exata das linhas.

Barramento Estático: Se o desenvolvedor apagar a linha PORT do .env mas tentar usar process.env.PORT dentro do main.rsts, o compilador pega o sumiço no flagra e acusa erro de compilação direto no terminal ou com a linha vermelha no editor.