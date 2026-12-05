import { describe, expect, it } from 'vitest';
import { appOfflineLinks, linkFileName } from './offline-update.helpers';

describe('linkFileName', () => {
    it('gives the last path segment without the query', () => {
        expect(
            linkFileName('https://huggingface.co/Olicorne/repo/resolve/ce5160b/encoder-model.int8.onnx?download=true')
        ).toBe('encoder-model.int8.onnx');
        expect(
            linkFileName('https://github.com/PlumedOrg/Plumed/releases/download/medical-data/manifest.json.minisig')
        ).toBe('manifest.json.minisig');
    });

    it('decodes escaped names', () => {
        expect(linkFileName('https://example.org/a/Plumed%201.9.4.exe')).toBe('Plumed 1.9.4.exe');
    });

    it('keeps what is not a URL', () => {
        expect(linkFileName('not a url')).toBe('not a url');
    });
});

describe('appOfflineLinks', () => {
    it('gives the offered installer and its signature', () => {
        expect(appOfflineLinks('https://x/Plumed_x64-setup.exe', 'https://x/latest')).toEqual([
            'https://x/Plumed_x64-setup.exe',
            'https://x/Plumed_x64-setup.exe.sig',
        ]);
    });

    it('falls back to the latest release page', () => {
        expect(appOfflineLinks(null, 'https://x/latest')).toEqual(['https://x/latest']);
    });
});
