import { describe, expect, it } from 'vitest';
import { appUpdateOfflineErrorParts } from './app-update.helpers';

const t = (key: string, options?: Record<string, string>) => `fr:${key}${options?.version ?? ''}`;

describe('the refusal of an installer picked for an offline update', () => {
    it('names the version a wrong file should have been', () => {
        expect(appUpdateOfflineErrorParts({ kind: 'wrong_file' }, '1.9.3', t).title).toBe(
            'fr:This file is not the installer of version {{version}} for this computer.1.9.3'
        );
    });

    it('keeps the technical cause on its own line', () => {
        expect(appUpdateOfflineErrorParts({ kind: 'io', detail: 'denied' }, '1.9.3', t)).toEqual({
            title: 'fr:The file could not be read.',
            detail: 'denied',
        });
    });

    it('shows an untyped error as it is', () => {
        expect(appUpdateOfflineErrorParts('boom', '1.9.3', t)).toEqual({
            title: 'fr:Nothing was installed.',
            detail: 'boom',
        });
    });
});
