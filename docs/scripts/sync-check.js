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

function checkSynchronization() {
  console.log('🔍 Executing translation integrity check...');

  let gitRoot;
  let statusOutput;
  try {
    gitRoot = normalizePath(execSync('git rev-parse --show-toplevel', { encoding: 'utf8' }).trim());
    statusOutput = execSync('git status --porcelain', { encoding: 'utf8' });
  } catch (e) {
    console.error('🚨 Error: This script must be run inside a Git repository.');
    process.exit(1);
  }

  const docsRootNormalized = normalizePath(DOCS_ROOT);
  const prefix = docsRootNormalized + '/';
  const changes = {};
  const lines = statusOutput.split('\n');

  lines.forEach(line => {
    if (line.length < 4) return;
    
    const relativeGitPath = line.substring(3).trim().replace(/^"|"$/g, '');
    const absolutePath = normalizePath(path.resolve(gitRoot, relativeGitPath));

    if (absolutePath.endsWith('.md') && absolutePath.startsWith(prefix)) {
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
        changes[canonical] = { en: false, pt: false, es: false };
      }
      changes[canonical][lang] = true;
    }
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
        console.error(`\n🚨 [Deletion Mismatch] File "${canonicalPath}" was removed from one directory but still exists in others:`);
        console.error(`   - Root (en): ${exists.en ? '🚨 Forgot to delete' : '🗑️ Deleted'}`);
        console.error(`   - Folder /pt: ${exists.pt ? '🚨 Forgot to delete' : '🗑️ Deleted'}`);
        console.error(`   - Folder /es: ${exists.es ? '🚨 Forgot to delete' : '🗑️ Deleted'}`);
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
