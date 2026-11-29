import { defineConfig } from 'vitest/config';
import { fileURLToPath } from 'node:url';

// Plumed fork (written with Claude Code): frontend unit tests (`pnpm test`).
// Kept apart from vite.config.ts so the Tauri dev server plugins (router
// generation, type checker) do not run under the tests.
export default defineConfig({
    resolve: {
        alias: {
            '@': fileURLToPath(new URL('./src', import.meta.url)),
        },
    },
    test: {
        include: ['src/**/*.test.ts'],
        environment: 'node',
    },
});
