import { execSync } from 'child_process';
import fs from 'fs';
import path from 'path';
import { fileURLToPath } from 'url';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const DOCS_ROOT = path.resolve(__dirname, '..');

function normalizePath(p) {
  let resolved = path.resolve(p).replace(/\\/g, '/');
  if (resolved.match(/^[A-Za-z]:/)) {
    resolved = resolved.charAt(0).toLowerCase() + resolved.slice(1);
  }
  return resolved;
}

function unquote(p) {
  return p.replace(/^"|"$/g, '');
}

function checkSynchronization() {
  console.log('🔍 Executing translation integrity check...');

  let gitRoot;
  let statusOutput;
  try {
    gitRoot = normalizePath(execSync('git rev-parse --show-toplevel', { encoding: 'utf8' }).trim());
    statusOutput = execSync('git status --porcelain -uall', { encoding: 'utf8' });
  } catch (e) {
    console.error('🚨 Error: This script must be run inside a Git repository.');
    process.exit(1);
  }

  const docsRootNormalized = normalizePath(DOCS_ROOT);
  const prefix = docsRootNormalized + '/';
  const changes = {};
  const lines = statusOutput.split('\n');

  function record(relativeGitPath, kind) {
    const absolutePath = normalizePath(path.resolve(gitRoot, relativeGitPath));

    if (!absolutePath.endsWith('.md') || !absolutePath.startsWith(prefix)) return;

    const relativeToDocs = absolutePath.substring(prefix.length);

    if (relativeToDocs.startsWith('.fragments') || relativeToDocs.startsWith('scripts')) {
      return;
    }

    const parts = relativeToDocs.split('/');
    let lang = 'en';

    if (parts[0] === 'pt') {
      lang = 'pt';
      parts.shift();
    } else if (parts[0] === 'es') {
      lang = 'es';
      parts.shift();
    }

    const canonical = parts.join('/');

    if (!changes[canonical]) {
      changes[canonical] = { en: null, pt: null, es: null };
    }
    changes[canonical][lang] = kind;
  }

  lines.forEach(line => {
    if (line.length < 4) return;

    const index = line.charAt(0);
    const worktree = line.charAt(1);
    const pathField = line.substring(3).trim();

    // Renames and copies are reported as "old -> new": the source disappears, the target appears.
    if ('RC'.includes(index) || 'RC'.includes(worktree)) {
      const arrow = pathField.indexOf(' -> ');
      if (arrow !== -1) {
        record(unquote(pathField.substring(0, arrow)), 'deleted');
        record(unquote(pathField.substring(arrow + 4)), 'added');
        return;
      }
    }

    let kind = 'modified';
    if (index === 'D' || worktree === 'D') {
      kind = 'deleted';
    } else if (index === 'A' || index === '?') {
      kind = 'added';
    }

    record(unquote(pathField), kind);
  });

  const modifiedCanonicalPaths = Object.keys(changes);

  if (modifiedCanonicalPaths.length === 0) {
    console.log('✅ Fully synchronized! No markdown files modified.');
    process.exit(0);
  }

  let hasError = false;

  modifiedCanonicalPaths.forEach(canonicalPath => {
    const paths = {
      en: normalizePath(path.join(DOCS_ROOT, canonicalPath)),
      pt: normalizePath(path.join(DOCS_ROOT, 'pt', canonicalPath)),
      es: normalizePath(path.join(DOCS_ROOT, 'es', canonicalPath))
    };

    const exists = {
      en: fs.existsSync(paths.en),
      pt: fs.existsSync(paths.pt),
      es: fs.existsSync(paths.es)
    };

    if (!exists.en || !exists.pt || !exists.es) {
      if (exists.en || exists.pt || exists.es) {
        hasError = true;
        const kinds = changes[canonicalPath];
        const isAddition = kinds.en === 'added' || kinds.pt === 'added' || kinds.es === 'added';

        if (isAddition) {
          console.error(`\n🚨 [Addition Mismatch] File "${canonicalPath}" was created in one directory but is missing in others:`);
          console.error(`   - Root (en): ${exists.en ? '✨ Created' : '🚨 Missing translation'}`);
          console.error(`   - Folder /pt: ${exists.pt ? '✨ Created' : '🚨 Missing translation'}`);
          console.error(`   - Folder /es: ${exists.es ? '✨ Created' : '🚨 Missing translation'}`);
        } else {
          console.error(`\n🚨 [Deletion Mismatch] File "${canonicalPath}" was removed from one directory but still exists in others:`);
          console.error(`   - Root (en): ${exists.en ? '🚨 Forgot to delete' : '🗑️ Deleted'}`);
          console.error(`   - Folder /pt: ${exists.pt ? '🚨 Forgot to delete' : '🗑️ Deleted'}`);
          console.error(`   - Folder /es: ${exists.es ? '🚨 Forgot to delete' : '🗑️ Deleted'}`);
        }
      }
      return;
    }

    const stagedOrChanged = changes[canonicalPath];
    if (!(stagedOrChanged.en && stagedOrChanged.pt && stagedOrChanged.es)) {
      hasError = true;
      console.error(`\n🚨 [Edition Mismatch] File "${canonicalPath}" has content modifications, but changes were not replicated simultaneously:`);
      console.error(`   - Root (en) edited: ${stagedOrChanged.en ? '✅ Yes' : '❌ NO (Pending)'}`);
      console.error(`   - Folder /pt edited: ${stagedOrChanged.pt ? '✅ Yes' : '❌ NO (Pending)'}`);
      console.error(`   - Folder /es edited: ${stagedOrChanged.es ? '✅ Yes' : '❌ NO (Pending)'}`);
    }
  });

  if (hasError) {
    console.error('\n🛑 Validation failed. Synchronize modifications across languages before proceeding.');
    process.exit(1);
  } else {
    console.log('✅ Alignment complete! All additions, deletions, and content modifications are identical across all 3 languages.');
    process.exit(0);
  }
}

checkSynchronization();
