import type { DefaultTheme } from 'vitepress'

type DocsLocale = 'en' | 'pt' | 'es'

const labels: Record<DocsLocale, Record<string, string>> = {
  en: {
    docs: 'Docs',
    guideOverview: 'Overview',
    architecture: 'Architecture',
    configuration: 'Project Configuration',
    environment: 'Environment Variables',
    gettingStarted: 'Getting Started',
    syntaxOverview: 'Syntax Overview',
    changelog: 'Changelog',
    language: 'Language',
    types: 'Types',
    ownership: 'Ownership and Borrowing',
    objects: 'Objects and Interfaces',
    functionsGenerics: 'Functions and Generics',
    collections: 'Collections',
    comments: 'Comments',
    strings: 'Strings',
    controlFlow: 'Control Flow',
    operators: 'Operators',
    patternMatching: 'Pattern Matching',
    switchStatement: 'Switch',
    validators: 'Validator Decorations',
    regexp: 'RegExp',
    asyncAwait: 'Async and Await',
    errors: 'Errors and Diagnostics',
    nativeModules: 'Native Modules',
    tooling: 'Tooling',
    documentation: 'Documentation',
    formatter: 'Formatter',
    linter: 'Linter',
    vscode: 'VS Code',
    languageServer: 'Language Server',
    repl: 'REPL',
    prompts: 'Prompts',
    input: 'input',
    password: 'password',
    confirm: 'confirm',
    select: 'select',
    multiselect: 'multiselect',
    number: 'number',
    integer: 'integer',
    styleText: 'styleText',
    figlet: 'figlet',
    createRouter: 'createRouter',
    httpStatus: 'HttpStatus',
    httpReply: 'HttpReply',
    httpError: 'HttpError',
    encodeUtf8: 'encodeUtf8/decodeUtf8',
    timingSafeEqual: 'timingSafeEqual',
    digest: 'digest',
    hmac: 'hmac',
    cipher: 'cipher',
    rand: 'rand',
    argon2: 'argon2',
    jwt: 'jwt',
    cancel: 'cancel',
    sleep: 'sleep',
    osPlatform: 'platform',
    osArch: 'arch',
    osEol: 'EOL',
    osHostname: 'hostname',
    osRelease: 'release',
    osSystemName: 'systemName',
    osLocale: 'locale',
    osLanguage: 'language',
    osCpus: 'cpus',
    osNetworkInterfaces: 'networkInterfaces',
    osTotalMem: 'totalMem',
    osFreeMem: 'freeMem',
    osUptime: 'uptime',
    osLoadAvg: 'loadAvg',
    osBattery: 'battery',
    osCpuTemp: 'cpuTemp',
    osNotify: 'notify',
    osRequestAttention: 'requestAttention',
    osRevealInFolder: 'revealInFolder',
    osOpenUrl: 'openUrl',
    osTrash: 'trash',
    osClipboardWrite: 'clipboardWrite',
    osClipboardRead: 'clipboardRead',
    osTypes: 'Interfaces / Enums',
    osUserInfo: 'userInfo',
    osUserName: 'userName',
    osWhoami: 'whoami',
    osHomeDir: 'homeDir',
    osCacheDir: 'cacheDir',
    osConfigDir: 'configDir',
    osDataDir: 'dataDir',
    osTempDir: 'tempDir',
    osDesktopDir: 'desktopDir',
    osDocumentsDir: 'documentsDir',
    osAppDataDir: 'appDataDir',
    examples: 'Examples',
    markdownExamples: 'Markdown Examples',
    runtimeApiExamples: 'Runtime API Examples'
  },
  pt: {
    docs: 'Docs',
    guideOverview: 'Visão geral',
    architecture: 'Arquitetura',
    configuration: 'Configuração do projeto',
    environment: 'Variáveis de ambiente',
    gettingStarted: 'Primeiros passos',
    syntaxOverview: 'Visão geral da sintaxe',
    changelog: 'Changelog',
    language: 'Linguagem',
    types: 'Tipos',
    ownership: 'Ownership e borrowing',
    objects: 'Objetos e interfaces',
    functionsGenerics: 'Funções e generics',
    collections: 'Coleções',
    comments: 'Comentários',
    strings: 'Strings',
    controlFlow: 'Fluxo de controle',
    operators: 'Operadores',
    patternMatching: 'Pattern matching',
    switchStatement: 'Switch',
    validators: 'Validator Decorations',
    regexp: 'RegExp',
    asyncAwait: 'Async e Await',
    errors: 'Erros e diagnósticos',
    nativeModules: 'Módulos nativos',
    tooling: 'Ferramentas',
    documentation: 'Documentação',
    formatter: 'Formatador',
    linter: 'Linter',
    vscode: 'VS Code',
    languageServer: 'Language Server',
    repl: 'REPL',
    prompts: 'Prompts',
    input: 'input',
    password: 'password',
    confirm: 'confirm',
    select: 'select',
    multiselect: 'multiselect',
    number: 'number',
    integer: 'integer',
    styleText: 'styleText',
    figlet: 'figlet',
    createRouter: 'createRouter',
    httpStatus: 'HttpStatus',
    httpReply: 'HttpReply',
    httpError: 'HttpError',
    encodeUtf8: 'encodeUtf8/decodeUtf8',
    timingSafeEqual: 'timingSafeEqual',
    digest: 'digest',
    hmac: 'hmac',
    cipher: 'cipher',
    rand: 'rand',
    argon2: 'argon2',
    jwt: 'jwt',
    cancel: 'cancel',
    sleep: 'sleep',
    examples: 'Exemplos',
    markdownExamples: 'Exemplos de Markdown',
    runtimeApiExamples: 'Exemplos da API de Runtime'
  },
  es: {
    docs: 'Docs',
    guideOverview: 'Vista general',
    architecture: 'Arquitectura',
    configuration: 'Configuración del proyecto',
    environment: 'Variables de entorno',
    gettingStarted: 'Primeros pasos',
    syntaxOverview: 'Vista general de la sintaxis',
    changelog: 'Changelog',
    language: 'Lenguaje',
    types: 'Tipos',
    ownership: 'Ownership y borrowing',
    objects: 'Objetos e interfaces',
    functionsGenerics: 'Funciones y generics',
    collections: 'Colecciones',
    comments: 'Comentarios',
    strings: 'Strings',
    controlFlow: 'Flujo de control',
    operators: 'Operadores',
    patternMatching: 'Pattern matching',
    switchStatement: 'Switch',
    validators: 'Validator Decorations',
    regexp: 'RegExp',
    asyncAwait: 'Async y Await',
    errors: 'Errores y diagnósticos',
    nativeModules: 'Módulos nativos',
    tooling: 'Herramientas',
    documentation: 'Documentación',
    formatter: 'Formateador',
    linter: 'Linter',
    vscode: 'VS Code',
    languageServer: 'Language Server',
    repl: 'REPL',
    prompts: 'Prompts',
    input: 'input',
    password: 'password',
    confirm: 'confirm',
    select: 'select',
    multiselect: 'multiselect',
    number: 'number',
    integer: 'integer',
    styleText: 'styleText',
    figlet: 'figlet',
    createRouter: 'createRouter',
    httpStatus: 'HttpStatus',
    httpReply: 'HttpReply',
    httpError: 'HttpError',
    encodeUtf8: 'encodeUtf8/decodeUtf8',
    timingSafeEqual: 'timingSafeEqual',
    digest: 'digest',
    hmac: 'hmac',
    cipher: 'cipher',
    rand: 'rand',
    argon2: 'argon2',
    jwt: 'jwt',
    cancel: 'cancel',
    sleep: 'sleep',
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
        { text: t.architecture, link: withLocale('/docs/architecture') },
        { text: t.configuration, link: withLocale('/docs/configuration') },
        { text: t.environment, link: withLocale('/docs/environment') },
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
        { text: t.ownership, link: withLocale('/language/ownership') },
        { text: t.objects, link: withLocale('/language/objects') },
        { text: t.functionsGenerics, link: withLocale('/language/functions-generics') },
        { text: t.collections, link: withLocale('/language/collections') },
        { text: t.comments, link: withLocale('/language/comments') },
        { text: t.strings, link: withLocale('/language/strings') },
        { text: t.controlFlow, link: withLocale('/language/control-flow') },
        { text: t.operators, link: withLocale('/language/operators') },
        { text: t.patternMatching, link: withLocale('/language/pattern-matching') },
        { text: t.switchStatement, link: withLocale('/language/switch') },
        { text: t.validators, link: withLocale('/language/validators') },
        { text: t.regexp, link: withLocale('/language/regexp') },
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
          text: 'tyrus:fs',
          collapsed: true,
          items: [
            { text: t.guideOverview, link: withLocale('/modules/fs/') },
            { text: 'readFileSync', link: withLocale('/modules/fs/read-file') },
            { text: 'writeFileSync', link: withLocale('/modules/fs/write-file') }
          ]
        },
        {
          text: 'tyrus:os',
          collapsed: true,
          items: [
            { text: t.guideOverview, link: withLocale('/modules/os/') },
            { text: t.osPlatform, link: withLocale('/modules/os/platform') },
            { text: t.osArch, link: withLocale('/modules/os/arch') },
            { text: t.osEol, link: withLocale('/modules/os/eol') },
            { text: t.osHostname, link: withLocale('/modules/os/hostname') },
            { text: t.osRelease, link: withLocale('/modules/os/release') },
            { text: t.osSystemName, link: withLocale('/modules/os/system-name') },
            { text: t.osLocale, link: withLocale('/modules/os/locale') },
            { text: t.osLanguage, link: withLocale('/modules/os/language') },
            { text: t.osUserInfo, link: withLocale('/modules/os/user-info') },
            { text: t.osUserName, link: withLocale('/modules/os/user-name') },
            { text: t.osWhoami, link: withLocale('/modules/os/whoami') },
            { text: t.osHomeDir, link: withLocale('/modules/os/home-dir') },
            { text: t.osCacheDir, link: withLocale('/modules/os/cache-dir') },
            { text: t.osConfigDir, link: withLocale('/modules/os/config-dir') },
            { text: t.osDataDir, link: withLocale('/modules/os/data-dir') },
            { text: t.osTempDir, link: withLocale('/modules/os/temp-dir') },
            { text: t.osDesktopDir, link: withLocale('/modules/os/desktop-dir') },
            { text: t.osDocumentsDir, link: withLocale('/modules/os/documents-dir') },
            { text: t.osAppDataDir, link: withLocale('/modules/os/app-data-dir') },
            { text: t.osCpus, link: withLocale('/modules/os/cpus') },
            { text: t.osTotalMem, link: withLocale('/modules/os/total-mem') },
            { text: t.osFreeMem, link: withLocale('/modules/os/free-mem') },
            { text: t.osUptime, link: withLocale('/modules/os/uptime') },
            { text: t.osLoadAvg, link: withLocale('/modules/os/load-avg') },
            { text: t.osBattery, link: withLocale('/modules/os/battery') },
            { text: t.osCpuTemp, link: withLocale('/modules/os/cpu-temp') },
            { text: t.osNetworkInterfaces, link: withLocale('/modules/os/network-interfaces') },
            { text: t.osNotify, link: withLocale('/modules/os/notify') },
            { text: t.osRequestAttention, link: withLocale('/modules/os/request-attention') },
            { text: t.osRevealInFolder, link: withLocale('/modules/os/reveal-in-folder') },
            { text: t.osOpenUrl, link: withLocale('/modules/os/open-url') },
            { text: t.osTrash, link: withLocale('/modules/os/trash') },
            { text: t.osClipboardWrite, link: withLocale('/modules/os/clipboard-write') },
            { text: t.osClipboardRead, link: withLocale('/modules/os/clipboard-read') },
            { text: t.osTypes, link: withLocale('/modules/os/types') }
          ]
        },
        {
          text: 'tyrus:http',
          collapsed: true,
          items: [
            { text: t.guideOverview, link: withLocale('/modules/http/') },
            { text: t.createRouter, link: withLocale('/modules/http/create-router') },
            { text: t.httpStatus, link: withLocale('/modules/http/http-status') },
            { text: t.httpReply, link: withLocale('/modules/http/http-reply') },
            { text: t.httpError, link: withLocale('/modules/http/http-error') }
          ]
        },
        {
          text: 'tyrus:cli',
          collapsed: true,
          items: [
            { text: t.guideOverview, link: withLocale('/modules/cli/') },
            { text: t.input, link: withLocale('/modules/cli/input') },
            { text: t.password, link: withLocale('/modules/cli/password') },
            { text: t.confirm, link: withLocale('/modules/cli/confirm') },
            { text: t.select, link: withLocale('/modules/cli/select') },
            { text: t.multiselect, link: withLocale('/modules/cli/multiselect') },
            { text: t.number, link: withLocale('/modules/cli/number') },
            { text: t.integer, link: withLocale('/modules/cli/integer') }
          ]
        },
        {
          text: 'tyrus:utils',
          collapsed: true,
          items: [
            { text: t.guideOverview, link: withLocale('/modules/utils/') },
            { text: t.styleText, link: withLocale('/modules/utils/style-text') },
            { text: t.figlet, link: withLocale('/modules/utils/figlet') }
          ]
        },
        {
          text: 'tyrus:crypto',
          collapsed: true,
          items: [
            { text: t.guideOverview, link: withLocale('/modules/crypto/') },
            { text: t.encodeUtf8, link: withLocale('/modules/crypto/encode-utf8') },
            { text: t.timingSafeEqual, link: withLocale('/modules/crypto/timing-safe-equal') },
            { text: t.digest, link: withLocale('/modules/crypto/digest') },
            { text: t.hmac, link: withLocale('/modules/crypto/hmac') },
            { text: t.cipher, link: withLocale('/modules/crypto/cipher') },
            { text: t.rand, link: withLocale('/modules/crypto/rand') },
            { text: t.argon2, link: withLocale('/modules/crypto/argon2') },
            { text: t.jwt, link: withLocale('/modules/crypto/jwt') }
          ]
        },
        {
          text: 'tyrus:tasks',
          collapsed: true,
          items: [
            { text: t.guideOverview, link: withLocale('/modules/tasks/') },
            { text: t.cancel, link: withLocale('/modules/tasks/cancel') },
            { text: t.sleep, link: withLocale('/modules/tasks/sleep') }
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
        { text: t.vscode, link: withLocale('/tooling/vscode') },
        { text: t.languageServer, link: withLocale('/tooling/lsp') },
        { text: t.repl, link: withLocale('/tooling/repl') }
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
