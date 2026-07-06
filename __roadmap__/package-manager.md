## Implement package manager

```json
{
  "name": "meu-app-backend",
  "version": "1.0.0",
  
  "security": {
    "libs": {
      "http-server": {
        "version": "1.4.0",
        "sha256": "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
        "permissions": {
          "allow-net": false,
          "allow-env": false,
          "allow-read": false,
          "allow-write": false,
          "allow-run": false
        }
      },
      "utils-formatador": {
        "version": "1.0.0",
        "sha256": "9a32b0a71274351624732168532167fa890123719284351290312432174367ab",
        "permissions": {
          "allow-net": false,
          "allow-env": false,
          "allow-read": false,
          "allow-write": false,
          "allow-run": false
        }
      }
    }
  }
}
```

Mecanismo de Segurança e Isolamento de Módulos (Sandbox)
1. Objetivo Garantir o isolamento estrito de dependências de terceiros executadas no ecossistema rsts, impedindo que bibliotecas maliciosas ou vulneráveis burlem as diretivas de segurança do arquivo rsts.json através do uso de qualquer submódulo nativo da linguagem (como rsts:http, rsts:fs, rsts:os, entre outros).

2. Arquitetura do Bloqueio por Contexto de Chamada O sistema de permissões do rsts não atua de forma global ou genérica no processo do Sistema Operacional. Em vez disso, a Runtime desenvolvida em Rust aplica uma validação baseada em Contexto de Execução através da análise em tempo real da pilha de chamadas (Call Stack Trace).

O motor diferencia estritamente dois cenários de execução:

Contexto de Aplicação: Códigos desenvolvidos diretamente na raiz do projeto (ex: main.rsts), que operam sob as permissões globais de execução concedidas ao projeto.

Contexto de Biblioteca: Códigos oriundos da árvore de dependências instaladas (módulos de terceiros).

3. Fluxo de Validação de Recursos Nativos Sempre que qualquer código invocar uma API nativa do sistema, o núcleo da Runtime em Rust interceptará a operação antes de delegá-la ao Sistema Operacional, executando os seguintes passos:

Rastreamento de Origem: O núcleo em Rust inspeciona a pilha de execução para identificar o arquivo exato e a biblioteca de terceiro que disparou a chamada do método.

Checagem de Contrato: O motor lê o arquivo de configuração rsts.json do projeto e localiza o bloco security.libs, buscando o mapa de permissões da biblioteca identificada.

Casamento de Padrões (Pattern Matching): * Se a biblioteca possuir a flag de permissão específica configurada como true (ex: "allow-net": true para rede, ou "allow-fs-read": true para leitura de arquivos), a operação é liberada para execução pelo núcleo em Rust.

Se a biblioteca possuir a respectiva flag configurada como false (ou se a chave estiver ausente, assumindo o padrão restritivo da linguagem), a operação é imediatamente bloqueada.

4. Tratamento de Exceções e Falhas (Fail-Fast) Caso uma biblioteca tente realizar um bypass de segurança consumindo módulos nativos sem autorização prévia e explícita no rsts.json, a Runtime disparará um erro fatal (panic!) no milissegundo zero da tentativa. O processo é abortado imediatamente para proteger o ambiente de execução, gerando um log limpo e auditável no terminal do usuário:

Bash [ERRO DE SEGURANÇA - rsts] Acesso ao recurso nativo negado para o módulo: rsts:[modulo_solicitado] Origem da chamada: dependência de terceiro ["nome-da-lib"] Motivo: A diretiva de permissão necessária está configurada como 'false' ou ausente no rsts.json do projeto. Com este modelo, nenhuma API do núcleo do rsts opera como uma porta aberta. Todas as fronteiras entre o código de terceiros e o sistema operacional são rigidamente controladas e vigiadas pelo núcleo em Rust.
