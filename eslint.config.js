import js from '@eslint/js';
import tseslint from 'typescript-eslint';
import reactPlugin from 'eslint-plugin-react';
import reactHooks from 'eslint-plugin-react-hooks';
import globals from 'globals';

export default [
    {
        ignores: [
            '**/node_modules/**',
            '**/dist/**',
            '**/src-tauri/**',
            '**/resources/**',
            '**/e2e-tests/**',
            '**/site/**',
            '**/docs/**',
            '**/.claude/**',
            'tailwind.config.js',
            // Plumed: local build folders and generated files (gitignored).
            '**/*_ignore_backups/**',
            '**/.astro/**',
            // Plumed: vendored library, kept byte for byte.
            'PhoneMic_server/server/static/noble-ml-kem1024.js',
        ],
    },
    js.configs.recommended,
    ...tseslint.configs.recommended,
    // Plumed: flat config ignores `--ext`, so the JavaScript files are linted
    // too; give them the globals of where they run.
    {
        files: ['PhoneMic_server/server/static/**/*.js'],
        languageOptions: { globals: { ...globals.browser, ...globals.audioWorklet } },
    },
    {
        files: ['**/*.mjs'],
        languageOptions: { globals: globals.node },
    },
    {
        files: ['**/*.{ts,tsx}'],
        plugins: {
            react: reactPlugin,
            'react-hooks': reactHooks,
        },
        languageOptions: {
            parser: tseslint.parser,
            parserOptions: {
                ecmaVersion: 'latest',
                sourceType: 'module',
                ecmaFeatures: {
                    jsx: true,
                },
                project: false,
            },
        },
        rules: {
            'react/react-in-jsx-scope': 'off',
            'react/prop-types': 'off',
            '@typescript-eslint/no-unused-vars': ['error', { argsIgnorePattern: '^_' }],
            '@typescript-eslint/no-explicit-any': 'warn',
            '@typescript-eslint/no-empty-object-type': 'off',
            'react-hooks/rules-of-hooks': 'error',
            'react-hooks/exhaustive-deps': 'off',
        },
        settings: {
            react: {
                version: 'detect',
            },
        },
    },
];
