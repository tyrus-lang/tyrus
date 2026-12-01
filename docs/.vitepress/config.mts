import { readFile } from 'node:fs/promises'
import { extname, join, resolve, sep } from 'node:path'
import { fileURLToPath } from 'node:url'
import { defineConfig } from 'vitepress'
import type { Plugin } from 'vite'
import type { LanguageRegistration, ShikiTransformer } from 'shiki'
import dotenvGrammar from 'shiki/langs/dotenv.mjs'
import { createNav, nav } from './nav'
import { createSidebar, sidebar } from './sidebars'
import { previousDocsVersions } from './versions'
import tyrusGrammarJson from '../../editors/vscode/syntaxes/tyrus.tmLanguage.json'

const archivedDocsDist = fileURLToPath(new URL('./dist', import.meta.url))
const archivedDocsContentTypes: Record<string, string> = {
  '.css': 'text/css; charset=utf-8',
  '.html': 'text/html; charset=utf-8',
  '.ico': 'image/x-icon',
  '.jpeg': 'image/jpeg',
  '.jpg': 'image/jpeg',
  '.js': 'text/javascript; charset=utf-8',
  '.mjs': 'text/javascript; charset=utf-8',
  '.json': 'application/json; charset=utf-8',
  '.png': 'image/png',
  '.svg': 'image/svg+xml',
  '.webp': 'image/webp',
  '.woff': 'font/woff',
  '.woff2': 'font/woff2',
  '.xml': 'application/xml; charset=utf-8'
}

function archivedDocsDevPlugin(): Plugin {
  return {
    name: 'tyrus-archived-docs-dev',
    configureServer(server) {
      server.middlewares.use((request, response, next) => {
        void (async () => {
          try {
            const pathname = new URL(request.url ?? '/', 'http://localhost').pathname
            const version = previousDocsVersions.find(({ tag }) => pathname === `/${tag}` || pathname.startsWith(`/${tag}/`))
            if (!version) {
              next()
              return
            }

            const prefix = `/${version.tag}/`
            const relativePath = decodeURIComponent(pathname === `/${version.tag}` ? '' : pathname.slice(prefix.length))
            const versionRoot = resolve(archivedDocsDist, version.tag)
            const requestedPath = relativePath.endsWith('/') || relativePath === ''
              ? join(relativePath, 'index.html')
              : relativePath
            const candidates = extname(requestedPath)
              ? [resolve(versionRoot, requestedPath)]
              : [resolve(versionRoot, `${requestedPath}.html`), resolve(versionRoot, requestedPath, 'index.html')]

            for (const candidate of candidates) {
              if (candidate !== versionRoot && !candidate.startsWith(`${versionRoot}${sep}`)) continue
              try {
                const content = await readFile(candidate)
                response.statusCode = 200
                response.setHeader('Content-Type', archivedDocsContentTypes[extname(candidate)] ?? 'application/octet-stream')
                response.end(content)
                return
              } catch (error) {
                if ((error as NodeJS.ErrnoException).code !== 'ENOENT') throw error
              }
            }

            next()
          } catch (error) {
            next(error)
          }
        })()
      })
    }
  }
}

const tyrusGrammar = {
  ...tyrusGrammarJson,
  aliases: ['tyr']
} as unknown as LanguageRegistration
const envGrammar = {
  ...dotenvGrammar[0],
  aliases: ['env']
} as LanguageRegistration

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
  base: '/',
  vite: {
    plugins: [archivedDocsDevPlugin()]
  },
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
    ['meta', { property: 'og:site_name', content: 'Tyrus' }],
    ['meta', { property: 'og:url', content: 'https://tyruslang.org/' }],
    ['meta', { property: 'og:title', content: 'Tyrus - TypeScript syntax Rust semantics' }],
    ['meta', { property: 'og:description', content: 'A programming language made for devs' }],
    ['meta', { property: 'og:image', content: 'https://tyruslang.org/tyrus-1200x630-compress.png' }],
    ['meta', { property: 'og:image:type', content: 'image/png' }],
    ['meta', { property: 'og:image:width', content: '1200' }],
    ['meta', { property: 'og:image:height', content: '630' }],
    ['meta', { property: 'og:image:alt', content: 'Tyrus - TypeScript syntax Rust semantics' }],
    ['meta', { name: 'twitter:card', content: 'summary_large_image' }],
    ['meta', { name: 'twitter:title', content: 'Tyrus - TypeScript syntax Rust semantics' }],
    ['meta', { name: 'twitter:description', content: 'A programming language made for devs' }],
    ['meta', { name: 'twitter:image', content: 'https://tyruslang.org/tyrus-1200x630-compress.png' }],
    ['meta', { name: 'twitter:image:alt', content: 'Tyrus - TypeScript syntax Rust semantics' }]
  ],
  markdown: {
    theme: {
      light: 'light-plus',
      dark: 'monokai'
    },
    languages: ['typescript', 'javascript', 'bash', 'markdown', tyrusGrammar, envGrammar],
    languageLabel: {
      tyr: 'tyr',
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
      { icon: 'github', link: 'https://github.com/tyrus-lang/tyrus' },
      {
        icon: {
          svg: '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="currentColor" d="m21.198 3.08l-18.6 7.16c-1.29.5-1.27 1.22-.23 1.53l4.77 1.49l11.04-6.93c.52-.31 1-.14.61.2l-8.93 8.05h-.01l-.01.01l-.35 4.98c.51 0 .73-.23 1.01-.5l2.43-2.37l5.05 3.71c.93.51 1.6.25 1.84-.87l3.33-15.63c.33-1.34-.51-1.96-1.37-1.59z"/></svg>'
        },
        link: 'https://t.me/tyrus'
      }
    ],

    outline: {
      level: [2, 3],
      label: 'On this page'
    }
  }
})
