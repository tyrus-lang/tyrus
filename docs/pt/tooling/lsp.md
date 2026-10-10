---
title: Language Server Protocol
description: Visão geral do suporte de editor do Tyrus por meio do Language Server Protocol.
---

# Language Server Protocol

O Language Server do Tyrus fornece inteligência compartilhada de editor para integrações com VS Code, Neovim, Zed, Kate e IntelliJ/WebStorm.

## Recursos

- Diagnósticos
- Hover
- Completion
- Signature help
- Code actions
- Semantic tokens

Dentro de um arquivo de teste, completion e hover cobrem a superfície do `tyrus:test`: os matchers depois de `expect(...)`, os modificadores `.not`, `.rejects` e `.resolves`, e os modificadores depois de `test.`, `it.` ou `describe.`.

Dentro de um literal de string SQL de `db.query`, completion sugere tabelas e colunas do snapshot local do schema. O hover em uma tabela ou coluna mostra informações do schema, inclusive a opcionalidade criada por um join externo. O compilador e o Language Server usam o mesmo snapshot para os diagnósticos SQL.

## Inicie o Server

<!-- @include: ../../.fragments/tooling/lsp-start-server.md -->

O server se comunica por stdio. Integrações de editor devem iniciar `tyrus lsp` e depender dos diagnósticos compartilhados do compilador em vez de duplicar regras da linguagem em cada cliente de editor.

## Diagnósticos e Fixes

Diagnósticos do compilador e do linter devem preservar códigos estáveis, ranges precisos, informações relacionadas e ajuda concreta. Quando o compilador ou linter tiver uma edição determinística, o Language Server deve expô-la como code action.

## Diagnóstico de Desempenho

Defina `TYRUS_LSP_TRACE=1` no processo do server para escrever tempos das etapas em stderr. A saída de trace contém somente nomes de etapas e durações, incluindo o processamento da solicitação, `initialize`, configuração das raízes, opções de inicialização, montagem das capabilities, registro de watchers, recarga do ambiente, tempos separados de lexing e parsing, a contagem de tokens retidos, tempos de cache/carregamento da configuração do projeto, do import map e do schema do banco, eventos de cache da análise do workspace e contagens de code actions por código de diagnóstico; ela não inclui texto de documentos nem caminhos. As mensagens LSP continuam usando stdio.

Execute o benchmark de protocolo na raiz do repositório. `--fixture-lines` gera uma fixture temporária; `--fixture-profile` seleciona código linear, aninhado, com muitos comentários ou com vários imports; `--fixture-imports` define a quantidade de módulos no perfil de imports; `--open-documents` abre vários documentos gerados em paralelo; e `--trace` habilita os tempos do server durante a execução. `--enforce-budget` exige uma fixture gerada e falha quando um provider, diagnostics, completion fria ou hover após uma mudança excede o limite inicial de p95. As fixtures geradas incluem uma variável não usada determinística para medir code actions contra diagnostics publicados, e a saída informa as contagens de diagnostics e ações. A saída também separa a criação do processo do pedido `initialize`, mostra a primeira latência, p50 e p95 dos requests, informa bytes e contagem dos tokens semânticos completos e coleta amostras de CPU, pico de RSS e bytes físicos de leitura e escrita do processo filho por `/proc` quando disponíveis; esses contadores não medem alocações nem leituras atendidas pelo cache do filesystem:

```sh
python3 scripts/bench-lsp.py --workspace . --iterations 30
python3 scripts/bench-lsp.py --fixture-lines 1000 --iterations 10 --trace
python3 scripts/bench-lsp.py --fixture-lines 1000 --fixture-profile imports --fixture-imports 32 --iterations 10
python3 scripts/bench-lsp.py --fixture-lines 300 --fixture-profile imports --fixture-imports 8 --open-documents 16 --iterations 10
python3 scripts/bench-lsp.py --fixture-lines 300 --fixture-profile imports --fixture-imports 8 --iterations 30 --enforce-budget
```

Clientes podem definir `initializationOptions.diagnosticDebounceMs` com um valor de 0 a 1000 milissegundos; o padrão é 120 milissegundos.

Clientes também podem definir `initializationOptions.workspaceMaxFiles` (de 1 a 100000, padrão 10000), `workspaceMaxDepth` (de 1 a 256, padrão 64) e `workspaceExcludeDirectories` (uma lista de nomes de diretórios a ignorar). As exclusões padrão continuam ativas. A extensão do VS Code expõe essas opções como `tyrus.workspace.maxFiles`, `tyrus.workspace.maxDepth` e `tyrus.workspace.excludeDirectories`; as opções de varredura entram em vigor após reiniciar o Language Server. Quando a busca atinge um limite de arquivos ou profundidade, o server avisa que os resultados do workspace podem omitir arquivos.

## Navegação e Quick Fixes

Use o comando Go to Definition do editor sobre um identificador para navegar até declarações locais ou importadas. Para aplicar uma correção determinística, invoque Quick Fix sobre um diagnóstico pelo comando de code action ou pelo ícone de lâmpada do editor. O server publica as edições por code actions do LSP, enquanto os atalhos dependem do editor.

## Trace de desempenho

Defina `TYRUS_LSP_TRACE=1` ao iniciar `tyrus lsp` ou passe `--trace` ao benchmark abaixo. A saída do trace vai para stderr e informa a duração das etapas e dos providers sem conteúdo-fonte, valores de ambiente ou segredos. O benchmark informa latência p50/p95 por request e entre edição e diagnóstico, além de amostras de CPU, pico de RSS e bytes físicos de leitura e escrita; `--enforce-budget` verifica os limites de latência atuais.

```sh
python3 scripts/bench-lsp.py --binary target/release/tyrus --iterations 30 --fixture-lines 300 --fixture-profile imports --fixture-imports 8 --trace --enforce-budget
```

## Kate

O Kate suporta o Language Server Protocol por meio do plugin LSP Client integrado. O Tyrus se integra ao Kate pelo mesmo server `tyrus lsp` usado por todos os outros editores.

### Pré-requisitos

- Tyrus instalado e `tyrus` acessível no `PATH`.
- Kate com o plugin LSP Client (incluído por padrão na maioria das distribuições).

### Configuração do LSP

Abra o Kate e habilite **Settings > Configure Kate > Plugins > LSP Client**. Depois vá em **Settings > Configure Kate > LSP Client > User Server Settings** e defina **Settings File** com o arquivo de configuração. Apenas criar o arquivo JSON não faz o Kate carregá-lo.

Use o caminho correspondente à sua instalação:

| Instalação | Arquivo de configuração |
|---|---|
| Linux (nativo) | `$HOME/.config/kate/lspclient/settings.json` |
| Snap (`classic`) | `$HOME/.config/kate/lspclient/settings.json` |
| Snap (confinamento estrito) | `$HOME/snap/kate/current/.config/kate/lspclient/settings.json` |

Execute `snap list kate` e verifique a coluna **Notes** para distinguir os dois modos do Snap. O Snap oficial do Kate atualmente usa `classic`, portanto lê os mesmos diretórios do usuário que uma instalação nativa.

Adicione uma entrada para o Tyrus:

<!-- @include: ../../.fragments/tooling/lsp-kate-settings.md -->

| Campo | Finalidade |
|---|---|
| `command` | Binário e subcomando que iniciam o LSP. |
| `path` | Caminhos adicionais para procurar executáveis. Isso permite que o Kate iniciado pela interface encontre o binário do Tyrus instalado pelo Cargo mesmo quando o `PATH` herdado não inclui `$HOME/.cargo/bin`. |
| `highlightingModeRegex` | Deve corresponder ao nome da definição de syntax highlighting do Tyrus instalada no Kate. |
| `rootIndicationFileNames` | Arquivos que sinalizam a raiz do projeto. O Kate percorre a árvore de diretórios procurando por um deles. |

### Syntax Highlighting

O Kate usa definições de syntax baseadas em XML. A definição do Tyrus é gerada pelo crate xtask a partir da mesma fonte de keywords dos outros editores. Em uma instalação Linux nativa, execute o helper do repositório para copiar o arquivo gerado:

<!-- @include: ../../.fragments/tooling/kate-install-syntax.md -->

Defina `KATE_SYNTAX_DIR` ao usar outro diretório de dados do Kate. Os caminhos compatíveis são:

| Plataforma | Caminho |
|---|---|
| Linux (nativo) | `$HOME/.local/share/org.kde.syntax-highlighting/syntax/` |
| Flatpak | `$HOME/.var/app/*package-name*/data/org.kde.syntax-highlighting/syntax/` |
| Snap (`classic`) | `$HOME/.local/share/org.kde.syntax-highlighting/syntax/` |
| Snap (confinamento estrito) | `$HOME/snap/kate/current/.local/share/org.kde.syntax-highlighting/syntax/` |
| Windows | `%USERPROFILE%\AppData\Local\org.kde.syntax-highlighting\syntax\` |
| macOS | `$HOME/Library/Application Support/org.kde.syntax-highlighting/syntax/` |

Reabra o Kate após instalar ou atualizar o arquivo. Se um arquivo `.tyr` já estiver aberto, vá em **Tools > Editing Tools > Refresh Syntax Highlighting** e confirme que o modo de highlighting é **Tyrus**. A entrada `highlightingModeRegex` ativa o server apenas para documentos que usam exatamente esse modo.

### Verificação

Abra um arquivo `.tyr` dentro de um diretório que contenha `tyrus.json`. O LSP inicia automaticamente e fornece diagnósticos, completion, hover e outros recursos. O Kate não mostra um indicador persistente de conexão, e um arquivo válido pode deixar o painel de diagnósticos vazio. Teste a conexão com hover ou completion e use **View > Tool Views > Diagnostics** e **Symbol Outline** para resultados visíveis. Após alterar o JSON, use **Tools > LSP Client > Restart LSP Server** ou reinicie o Kate.
