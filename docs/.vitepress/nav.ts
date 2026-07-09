import type { DefaultTheme } from 'vitepress'

type DocsLocale = 'en' | 'pt' | 'es'

const labels: Record<DocsLocale, Record<string, string>> = {
  en: {
    guide: 'Guide',
    language: 'Language',
    modules: 'Modules',
    tooling: 'Tooling',
    versions: 'Versions',
    current: 'v0.1.0 (current)'
  },
  pt: {
    guide: 'Guia',
    language: 'Linguagem',
    modules: 'Módulos',
    tooling: 'Ferramentas',
    versions: 'Versões',
    current: 'v0.1.0 (atual)'
  },
  es: {
    guide: 'Guía',
    language: 'Lenguaje',
    modules: 'Módulos',
    tooling: 'Herramientas',
    versions: 'Versiones',
    current: 'v0.1.0 (actual)'
  }
}

export function createNav(locale: DocsLocale): DefaultTheme.NavItem[] {
  const t = labels[locale]
  const withLocale = (path: string) => locale === 'en' ? path : `/${locale}${path}`

  return [
    { text: t.guide, link: withLocale('/guide/getting-started') },
    { text: t.language, link: withLocale('/language/types') },
    { text: t.modules, link: withLocale('/modules/') },
    { text: t.tooling, link: withLocale('/tooling/cli') },
    {
      text: t.versions,
      items: [
        { text: t.current, link: locale === 'en' ? '/' : `/${locale}/` }
      ]
    }
  ]
}

export const nav = createNav('en')
