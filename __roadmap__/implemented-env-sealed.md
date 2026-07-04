Aqui está o plano de arquitetura e implementação completo, consolidado e detalhado para o gerenciamento de variáveis de ambiente (env) do rsts.

Este documento foi formatado em texto puro e Markdown estruturado para facilitar a sua cópia e colagem direta na sua documentação ou arquivos de planejamento.

PLANO DE IMPLEMENTAÇÃO: ARQUITETURA DE ENVS NO RSTS
O sistema de gerenciamento de ambientes do rsts foi projetado para unir a facilidade de desenvolvimento local com segurança de nível corporativo em produção, utilizando criptografia assimétrica nativa orientada pelo ecossistema Rust.

1. DIRETRIZES GERAIS DE ARQUITETURA
O comportamento do sistema é controlado de forma declarativa no arquivo de configuração do projeto através da propriedade envSealed.

"envSealed": false (Modo Padrão/Desenvolvimento): O compilador em Rust analisa o código TypeScript via AST e substitui os acessos a process.env por chamadas nativas do sistema operacional (std::env::var). Em execução, o motor busca um arquivo .env tradicional em texto puro na raiz do diretório atual e popula os dados direto na memória RAM.

"envSealed": true (Modo Standalone Segurado): Ativa o pipeline de criptografia assimétrica (Chave Pública/Privada) para isolar e proteger credenciais em ambiente de produção, eliminando arquivos com senhas em texto limpo no disco do servidor.

2. O PIPELINE DE COMPILAÇÃO (rsts build)
Quando "envSealed": true estiver ativo no rsts.json, o processo de build executará as seguintes etapas automatizadas pelo core em Rust:

Geração do Par de Chaves: O compilador gera um par de chaves assimétricas utilizando um algoritmo criptográfico moderno, ultra-rápido e seguro (como Ed25519 ou similar via Rust crates).

Isolamento da Chave Privada (rsts.private.key):

A chave privada nunca é salva na raiz do projeto ou na pasta de build.

O compilador localiza o diretório home do usuário de forma multiplataforma (usando a crate dirs) e grava o arquivo diretamente na pasta de credenciais do sistema operacional: ~/.ssh/rsts.private.key.

Criptografia do Ambiente (.env.sealed): O compilador lê o arquivo .env local de texto puro e o encripta utilizando a chave pública. O resultado criptografado é salvo na pasta de saída de build como target/.env.sealed.

Embutimento da Chave Pública: A chave pública (rsts.public.key) é lida pelo compilador e embutida diretamente como bytes dentro do código de máquina do binário executável final (target/meu-binario-rsts).

Segurança no Git (Ambiente de Desenvolvimento)
Como a chave privada rsts.private.key reside globalmente na pasta ~/.ssh/ do sistema, ela fica fisicamente fora da árvore do projeto.

Isso garante risco zero de o desenvolvedor enviar chaves privadas ou segredos para repositórios remotos (como o GitHub), sem necessitar de novas regras complexas no .gitignore.

3. COMPORTAMENTO E DEPLOY EM PRODUÇÃO
O deploy do projeto é dividido estritamente entre artefatos de aplicação e credenciais de infraestrutura.

Estrutura de Pastas no Servidor de Produção
O desenvolvedor envia o conteúdo da pasta target/ para o diretório da aplicação e distribui a chave privada para a pasta de segurança do usuário do servidor:

Plaintext
📂 /var/www/minha-api/ (Diretório da Aplicação)
├── 📄 meu-binario-rsts     (Binário nativo com chave pública embutida)
└── 📄 .env.sealed          (Variáveis de ambiente criptografadas)

📂 ~/.ssh/ (Diretório de Infraestrutura do Usuário do Servidor)
└── 📄 rsts.private.key     (Chave privada copiada do ambiente local)
O Fluxo de Execução do Binário
Ao executar o comando ./meu-binario-rsts no servidor:

Resolução Multiplataforma do Caminho: O motor em Rust inicializa e busca de forma nativa e absoluta o diretório home do usuário do sistema operacional, apontando para o arquivo ~/.ssh/rsts.private.key.

Abertura e Leitura In-Memory: O binário abre a chave privada, lê seus bytes direto para a memória RAM e fecha o arquivo imediatamente.

Descriptografia Sem Rastro: Utilizando a chave privada da RAM, o Rust descriptografa o arquivo .env.sealed local, popula o mapa interno do process.env e realiza o purge (destruição) da chave da memória.

Inicialização da API: O servidor HTTP entra em modo estável de escuta.

4. RESOLUÇÃO MULTIPLATAFORMA (RUST IMPLEMENTATION)
Para garantir que o binário encontre a pasta ~/.ssh/ de forma nativa no Linux, macOS e Windows sem quebras de path, o core em Rust utiliza a lógica de resolução de diretório Home:

Rust
// Exemplo conceitual da lógica interna em Rust
use std::path::PathBuf;

fn obter_caminho_chave_privada() -> Result<PathBuf, String> {
    // Busca o Home Directory de forma nativa de acordo com o S.O.
    let mut caminho_ssh = dirs::home_dir()
        .ok_or_else(|| "Não foi possível encontrar o diretório Home do usuário.".to_string())?;

    caminho_ssh.push(".ssh");
    caminho_ssh.push("rsts.private.key");

    Ok(caminho_ssh)
}
Mapeamento por Sistema Operacional:
Linux Mint / Ubuntu: /home/username/.ssh/rsts.private.key

macOS: /Users/username/.ssh/rsts.private.key

Windows: C:\Users\username\.ssh\rsts.private.key

Nota de Segurança para Unix (Linux/Mac): O core do binário pode validar os metadados do arquivo em ~/.ssh/. Se o arquivo não estiver configurado com permissão estrita 600 (leitura/escrita apenas para o dono), o rsts aborta a execução por segurança, exigindo a correção das permissões do sistema.

5. LOGS DE INTERFACE DO COMPILADOR (DX)
Ao finalizar o build com sucesso e a flag ativada, o compilador do rsts deve exibir um sumário instrutivo no terminal para guiar o usuário na tarefa de deploy:

Plaintext
🚀 [rsts]: Build concluído com sucesso em ./target/

🔒 MODO ENVSEALED ATIVADO
O arquivo '.env.sealed' foi gerado com sucesso.

👉 PRÓXIMOS PASSOS PARA O DEPLOY EM PRODUÇÃO:
1. Envie o conteúdo de './target/' para a pasta da sua aplicação no servidor.
2. Copie a sua chave privada para a pasta SSH do seu servidor rodando o comando:

   scp ~/.ssh/rsts.private.key usuario@ip_do_seu_servidor:~/.ssh/

⚠️  SEGURANÇA: Nunca compartilhe o arquivo 'rsts.private.key' ou o coloque na pasta pública da aplicação.

6. MECÂNICAS ADICIONAIS JÁ PREVISTAS

Hot-Reload de Envs (Fase Futura): O binário manterá um canal IPC via Unix Sockets nativo do Linux em segundo plano. Isso permitirá injetar e alterar variáveis de ambiente dinamicamente na memória RAM em tempo de execução via CLI, sem a necessidade de dar restart no processo da API ou derrubar conexões ativas de usuários.
