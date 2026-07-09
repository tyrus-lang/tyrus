import type { DefaultTheme } from 'vitepress'

const mainSidebar: DefaultTheme.SidebarItem[] = [
  {
    text: 'Guide',
    collapsed: false,
    items: [
      { text: 'Overview', link: '/guide/' },
      { text: 'Getting Started', link: '/guide/getting-started' },
      { text: 'Syntax Overview', link: '/guide/syntax' }
    ]
  },
  {
    text: 'Language',
    collapsed: false,
    items: [
      { text: 'Types', link: '/language/types' },
      { text: 'Control Flow', link: '/language/control-flow' },
      { text: 'Async and Await', link: '/language/async-await' },
      { text: 'Errors and Diagnostics', link: '/language/errors' }
    ]
  },
  {
    text: 'Native Modules',
    collapsed: false,
    items: [
      { text: 'Overview', link: '/modules/' },
      {
        text: 'rsts:fs',
        collapsed: true,
        items: [
          { text: 'Overview', link: '/modules/fs/' },
          { text: 'readFile', link: '/modules/fs/read-file' },
          { text: 'writeFile', link: '/modules/fs/write-file' }
        ]
      },
      {
        text: 'rsts:http',
        collapsed: true,
        items: [
          { text: 'Overview', link: '/modules/http/' }
        ]
      }
    ]
  },
  {
    text: 'Tooling',
    collapsed: false,
    items: [
      { text: 'CLI', link: '/tooling/cli' },
      { text: 'Formatter', link: '/tooling/formatter' },
      { text: 'Language Server', link: '/tooling/lsp' }
    ]
  },
  {
    text: 'Examples',
    collapsed: true,
    items: [
      { text: 'Markdown Examples', link: '/markdown-examples' },
      { text: 'Runtime API Examples', link: '/api-examples' }
    ]
  }
]

export const sidebar: DefaultTheme.Sidebar = {
  '/api-examples': mainSidebar,
  '/guide/': mainSidebar,
  '/language/': mainSidebar,
  '/markdown-examples': mainSidebar,
  '/modules/': mainSidebar,
  '/tooling/': mainSidebar
}
