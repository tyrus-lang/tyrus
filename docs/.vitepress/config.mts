import { defineConfig } from 'vitepress'
import type { ShikiTransformer } from 'shiki'
import { createNav, nav } from './nav'
import { createSidebar, sidebar } from './sidebars'
import rstsGrammar from '../../editors/vscode/syntaxes/rsts.tmLanguage.json'

const logo = { src: '/rsts-logo.png', alt: 'rsts' }

const isDecorated = (token: { htmlStyle?: Record<string, string> }) =>
  Object.entries(token.htmlStyle ?? {}).some(
    ([property, value]) => property.endsWith('text-decoration') && value !== 'inherit' && value !== 'none'
  )

/**
 * Shiki merges a whitespace-only token into the token that follows it. It skips tokens carrying an
 * underline, but only by inspecting `fontStyle`, which dual themes leave unset because decorations
 * live in per-theme CSS variables instead. The leading space of an underlined type name therefore
 * inherits the underline. Undo the merge: the `tokens` hook runs after `mergeWhitespaceTokens`.
 */
const splitDecoratedIndent: ShikiTransformer = {
  name: 'rsts:split-decorated-indent',
  tokens(lines) {
    return lines.map((line) =>
      line.flatMap((token) => {
        const split = /^(\s+)(\S[\s\S]*)$/.exec(token.content)
        if (!split || !isDecorated(token)) return [token]

        const [, whitespace, rest] = split
        return [
          { content: whitespace, offset: token.offset },
          { ...token, content: rest, offset: token.offset + whitespace.length }
        ]
      })
    )
  }
}

const searchTranslations = {
  en: {
    button: {
      buttonText: 'Search',
      buttonAriaLabel: 'Search documentation'
    },
    modal: {
      noResultsText: 'No results for',
      resetButtonTitle: 'Clear search',
      displayDetails: 'Display detailed list',
      footer: {
        selectText: 'to select',
        navigateText: 'to navigate',
        closeText: 'to close'
      }
    }
  },
  pt: {
    button: {
      buttonText: 'Buscar',
      buttonAriaLabel: 'Buscar na documentação'
    },
    modal: {
      noResultsText: 'Nenhum resultado para',
      resetButtonTitle: 'Limpar busca',
      displayDetails: 'Exibir lista detalhada',
      footer: {
        selectText: 'para selecionar',
        navigateText: 'para navegar',
        closeText: 'para fechar'
      }
    }
  },
  es: {
    button: {
      buttonText: 'Buscar',
      buttonAriaLabel: 'Buscar en la documentación'
    },
    modal: {
      noResultsText: 'Sin resultados para',
      resetButtonTitle: 'Limpiar búsqueda',
      displayDetails: 'Mostrar lista detallada',
      footer: {
        selectText: 'para seleccionar',
        navigateText: 'para navegar',
        closeText: 'para cerrar'
      }
    }
  }
}

// https://vitepress.dev/reference/site-config
export default defineConfig({
  title: 'rsts',
  description: 'TypeScript syntax. Rust semantics.',
  cleanUrls: true,
  ignoreDeadLinks: false,
  appearance: 'dark',
  locales: {
    root: {
      label: 'English',
      lang: 'en-US'
    },
    pt: {
      label: 'Brazilian Portuguese',
      lang: 'pt-BR',
      link: '/pt/',
      themeConfig: {
        nav: createNav('pt'),
        sidebar: createSidebar('pt'),
        outline: {
          level: [2, 3],
          label: 'Nesta página'
        }
      }
    },
    es: {
      label: 'Spanish',
      lang: 'es',
      link: '/es/',
      themeConfig: {
        nav: createNav('es'),
        sidebar: createSidebar('es'),
        outline: {
          level: [2, 3],
          label: 'En esta página'
        }
      }
    }
  },
  head: [
    ['link', { rel: 'icon', type: 'image/png', href: '/favicon.png' }],
    ['meta', { property: 'og:type', content: 'website' }],
    ['meta', { property: 'og:title', content: 'rsts - TypeScript syntax. Rust semantics.' }],
    ['meta', { property: 'og:description', content: 'A native language for reliable backend systems.' }],
    ['meta', { property: 'og:image', content: 'https://rsts.dev/og-image.svg' }],
    ['meta', { name: 'twitter:card', content: 'summary_large_image' }],
    ['meta', { name: 'twitter:image', content: 'https://rsts.dev/og-image.svg' }]
  ],
  markdown: {
    theme: {
      light: 'light-plus',
      dark: 'monokai'
    },
    languages: [
      'typescript',
      'javascript',
      'bash',
      'markdown',
      {
        ...rstsGrammar,
        id: 'rsts'
      }
    ],
    languageLabel: {
      rsts: 'rsts'
    },
    codeTransformers: [splitDecoratedIndent],
    defaultHighlightLang: 'typescript'
  },
  themeConfig: {
    // https://vitepress.dev/reference/default-theme-config
    logo,
    nav,
    sidebar,
    search: {
      provider: 'local',
      options: {
        detailedView: true,
        translations: searchTranslations.en,
        locales: {
          root: {
            translations: searchTranslations.en
          },
          pt: {
            translations: searchTranslations.pt
          },
          es: {
            translations: searchTranslations.es
          }
        }
      }
    },

    socialLinks: [
      { icon: 'github', link: 'https://github.com/titenq/rsts' }
    ],

    outline: {
      level: [2, 3],
      label: 'On this page'
    }
  }
})
