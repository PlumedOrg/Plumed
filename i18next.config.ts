import { defineConfig } from 'i18next-cli';

export default defineConfig({
    locales: ['fr'],
    extract: {
        input: ['src/**/*.{js,jsx,ts,tsx}'],
        output: 'src/i18n/locales/{{language}}.json',
        defaultNS: false,
        keySeparator: false,
        nsSeparator: false,
        // Keys built at runtime (t(label), Rust error strings, tutorial steps)
        // are invisible to the extractor: removing "unused" keys deleted live
        // translations. New keys are appended, existing order is kept.
        removeUnusedKeys: false,
        sort: false,
        // Plural keys (_one, _other) are written by hand in French; generated
        // ones would carry English values and win over the French base key.
        disablePlurals: true,
        indentation: 4,
    },
});
