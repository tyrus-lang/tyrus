#!/bin/bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(dirname "$SCRIPT_DIR")"
FRONTEND_DIR="$ROOT_DIR/frontend"
BACKEND_DIR="$ROOT_DIR/backend"
REMOTE_HOST="${DEPLOY_HOST:-playground.tyruslang.org}"
REMOTE_USER="${DEPLOY_USER:-deploy}"
REMOTE_DIR="/var/www/playground"

echo "=== Tyrus Playground Deploy ==="
echo ""

# Build backend
echo "[1/4] Building backend..."
cd "$BACKEND_DIR"
npm ci --omit=dev
npm run build
echo "  Backend built successfully."

# Build frontend (copy static files)
echo "[2/4] Deploying frontend..."
mkdir -p /tmp/playground-deploy/frontend
cp -r "$FRONTEND_DIR"/* /tmp/playground-deploy/frontend/
echo "  Frontend staged."

# Prepare backend dist
echo "[3/4] Preparing backend dist..."
mkdir -p /tmp/playground-deploy/backend
cp -r "$BACKEND_DIR"/dist /tmp/playground-deploy/backend/
cp "$BACKEND_DIR"/package.json /tmp/playground-deploy/backend/
cp "$BACKEND_DIR"/package-lock.json /tmp/playground-deploy/backend/ 2>/dev/null || true
echo "  Backend staged."

# Deploy via rsync
echo "[4/4] Deploying to $REMOTE_HOST..."
rsync -avz --delete \
  /tmp/playground-deploy/frontend/ \
  "$REMOTE_USER@$REMOTE_HOST:$REMOTE_DIR/frontend/"

rsync -avz --delete \
  /tmp/playground-deploy/backend/ \
  "$REMOTE_USER@$REMOTE_HOST:$REMOTE_DIR/backend/"

# Restart backend
ssh "$REMOTE_USER@$REMOTE_HOST" "
  cd $REMOTE_DIR/backend && npm ci --omit=dev
  pm2 restart tyrus-playground || pm2 start dist/index.js --name tyrus-playground
  sudo nginx -t && sudo systemctl reload nginx
"

# Cleanup
rm -rf /tmp/playground-deploy

echo ""
echo "=== Deploy complete ==="
echo "Frontend: https://playground.tyruslang.org"
echo "Backend:  https://playground.tyruslang.org/api/"
