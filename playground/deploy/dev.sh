#!/bin/bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(dirname "$SCRIPT_DIR")"
FRONTEND_DIR="$ROOT_DIR/frontend"
BACKEND_DIR="$ROOT_DIR/backend"

echo "=== Tyrus Playground Dev ==="
echo ""

# Check if MongoDB is running
if ! mongosh --eval "db.runCommand({ ping: 1 })" --quiet > /dev/null 2>&1; then
    echo "Warning: MongoDB does not appear to be running."
    echo "Start it with: mongod or docker run -d -p 27017:27017 mongo"
    echo ""
fi

# Install backend dependencies
echo "[1/3] Installing backend dependencies..."
cd "$BACKEND_DIR"
npm install
echo ""

# Create .env if not exists
if [ ! -f "$BACKEND_DIR/.env" ]; then
    echo "[2/3] Creating .env from template..."
    cp "$BACKEND_DIR/.env.example" "$BACKEND_DIR/.env"
    echo "  Edit $BACKEND_DIR/.env to configure your environment."
    echo ""
else
    echo "[2/3] .env already exists."
    echo ""
fi

echo "[3/3] Starting servers..."
echo ""

# Start backend in background
echo "Starting backend on http://localhost:3001 ..."
npm run dev &
BACKEND_PID=$!

# Start frontend
echo "Starting frontend on http://localhost:3000 ..."
cd "$FRONTEND_DIR"
npx serve . -l 3000 -s &
FRONTEND_PID=$!

echo ""
echo "=== Dev servers started ==="
echo "Frontend: http://localhost:3000"
echo "Backend:  http://localhost:3001"
echo ""
echo "Press Ctrl+C to stop both servers."

trap "kill $BACKEND_PID $FRONTEND_PID 2>/dev/null; exit" INT TERM
wait
