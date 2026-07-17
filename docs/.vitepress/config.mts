import { defineConfig } from 'vitepress'
import type { LanguageRegistration, ShikiTransformer } from 'shiki'
import { createNav, nav } from './nav'
import { createSidebar, sidebar } from './sidebars'
import tyrusGrammarJson from '../../editors/vscode/syntaxes/tyrus.tmLanguage.json'

const tyrusGrammar = tyrusGrammarJson as unknown as LanguageRegistration

const logo = { src: '/tyrus-logo.png', alt: 'tyrus' }

const isDecorated = (token: { htmlStyle?: Record<string, string> }) =>
  Object.entries(token.htmlStyle ?? {}).some(
    ([property, value]) => property.endsWith('text-decoration') && value !== 'inherit' && value !== 'none'
  )

const splitDecoratedIndent: ShikiTransformer = {
  name: 'tyrus:split-decorated-indent',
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

export default defineConfig({
  title: 'Tyrus',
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
    ['link', { rel: 'stylesheet', href: '/theme/style.css' }],
    ['link', { rel: 'icon', type: 'image/png', href: '/favicon.png' }],
    ['meta', { property: 'og:type', content: 'website' }],
    ['meta', { property: 'og:title', content: 'tyrus - TypeScript syntax. Rust semantics.' }],
    ['meta', { property: 'og:description', content: 'A native language for reliable backend systems.' }],
    ['meta', { property: 'og:image', content: 'https://tyrus.dev/og-image.svg' }],
    ['meta', { name: 'twitter:card', content: 'summary_large_image' }],
    ['meta', { name: 'twitter:image', content: 'https://tyrus.dev/og-image.svg' }]
  ],
  markdown: {
    theme: {
      light: 'light-plus',
      dark: 'monokai'
    },
    languages: ['typescript', 'javascript', 'bash', 'markdown', tyrusGrammar],
    languageLabel: {
      tyrus: 'tyrus'
    },
    codeTransformers: [splitDecoratedIndent],
    defaultHighlightLang: 'typescript'
  },
  themeConfig: {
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
      { icon: 'github', link: 'https://github.com/titenq/tyrus' }
    ],

    outline: {
      level: [2, 3],
      label: 'On this page'
    }
  }
})
