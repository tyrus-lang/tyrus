import { defineConfig } from 'vite';

export default defineConfig({
    server: {
        port: 3000,
        // Mirrors the production nginx reverse proxy (playground/deploy/nginx.conf):
        // same-origin /api/* in both dev and prod means the frontend code never
        // has to branch on environment to find the backend.
        proxy: {
            '/api': {
                target: 'http://127.0.0.1:3001',
                changeOrigin: true,
            },
        },
    },
    build: {
        outDir: 'dist',
        // WASM programs the playground compiles can be a couple MB; Monaco
        // itself is a large dependency. Both are expected and already served
        // with long-lived immutable caching (nginx.conf), so raise the default
        // 500 KB warning threshold instead of chasing an unrealistic budget.
        chunkSizeWarningLimit: 3000,
    },
});
