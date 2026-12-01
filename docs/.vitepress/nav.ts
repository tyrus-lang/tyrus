import type { DefaultTheme } from 'vitepress'
import { createVersionItems, currentDocsVersionTag, type DocsLocale } from './versions'

const labels: Record<DocsLocale, string> = {
  en: 'Docs',
  pt: 'Docs',
  es: 'Docs'
}

export function createNav(locale: DocsLocale): DefaultTheme.NavItem[] {
  const docsLabel = labels[locale]
  const withLocale = (path: string) => locale === 'en' ? path : `/${locale}${path}`

  return [
    { text: docsLabel, link: withLocale('/docs/getting-started') },
    {
      text: currentDocsVersionTag(),
      items: createVersionItems(locale)
    }
  ]
}

export const nav = createNav('en')
