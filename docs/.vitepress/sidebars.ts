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
    encodeUtf8: 'encodeUtf8 / decodeUtf8',
    timingSafeEqual: 'timingSafeEqual',
    digest: 'digest',
    hmac: 'hmac',
    cipher: 'cipher',
    rand: 'rand',
    argon2: 'argon2',
    jwt: 'jwt',
    cancel: 'cancel',
    sleep: 'sleep',
    examples: 'Examples',
    markdownExamples: 'Markdown Examples',
    runtimeApiExamples: 'Runtime API Examples',
    unionFind: 'UnionFind',
    binaryHeap: 'BinaryHeap',
    counter: 'Counter',
    deque: 'Deque',
    fenwickTree: 'FenwickTree',
    segmentTree: 'SegmentTree',
    sparseTable: 'SparseTable',
    segmentTreeLazy: 'SegmentTreeLazy',
    bitSet: 'BitSet',
    trie: 'Trie',
    suffixArray: 'suffixArray',
    suffixTree: 'suffixTree',
    lca: 'lcaBinaryLifting',
    hld: 'heavyLightDecomposition',
    linkedList: 'LinkedList',
    doubleLinkedList: 'DoubleLinkedList',
    sortedSet: 'SortedSet',
    sortedMap: 'SortedMap',
    avlTree: 'AvlTree',
    redBlackTree: 'RedBlackTree',
    splayTree: 'SplayTree',
    treap: 'Treap'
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
    encodeUtf8: 'encodeUtf8 / decodeUtf8',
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
    runtimeApiExamples: 'Exemplos da API de Runtime',
    unionFind: 'UnionFind',
    binaryHeap: 'BinaryHeap',
    counter: 'Counter',
    deque: 'Deque',
    fenwickTree: 'FenwickTree',
    segmentTree: 'SegmentTree',
    sparseTable: 'SparseTable',
    segmentTreeLazy: 'SegmentTreeLazy',
    bitSet: 'BitSet',
    trie: 'Trie',
    suffixArray: 'suffixArray',
    suffixTree: 'suffixTree',
    lca: 'lcaBinaryLifting',
    hld: 'heavyLightDecomposition',
    linkedList: 'LinkedList',
    doubleLinkedList: 'DoubleLinkedList',
    sortedSet: 'SortedSet',
    sortedMap: 'SortedMap',
    avlTree: 'AvlTree',
    redBlackTree: 'RedBlackTree',
    splayTree: 'SplayTree',
    treap: 'Treap'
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
    encodeUtf8: 'encodeUtf8 / decodeUtf8',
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
    runtimeApiExamples: 'Ejemplos de la API de Runtime',
    unionFind: 'UnionFind',
    binaryHeap: 'BinaryHeap',
    counter: 'Counter',
    deque: 'Deque',
    fenwickTree: 'FenwickTree',
    segmentTree: 'SegmentTree',
    sparseTable: 'SparseTable',
    segmentTreeLazy: 'SegmentTreeLazy',
    bitSet: 'BitSet',
    trie: 'Trie',
    suffixArray: 'suffixArray',
    suffixTree: 'suffixTree',
    lca: 'lcaBinaryLifting',
    hld: 'heavyLightDecomposition',
    linkedList: 'LinkedList',
    doubleLinkedList: 'DoubleLinkedList',
    sortedSet: 'SortedSet',
    sortedMap: 'SortedMap',
    avlTree: 'AvlTree',
    redBlackTree: 'RedBlackTree',
    splayTree: 'SplayTree',
    treap: 'Treap'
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
        },
        {
          text: 'tyrus:algorithm',
          collapsed: true,
          items: [
            { text: t.guideOverview, link: withLocale('/modules/algorithm/') },
            { text: t.unionFind, link: withLocale('/modules/algorithm/union-find') },
            { text: t.binaryHeap, link: withLocale('/modules/algorithm/binary-heap') },
            { text: t.counter, link: withLocale('/modules/algorithm/counter') },
            { text: t.deque, link: withLocale('/modules/algorithm/deque') },
            { text: t.fenwickTree, link: withLocale('/modules/algorithm/fenwick-tree') },
            { text: t.segmentTree, link: withLocale('/modules/algorithm/segment-tree') },
            { text: t.sparseTable, link: withLocale('/modules/algorithm/sparse-table') },
            { text: t.segmentTreeLazy, link: withLocale('/modules/algorithm/segment-tree-lazy') },
            { text: t.bitSet, link: withLocale('/modules/algorithm/bit-set') },
            { text: t.trie, link: withLocale('/modules/algorithm/trie') },
            { text: t.suffixArray, link: withLocale('/modules/algorithm/suffix-array') },
            { text: t.suffixTree, link: withLocale('/modules/algorithm/suffix-tree') },
            { text: t.lca, link: withLocale('/modules/algorithm/lca') },
            { text: t.hld, link: withLocale('/modules/algorithm/hld') },
            { text: t.linkedList, link: withLocale('/modules/algorithm/linked-list') },
            { text: t.doubleLinkedList, link: withLocale('/modules/algorithm/double-linked-list') },
            { text: t.avlTree, link: withLocale('/modules/algorithm/avl-tree') },
            { text: t.redBlackTree, link: withLocale('/modules/algorithm/red-black-tree') },
            { text: t.splayTree, link: withLocale('/modules/algorithm/splay-tree') },
            { text: t.treap, link: withLocale('/modules/algorithm/treap') },
            { text: t.sortedSet, link: withLocale('/modules/algorithm/sorted-set') },
            { text: t.sortedMap, link: withLocale('/modules/algorithm/sorted-map') }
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
