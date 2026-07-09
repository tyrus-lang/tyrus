import type { DefaultTheme } from 'vitepress'
import { createVersionItems, type DocsLocale } from './versions'

const labels: Record<DocsLocale, Record<string, string>> = {
  en: {
    guide: 'Guide',
    language: 'Language',
    modules: 'Modules',
    tooling: 'Tooling',
    versions: 'Versions'
  },
  pt: {
    guide: 'Guia',
    language: 'Linguagem',
    modules: 'Módulos',
    tooling: 'Ferramentas',
    versions: 'Versões'
  },
  es: {
    guide: 'Guía',
    language: 'Lenguaje',
    modules: 'Módulos',
    tooling: 'Herramientas',
    versions: 'Versiones'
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
      items: createVersionItems(locale)
    }
  ]
}

export const nav = createNav('en')
