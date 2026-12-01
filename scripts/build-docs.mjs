import { spawn } from 'node:child_process'
import { readFileSync } from 'node:fs'
import { copyFile, mkdir, mkdtemp, readFile, readdir, rm, stat, symlink, writeFile } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const rootDir = resolve(dirname(fileURLToPath(import.meta.url)), '..')
const docsDir = join(rootDir, 'docs')
const distDir = join(docsDir, '.vitepress', 'dist')
const versionsFile = join(docsDir, '.vitepress', 'versions.ts')
const vitepressBin = join(rootDir, 'node_modules', '.bin', process.platform === 'win32' ? 'vitepress.cmd' : 'vitepress')
const latestDocsTag = readFileSync(versionsFile, 'utf8').match(/latestDocsVersion[\s\S]*?tag:\s*'([^']+)'/)?.[1]

if (!latestDocsTag) throw new Error('Could not determine the current documentation version.')

function run(command, args, options = {}) {
  return new Promise((resolveRun, rejectRun) => {
    const child = spawn(command, args, {
      cwd: rootDir,
      stdio: 'inherit',
      ...options
    })

    child.on('error', rejectRun)
    child.on('close', (code) => {
      if (code === 0) {
        resolveRun()
        return
      }

      rejectRun(new Error(`${command} ${args.join(' ')} exited with status ${code}`))
    })
  })
}

async function tagExists(tag) {
  try {
    await run('git', ['rev-parse', '--verify', `refs/tags/${tag}`], { stdio: 'ignore' })
    return true
  } catch {
    return false
  }
}

async function readPreviousVersions() {
  const source = await readFile(versionsFile, 'utf8')
  const tags = [...source.matchAll(/tag:\s*'([^']+)'/g)]

  return tags.flatMap((match, index) => {
    const start = match.index + match[0].length
    const end = tags[index + 1]?.index ?? source.length
    const versionEntry = source.slice(start, end)

    return /current:\s*false/.test(versionEntry) ? [match[1]] : []
  })
}

async function directoryExists(path) {
  try {
    return (await stat(path)).isDirectory()
  } catch {
    return false
  }
}

async function fixArchivedVersionLinks(directory, tag, outputRoot = directory) {
  const entries = await readdir(directory, { withFileTypes: true })

  for (const entry of entries) {
    const path = join(directory, entry.name)
    if (entry.isDirectory()) {
      await fixArchivedVersionLinks(path, tag, outputRoot)
      continue
    }
    if (!entry.isFile() || !entry.name.endsWith('.html')) continue

    const relativePath = path.slice(outputRoot.length + 1).replaceAll('\\', '/')
    const locale = relativePath.startsWith('pt/') ? 'pt' : relativePath.startsWith('es/') ? 'es' : 'en'
    const localePath = locale === 'en' ? '/' : `/${locale}/`
    const html = await readFile(path, 'utf8')
    const updated = html.replace(/<a\b([^>]*\bhref="[^"]*"[^>]*)>([\s\S]*?)<\/a>/g, (anchor, attributes, contents) => {
      const label = contents.replace(/<[^>]*>/g, '').replaceAll('&amp;', '&').trim()
      let href

      if (label === latestDocsTag) href = localePath
      else if (label === archivedCurrentLabel(tag, locale)) href = `/${tag}/${localePath === '/' ? '' : `${locale}/`}`
      else return anchor

      return `<a${attributes.replace(/\bhref="[^"]*"/, `href="${href}"`)}>${contents}</a>`
    })

    if (updated !== html) await writeFile(path, updated)
  }
}

function archivedCurrentLabel(tag, locale) {
  const suffix = { en: 'current', pt: 'atual', es: 'actual' }[locale]
  return `${tag} (${suffix})`
}

async function buildCurrentDocs() {
  await run(vitepressBin, ['build', 'docs'])
}

async function archiveTag(tag, archivePath) {
  const paths = [
    'docs',
    'package.json',
    'package-lock.json',
    'editors/vscode/syntaxes/tyrus.tmLanguage.json'
  ]

  await run('git', ['archive', '--format=tar', `--output=${archivePath}`, tag, ...paths])
}

async function buildArchivedDocs(tag) {
  if (!await tagExists(tag)) {
    throw new Error(`Configured documentation tag does not exist: ${tag}`)
  }

  const tempDir = await mkdtemp(join(tmpdir(), `tyrus-docs-${tag}-`))

  try {
    const archivePath = join(tempDir, `${tag}.tar`)
    const worktreeDir = join(tempDir, 'worktree')
    await archiveTag(tag, archivePath)
    await mkdir(worktreeDir, { recursive: true })
    await run('tar', ['-xf', archivePath, '-C', worktreeDir])
    await symlink(
      join(rootDir, 'node_modules'),
      join(worktreeDir, 'node_modules'),
      process.platform === 'win32' ? 'junction' : 'dir'
    )

    if (!await directoryExists(join(worktreeDir, 'docs'))) {
      throw new Error(`Configured documentation tag does not contain docs/: ${tag}`)
    }

    const archivedVitePressDir = join(worktreeDir, 'docs', '.vitepress')
    await copyFile(join(docsDir, '.vitepress', 'nav.ts'), join(archivedVitePressDir, 'nav.ts'))
    await copyFile(versionsFile, join(archivedVitePressDir, 'versions.ts'))

    await run(
      vitepressBin,
      ['build', 'docs', '--base', `/${tag}/`, '--outDir', join(distDir, tag)],
      {
        cwd: worktreeDir,
        env: { ...process.env, TYRUS_DOCS_CURRENT_TAG: tag }
      }
    )
    await fixArchivedVersionLinks(join(distDir, tag), tag)
  } finally {
    await rm(tempDir, { force: true, recursive: true })
  }
}

const previousVersions = await readPreviousVersions()

await buildCurrentDocs()

for (const tag of previousVersions) {
  await buildArchivedDocs(tag)
}

await run(process.execPath, ['docs/scripts/postbuild.js'])
