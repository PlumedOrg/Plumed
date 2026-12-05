// Plumed fork (written with Claude Code): what the app update screens show.
import { isKindError } from '@/utils/is-kind-error';

type Translate = (key: string, options?: Record<string, string>) => string;

/** Mirrors `app_update::OfflineInstallError`. */
export type AppUpdateOfflineError =
    | { kind: 'no_update' }
    | { kind: 'wrong_file' }
    | { kind: 'io'; detail: string }
    | { kind: 'install'; detail: string };

/** An error as `ErrorLines` shows it. */
export interface AppUpdateErrorParts {
    title: string;
    detail?: string;
}

/** Why the installer picked for an offline update was refused. */
export const appUpdateOfflineErrorParts = (error: unknown, version: string, t: Translate): AppUpdateErrorParts => {
    if (!isKindError<AppUpdateOfflineError>(error)) {
        return { title: t('Nothing was installed.'), detail: String(error) };
    }
    switch (error.kind) {
        case 'no_update':
            return { title: t('No update to install: check for updates first.') };
        case 'wrong_file':
            return {
                title: t('This file is not the installer of version {{version}} for this computer.', { version }),
            };
        case 'io':
            return { title: t('The file could not be read.'), detail: error.detail };
        case 'install':
            return { title: t('The installation failed.'), detail: error.detail };
    }
};
