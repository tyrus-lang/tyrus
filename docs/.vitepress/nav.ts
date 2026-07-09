import type { DefaultTheme } from 'vitepress'

export const nav: DefaultTheme.NavItem[] = [
  { text: 'Guide', link: '/guide/getting-started' },
  { text: 'Language', link: '/language/types' },
  { text: 'Modules', link: '/modules/' },
  { text: 'Tooling', link: '/tooling/cli' },
  {
    text: 'Versions',
    items: [
      { text: 'v0.1.0 (current)', link: '/' }
    ]
  }
]
