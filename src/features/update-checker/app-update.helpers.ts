// Plumed fork (written with Claude Code): what the app update screens show.
import { isKindError } from '@/utils/is-kind-error';
import type { Translate } from '@/i18n/translate';

/** Mirrors `app_update::OfflineInstallError`. */
export type AppUpdateOfflineError =
    | { kind: 'missing_signature' }
    | { kind: 'bad_signature' }
    | { kind: 'wrong_installer'; expected: string }
    | { kind: 'older_build' }
    | { kind: 'unsupported' }
    | { kind: 'meeting_running' }
    | { kind: 'io'; detail: string }
    | { kind: 'install'; detail: string };

/** An error as `ErrorLines` shows it. */
export interface AppUpdateErrorParts {
    title: string;
    detail?: string;
}

/** Why the installer picked for an offline update was refused. */
export const appUpdateOfflineErrorParts = (error: unknown, t: Translate): AppUpdateErrorParts => {
    if (!isKindError<AppUpdateOfflineError>(error)) {
        return { title: t('Nothing was installed.'), detail: String(error) };
    }
    switch (error.kind) {
        case 'missing_signature':
            return { title: t('Choose the signature file (.sig) too, or skip the check.') };
        case 'bad_signature':
            return { title: t('The signature does not match this installer: nothing was installed.') };
        case 'wrong_installer':
            // expected: for example ".deb, x86_64"
            return {
                title: t('This installer is not the one for this computer.'),
                detail: t('Expected: {{expected}}', { expected: error.expected }),
            };
        case 'older_build':
            return { title: t('This installer is older than the installed version.') };
        case 'unsupported':
            return { title: t('This installation cannot be updated from a file.') };
        case 'meeting_running':
            return { title: t('Stop the meeting before installing the update.') };
        case 'io':
            return { title: t('The file could not be read.'), detail: error.detail };
        case 'install':
            return { title: t('The installation failed.'), detail: error.detail };
    }
};

/** The file name of a picked path, for example "Plumed_x64-setup.exe" (any OS separator). */
export const fileName = (path: string): string => path.split(/[\\/]/).pop() ?? path;
