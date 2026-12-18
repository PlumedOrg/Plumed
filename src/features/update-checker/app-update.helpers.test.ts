import { describe, expect, it } from 'vitest';
import { appUpdateOfflineErrorParts, fileName } from './app-update.helpers';

const t = (key: string, options?: Record<string, string | number>) => `fr:${key}${options?.expected ?? ''}`;

describe('the refusal of an installer picked for an offline update', () => {
    it('says which installer this computer needs', () => {
        expect(appUpdateOfflineErrorParts({ kind: 'wrong_installer', expected: '.deb, x86_64' }, t)).toEqual({
            title: 'fr:This installer is not the one for this computer.',
            detail: 'fr:Expected: {{expected}}.deb, x86_64',
        });
    });

    it('asks for the signature when none is known', () => {
        expect(appUpdateOfflineErrorParts({ kind: 'missing_signature' }, t).title).toBe(
            'fr:Choose the signature file (.sig) too, or skip the check.'
        );
    });

    it('asks to stop a running meeting first', () => {
        expect(appUpdateOfflineErrorParts({ kind: 'meeting_running' }, t).title).toBe(
            'fr:Stop the meeting before installing the update.'
        );
    });

    it('keeps the technical cause on its own line', () => {
        expect(appUpdateOfflineErrorParts({ kind: 'io', detail: 'denied' }, t)).toEqual({
            title: 'fr:The file could not be read.',
            detail: 'denied',
        });
    });

    it('shows an untyped error as it is', () => {
        expect(appUpdateOfflineErrorParts('boom', t)).toEqual({
            title: 'fr:Nothing was installed.',
            detail: 'boom',
        });
    });
});

describe('the name of a picked file', () => {
    it('drops the folders on every OS', () => {
        expect(fileName('C:\\Users\\a\\Downloads\\Plumed_x64-setup.exe')).toBe('Plumed_x64-setup.exe');
        expect(fileName('/home/a/Downloads/plumed_1.9.4_amd64.deb')).toBe('plumed_1.9.4_amd64.deb');
    });
});
