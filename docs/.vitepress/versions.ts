import type { DefaultTheme } from 'vitepress'

export type DocsLocale = 'en' | 'pt' | 'es'

export interface DocsVersion {
  tag: string
  label: Record<DocsLocale, string>
  link: Record<DocsLocale, string>
  current: boolean
}

export const latestDocsVersion: DocsVersion = {
  tag: 'v0.2.0',
  label: {
    en: 'v0.2.0 (current)',
    pt: 'v0.2.0 (atual)',
    es: 'v0.2.0 (actual)'
  },
  link: {
    en: '/',
    pt: '/pt/',
    es: '/es/'
  },
  current: true
}

export const previousDocsVersions: DocsVersion[] = [
  {
    tag: 'v0.1.0',
    label: {
      en: 'v0.1.0',
      pt: 'v0.1.0',
      es: 'v0.1.0'
    },
    link: {
      en: '/v0.1.0/',
      pt: '/v0.1.0/pt/',
      es: '/v0.1.0/es/'
    },
    current: false
  }
]

export const docsVersions: DocsVersion[] = [
  latestDocsVersion,
  ...previousDocsVersions
]

export function currentDocsVersionTag(): string {
  return process.env.TYRUS_DOCS_CURRENT_TAG ?? latestDocsVersion.tag
}

function createRuntimeVersionLink(path: string): DefaultTheme.NavItemWithLink['link'] {
  // VitePress serializes nav callbacks, so embed the URL instead of capturing it in a closure.
  const source = `return () => {
    const path = ${JSON.stringify(path)}
    return typeof window === 'undefined'
      ? path
      : new URL(path, window.location.origin).toString()
  }`

  return new Function(source)() as DefaultTheme.NavItemWithLink['link']
}

export function createVersionItems(locale: DocsLocale): DefaultTheme.NavItemWithLink[] {
  const currentTag = currentDocsVersionTag()
  const currentLabel = {
    en: 'current',
    pt: 'atual',
    es: 'actual'
  }[locale]

  return docsVersions.map((version) => {
    const label = version.label[locale].replace(/\s+\((current|atual|actual)\)$/, '')
    const isCurrent = version.tag === currentTag

    return {
      text: isCurrent ? `${label} (${currentLabel})` : label,
      link: createRuntimeVersionLink(version.link[locale]),
      // Versioned pages are static HTML outside the current VitePress route table.
      target: '_blank',
      activeMatch: isCurrent ? '/__current-version-is-selected-from-the-menu-only__' : version.link[locale]
    }
  })
}
