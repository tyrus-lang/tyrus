import type { DefaultTheme } from 'vitepress'

type DocsLocale = 'en' | 'pt' | 'es'

const labels: Record<DocsLocale, Record<string, string>> = {
  en: {
    docs: 'Docs',
    guideOverview: 'Overview',
    gettingStarted: 'Getting Started',
    syntaxOverview: 'Syntax Overview',
    changelog: 'Changelog',
    language: 'Language',
    types: 'Types',
    controlFlow: 'Control Flow',
    asyncAwait: 'Async and Await',
    errors: 'Errors and Diagnostics',
    nativeModules: 'Native Modules',
    tooling: 'Tooling',
    documentation: 'Documentation',
    formatter: 'Formatter',
    linter: 'Linter',
    languageServer: 'Language Server',
    examples: 'Examples',
    markdownExamples: 'Markdown Examples',
    runtimeApiExamples: 'Runtime API Examples'
  },
  pt: {
    docs: 'Docs',
    guideOverview: 'Visão geral',
    gettingStarted: 'Primeiros passos',
    syntaxOverview: 'Visão geral da sintaxe',
    changelog: 'Changelog',
    language: 'Linguagem',
    types: 'Tipos',
    controlFlow: 'Fluxo de controle',
    asyncAwait: 'Async e Await',
    errors: 'Erros e diagnósticos',
    nativeModules: 'Módulos nativos',
    tooling: 'Ferramentas',
    documentation: 'Documentação',
    formatter: 'Formatador',
    linter: 'Linter',
    languageServer: 'Language Server',
    examples: 'Exemplos',
    markdownExamples: 'Exemplos de Markdown',
    runtimeApiExamples: 'Exemplos da API de Runtime'
  },
  es: {
    docs: 'Docs',
    guideOverview: 'Vista general',
    gettingStarted: 'Primeros pasos',
    syntaxOverview: 'Vista general de la sintaxis',
    changelog: 'Changelog',
    language: 'Lenguaje',
    types: 'Tipos',
    controlFlow: 'Flujo de control',
    asyncAwait: 'Async y Await',
    errors: 'Errores y diagnósticos',
    nativeModules: 'Módulos nativos',
    tooling: 'Herramientas',
    documentation: 'Documentación',
    formatter: 'Formateador',
    linter: 'Linter',
    languageServer: 'Language Server',
    examples: 'Ejemplos',
    markdownExamples: 'Ejemplos de Markdown',
    runtimeApiExamples: 'Ejemplos de la API de Runtime'
  }
}

function createMainSidebar(locale: DocsLocale): DefaultTheme.SidebarItem[] {
  const t = labels[locale]
  const withLocale = (path: string) => locale === 'en' ? path : `/${locale}${path}`

  return [
    {
      text: t.docs,
      collapsed: false,
      items: [
        { text: t.guideOverview, link: withLocale('/docs/') },
        { text: t.gettingStarted, link: withLocale('/docs/getting-started') },
        { text: t.syntaxOverview, link: withLocale('/docs/syntax') },
        { text: t.changelog, link: withLocale('/changelog') }
      ]
    },
    {
      text: t.language,
      collapsed: true,
      items: [
        { text: t.types, link: withLocale('/language/types') },
        { text: t.controlFlow, link: withLocale('/language/control-flow') },
        { text: t.asyncAwait, link: withLocale('/language/async-await') },
        { text: t.errors, link: withLocale('/language/errors') }
      ]
    },
    {
      text: t.nativeModules,
      collapsed: true,
      items: [
        { text: t.guideOverview, link: withLocale('/modules/') },
        {
          text: 'rsts:fs',
          collapsed: true,
          items: [
            { text: t.guideOverview, link: withLocale('/modules/fs/') },
            { text: 'readFile', link: withLocale('/modules/fs/read-file') },
            { text: 'writeFile', link: withLocale('/modules/fs/write-file') }
          ]
        },
        {
          text: 'rsts:http',
          collapsed: true,
          items: [
            { text: t.guideOverview, link: withLocale('/modules/http/') }
          ]
        }
      ]
    },
    {
      text: t.tooling,
      collapsed: true,
      items: [
        { text: 'CLI', link: withLocale('/tooling/cli') },
        { text: t.documentation, link: withLocale('/tooling/documentation') },
        { text: t.formatter, link: withLocale('/tooling/formatter') },
        { text: t.linter, link: withLocale('/tooling/linter') },
        { text: t.languageServer, link: withLocale('/tooling/lsp') }
      ]
    },
    {
      text: t.examples,
      collapsed: true,
      items: [
        { text: t.markdownExamples, link: withLocale('/markdown-examples') },
        { text: t.runtimeApiExamples, link: withLocale('/api-examples') }
      ]
    }
  ]
}

const mainSidebar = createMainSidebar('en')
const ptSidebar = createMainSidebar('pt')
const esSidebar = createMainSidebar('es')

export const sidebar: DefaultTheme.Sidebar = {
  '/api-examples': mainSidebar,
  '/es/api-examples': esSidebar,
  '/es/changelog': esSidebar,
  '/es/docs/': esSidebar,
  '/es/language/': esSidebar,
  '/es/markdown-examples': esSidebar,
  '/es/modules/': esSidebar,
  '/es/tooling/': esSidebar,
  '/changelog': mainSidebar,
  '/docs/': mainSidebar,
  '/language/': mainSidebar,
  '/markdown-examples': mainSidebar,
  '/modules/': mainSidebar,
  '/pt/api-examples': ptSidebar,
  '/pt/changelog': ptSidebar,
  '/pt/docs/': ptSidebar,
  '/pt/language/': ptSidebar,
  '/pt/markdown-examples': ptSidebar,
  '/pt/modules/': ptSidebar,
  '/pt/tooling/': ptSidebar,
  '/tooling/': mainSidebar
}

export function createSidebar(locale: DocsLocale): DefaultTheme.Sidebar {
  if (locale === 'pt') {
    return {
      '/pt/api-examples': ptSidebar,
      '/pt/changelog': ptSidebar,
      '/pt/docs/': ptSidebar,
      '/pt/language/': ptSidebar,
      '/pt/markdown-examples': ptSidebar,
      '/pt/modules/': ptSidebar,
      '/pt/tooling/': ptSidebar
    }
  }

  if (locale === 'es') {
    return {
      '/es/api-examples': esSidebar,
      '/es/changelog': esSidebar,
      '/es/docs/': esSidebar,
      '/es/language/': esSidebar,
      '/es/markdown-examples': esSidebar,
      '/es/modules/': esSidebar,
      '/es/tooling/': esSidebar
    }
  }

  return sidebar
}
