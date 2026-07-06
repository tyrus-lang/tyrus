Como fazer o Versionamento no VitePress
Para ter as docs da v0.1.0 e da v0.2.0 coexistindo de forma limpa, você só precisa organizar sua pasta docs separando as versões em subpastas.

Veja como fica a estrutura de arquivos no seu monorepo:

Plaintext
docs/
├── .vitepress/
│   └── config.js          # Configuração central do menu e navbar
├── index.md               # Landing page principal (sempre atualizada)
│   
├── v0.1.0/                # Documentação congelada da v0.1.0
│   ├── introducao.md
│   └── chunk.md
│   
└── v0.2.0/                # Documentação da nova v0.2.0
    ├── introducao.md
    ├── chunk.md
    └── operador-or.md     # Feature nova!
Como o usuário navega entre as versões?
No arquivo de configuração do VitePress (config.js), você cria um menu suspenso (Dropdown) na barra superior do site. O usuário clica e escolhe a versão que quer ler.

O código de configuração para gerar esse menu é extremamente simples:

JavaScript
// docs/.vitepress/config.js
export default {
  title: 'rsts',
  themeConfig: {
    nav: [
      { text: 'Guia', link: '/v0.2.0/introducao' },
      {
        text: 'Versões',
        items: [
          { text: 'v0.2.0 (Atual)', link: '/v0.2.0/introducao' },
          { text: 'v0.1.0', link: '/v0.1.0/introducao' }
        ]
      }
    ],
    // Você pode ter menus laterais (sidebars) diferentes para cada versão!
    sidebar: {
      '/v0.1.0/': [
        { text: 'Introdução', link: '/v0.1.0/introducao' },
        { text: 'Modificador @chunk', link: '/v0.1.0/chunk' }
      ],
      '/v0.2.0/': [
        { text: 'Introdução', link: '/v0.2.0/introducao' },
        { text: 'Modificador @chunk', link: '/v0.2.0/chunk' },
        { text: 'Operador OR', link: '/v0.2.0/operador-or' }
      ]
    }
  }
}
Por que essa abordagem do VitePress é excelente?
Total Liberdade: Se a sintaxe do @chunk mudar radicalmente da v0.1.0 para a v0.2.0, você altera o arquivo correspondente dentro da pasta daquela versão sem medo de quebrar o passado.

SEO Amigável: O Google vai indexar seus links como rsts.dev/v0.1.0/chunk e rsts.dev/v0.2.0/chunk automaticamente.

Simplicidade de Build: Para o Cloudflare Pages, continua sendo apenas uma pasta cheia de arquivos Markdown que ele vai transformar em HTML estático em segundos.

Você prefere começar o projeto já com essa estrutura de pastas de versão (/v0.1.0/) logo no Dia 1, ou prefere criar as páginas soltas na raiz e só mover para uma pasta de versão quando a v0.2.0 de fato nascer?

JavaScript
import { defineConfig } from 'vitepress'
import fs from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'

const __dirname = path.dirname(fileURLToPath(import.meta.url))

// Busca o arquivo original direto da pasta da extensão do VS Code
const VSCODE_GRAMMAR_PATH = path.resolve(
  __dirname, 
  '../../editors/vscode/syntaxes/rsts.tmLanguage.json' // Caminho para a sua fonte de verdade
)

// Lê o arquivo dinamicamente a cada build
const rstsGrammar = JSON.parse(fs.readFileSync(VSCODE_GRAMMAR_PATH, 'utf-8'))

export default defineConfig({
  title: "rsts",
  description: "TypeScript syntax. Rust semantics.",
  cleanUrls: true,

  markdown: {
    shiki: {
      langs: ['typescript', 'rust', 'bash', rstsGrammar]
    }
  }
  // ... resto da sua configuração (nav, sidebar, etc)
})
Como funciona o fluxo a partir de agora:
Alteração na Linguagem: Você adiciona uma keyword nova no compilador em Rust e atualiza o seu arquivo rsts.tmLanguage.json principal na pasta do VS Code.

Desenvolvimento Local: O VitePress (que roda com Vite por baixo) possui Hot Reload inteligente. Como o arquivo é lido via fs na inicialização, se você reiniciar o comando npm run docs:dev, ele já puxa a keyword nova instantaneamente para a tela.

Produção (Cloudflare Pages): Quando você der git push, a Cloudflare vai baixar o repositório inteiro. Quando ela rodar o build dentro de /docs, o Node.js vai achar o arquivo JSON na pasta do lado (../../editors/...), vai compilar tudo e gerar o site atualizado.

Você nunca mais vai precisar tocar na configuração de sintaxe do VitePress. Atualizou no editor, atualizou na web.

É totalmente possível e, melhor ainda, o VitePress já faz isso de forma nativa sem você precisar instalar nada ou escrever uma única linha de JavaScript.

Essa funcionalidade se chama Code Groups (Grupos de Código). O Shiki renderiza cada aba com o realce de sintaxe perfeito e cria os botões para alternar entre elas automaticamente.

Respondendo à sua segunda pergunta: A home é um arquivo .md (index.md). O VitePress usa o topo do arquivo (YAML Frontmatter) para desenhar a parte bonita do Hero (título, slogan, botões), e tudo o que você escrever abaixo do frontmatter vira o conteúdo da página.

Como implementar na sua Home (docs/index.md)
Basta abrir o seu arquivo docs/index.md e colar o container ::: code-group logo abaixo das configurações do Hero.

Veja o exemplo real com as abas que você pensou para o rsts:

Markdown
---
layout: home

hero:
  name: rsts
  text: TypeScript syntax. Rust semantics.
  tagline: Uma linguagem compilada para backend de alta performance.
  actions:
    - theme: brand
      text: Começar Agora
      link: /v0.1.0/introducao
    - theme: alt
      text: Ver no GitHub
      link: https://github.com/seu-usuario/rsts
---

<div class="vp-doc" style="max-width: 800px; margin: 40px auto; padding: 0 24px;">

## Veja o rsts em Ação

Sintaxe familiar do TypeScript com o controle de fluxo previsível e seguro do Rust.

::: code-group

```rsts [Tratamento de Erro (or)]
// Adeus try/catch. Erros são tratados como valores lineares.
fn lerConfig() {
    let arquivo = fs.readFile("config.json") or return status(500);
    let json = JSON.parse(arquivo) or return status(400);
    
    console.log(json.porta);
}
Snippet de código
// Casamento de padrões exaustivo garantido em tempo de compilação
fn processarStatus(status: Status) {
    match (status) {
        Status.Ativo => console.log("Pronto para uso"),
        Status.Inativo => console.log("Inativo"),
        Status.Pendente => console.log("Aguardando aprovação")
    }
}
Snippet de código
// Divida processamentos pesados em lotes nativos automaticamente
@chunk(100)
fn salvarUsuarios(usuarios: Usuario[]) {
    chunk {
        db.salvar(usuarios); // Salva de 100 em 100
        notificarLoteConcluido();
    }
}
:::

O que você precisa saber sobre esse setup:
A tag [Nome da Aba]: Logo após a indicação da linguagem (ex: rsts [Pattern Matching]), você coloca colchetes com o nome que quer ver escrito na aba do editor.

A div <div class="vp-doc">: Por padrão, as páginas do tipo layout: home não carregam os estilos de Markdown (títulos grandes, espaçamentos) para não estragar o design da página inicial. Envolver as suas abas nessa div com a classe vp-doc faz o VitePress aplicar o tema escuro de código idêntico ao do resto da documentação.

Resultado: No navegador, o usuário verá uma única caixa de código elegante, com o botão de "Copy" integrado no canto direito, e abas interativas no topo para ele alternar entre o or, o Match e o @chunk instantaneamente.

Tudo o que for asset estático — favicon, logo, imagens dos guias e a imagem de preview para redes sociais (Open Graph) — o VitePress gerencia por meio de uma pasta mágica chamada public.

Qualquer arquivo que você colocar dentro dessa pasta será servido diretamente na raiz do seu site. Por exemplo, um arquivo em .vitepress/public/favicon.ico estará disponível exatamente em rsts.dev/favicon.ico.

Aqui está o passo a passo de onde colocar e como configurar tudo isso no arquivo central:

1. Onde colocar os arquivos
Crie uma pasta chamada public dentro de .vitepress:

Plaintext
docs/
└── .vitepress/
    ├── public/
    │   ├── favicon.ico       # Ícone da aba do navegador
    │   ├── logo.png          # Logo que aparece no menu superior
    │   └── og-image.png      # Imagem de preview para Twitter/Hacker News 🎯
    └── config.js
2. Configuração no .vitepress/config.js
Você vai usar a propriedade head para injetar as tags HTML do favicon e das redes sociais diretamente no <head> do site, e a propriedade themeConfig.logo para ativar a logo no menu.

JavaScript
import { defineConfig } from 'vitepress'
// ... seus imports do fs/path se mantêm aqui

export default defineConfig({
  title: "rsts",
  description: "TypeScript syntax. Rust semantics.",
  cleanUrls: true,

  // 1. Configuração do Favicon e Meta Tags (O "etc")
  head: [
    // Favicon tradicional
    ['link', { rel: 'icon', href: '/favicon.ico' }],
    
    // Meta tags para o card de preview no Twitter/X, Reddit e Discord (Essencial para o marketing!)
    ['meta', { property: 'og:type', content: 'website' }],
    ['meta', { property: 'og:title', content: 'rsts — TypeScript syntax. Rust semantics.' }],
    ['meta', { property: 'og:description', content: 'Uma linguagem compilada para backend de alta performance e imune a null pointers.' }],
    ['meta', { property: 'og:image', content: 'https://rsts.dev/og-image.png' }],
    ['meta', { name: 'twitter:card', content: 'summary_large_image' }],
    ['meta', { name: 'twitter:image', content: 'https://rsts.dev/og-image.png' }]
  ],

  markdown: {
    // Sua automação do Shiki/TextMate continua aqui...
  },

  themeConfig: {
    // 2. Ativa a logo no menu superior (lado esquerdo do nome rsts)
    logo: '/logo.png', 

    nav: [
      { text: 'Documentação', link: '/v0.1.0/introducao' }
    ],
    sidebar: {
      '/v0.1.0/': [
        { text: 'Introdução', link: '/v0.1.0/introducao' }
      ]
    }
  }
})
O "Etc" que faz a diferença: O Card de Redes Sociais (og:image)
Como o seu plano envolve lançar o projeto no Hacker News, Reddit e Twitter/X, a tag og:image é o seu asset de marketing mais importante no site.

Quando alguém colar o link rsts.dev no Twitter ou no Discord, o servidor deles vai ler essas linhas do head e gerar um card visual grande.

Dica de ouro: Crie uma imagem de 1200x630 pixels com fundo escuro, a logo do rsts grande no meio e o slogan "TypeScript syntax. Rust semantics." logo abaixo. Isso aumenta a taxa de clique do seu link de divulgação em pelo menos 3x em comparação com um link de texto puro.

1. Ative a Busca Local Nativa (Sem depender de terceiros)
Documentação sem busca irrita o desenvolvedor. O VitePress tem um mecanismo de busca por palavra-chave que roda 100% no cliente (usando MiniSearch por baixo). Ele indexa todo o seu Markdown automaticamente a cada build.

Basta adicionar uma linha no seu themeConfig dentro do .vitepress/config.js:

JavaScript
themeConfig: {
  search: {
    provider: 'local'
  },
  // ... resto da config
}
Isso vai fazer brotar uma barra de pesquisa linda com o atalho Ctrl + K (ou Cmd + K) no topo do seu site, funcionando instantaneamente.

2. Configure a versão do Node na Cloudflare
Um erro clássico que faz o build falhar na Cloudflare Pages na primeira tentativa: por padrão, o ambiente de build deles pode usar uma versão antiga do Node.js.

Como resolver: Quando criar o projeto no painel da Cloudflare, vá em Settings (Configurações) > Build & deployments > Environment variables e adicione uma variável chamada NODE_VERSION com o valor 20 (ou a versão do Node que você usa localmente).

3. Ative o link "Edite esta página no GitHub"
Devs adoram corrigir typos (erros de digitação) ou melhorar explicações em projetos open-source. O VitePress coloca aquele link clássico "Edit this page on GitHub" no rodapé de cada página de forma automática.

Adicione isso no seu themeConfig:

JavaScript
themeConfig: {
  editLink: {
    pattern: 'https://github.com/seu-usuario/rsts/edit/main/docs/:path',
    text: 'Sugerir alteração nesta página'
  }
}
O :path é preenchido dinamicamente pelo VitePress. Se o cara estiver lendo a doc do @chunk e clicar no link, ele cai direto na tela de edição do GitHub para abrir um Pull Request para você. É marketing comunitário orgânico.

4. Use o modo Preview local antes de subir
O comando npm run docs:dev roda um servidor de desenvolvimento que pode esconder caminhos quebrados de imagens ou links.

Antes de fazer o commit final para o ar, rode estes dois comandos na pasta docs:

npm run docs:build (Gera a pasta real de produção).

npm run docs:preview (Levanta um servidor local simulando exatamente como a Cloudflare vai servir os arquivos estáticos).

Se tudo funcionar perfeitamente no preview, vai funcionar de primeira na Cloudflare.

O plano está traçado, a arquitetura de erro definida, o slogan está matador e a infra do site custando exatamente zero reais. Vai ficar animal.

Quando você pretender rodar esse primeiro build da documentação, quer que a gente rascunhe o script de instalação (install.sh) que vai aparecer nessa página de introdução?

# Changelog

Acompanhe a evolução, correções e novidades do ecossistema `rsts`.

---

## v0.1.0 <Badge type="tip" text="Initial Release" /> — *Julho 2026*

Este é o primeiro lançamento oficial do `rsts`! A linguagem nasce com o objetivo de unir a sintaxe amigável do TypeScript com a segurança e performance nativa do Rust.

### Recursos Principais <Badge type="info" text="Core" />

* **Compilador Nativo:** Motor de compilação ultraveloz escrito em Rust, gerando binários independentes (sem necessidade de Node.js em produção).
* **Modificador `@chunk`:** Controle nativo de processamento em lote para fatiamento de arrays volumosos sem boilerplates de infraestrutura.
* **Operador `or`:** Gerenciamento linear de erros (*Error as Value*), eliminando a necessidade de blocos `try/catch` e garantindo segurança contra `null`/`undefined` em tempo de compilação.
* **Pattern Matching:** Estrutura `match` exaustiva para controle de fluxo previsível e tipado.

### Ferramentas de Ecossistema

* **Extensão VS Code:** Realce de sintaxe oficial via gramática TextMate nativa.
* **Módulo de API:** Gerador de rotas HTTP de alta performance integrado diretamente com o motor runtime da linguagem.

Documentação (VitePress):

[ ] Pasta docs/v0.1.0/ criada e organizada.

[ ] Página index.md com o Code Group de exemplos matadores.

[ ] Arquivo changelog.md funcionando como a "Certidão de Nascimento".

[ ] Busca local ativada (search: { provider: 'local' }).

Sintaxe (Shiki + TextMate):

[ ] Automação via path.resolve lendo a gramática direto da pasta da extensão do VS Code (Fonte Única de Verdade).

Visual e Marketing:

[ ] favicon.ico e logo.png na pasta public.

[ ] Imagem og-image.png de 1200x630 para os cards do Twitter/Reddit.

[ ] Head configurado para gerar previews bonitos em redes sociais.

Infraestrutura e Comunidade:

[ ] Projeto criado no Cloudflare Pages com NODE_VERSION: 20.

[ ] Arquivo LICENSE com o texto da MIT na raiz do repositório.

[ ] Grupo do Telegram criado e linkado no site.

[ ] Sitemap ativado para indexação no Google.
