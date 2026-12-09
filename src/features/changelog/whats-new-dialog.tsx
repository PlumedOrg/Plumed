import { useEffect, useState } from 'react';
import { getVersion } from '@tauri-apps/api/app';
import { invoke } from '@tauri-apps/api/core';
import { Dialog, DialogContent, DialogFooter, DialogHeader, DialogTitle } from '@/components/dialog';
import { Page } from '@/components/page';
import { useTranslation } from '@/i18n';
import type { AppSettings } from '@/features/settings/settings.types';
import { ChangelogEntry, changesBetween } from './changelog.data';
import { compareVersions } from './compare-versions';
import { ChangelogText } from '@/components/changelog-text';

// Plumed fork (written with Claude Code): after an update, the release notes
// of every version since the one last used, so changes made in betas that
// were skipped are not missed. The last used version is UI state, kept in the
// webview's localStorage (never exported).

const LAST_VERSION_KEY = 'plumed:last-version';

/**
 * The notes to show at startup, empty on a fresh install or when the version
 * did not move up.
 * Example: last "1.4.0", running "1.5.0-beta.2" gives the 1.5.0-beta.2 and 1.5.0-beta.1 notes.
 */
const notesToShow = async (): Promise<ChangelogEntry[]> => {
    const current = await getVersion();
    const last = window.localStorage.getItem(LAST_VERSION_KEY);
    window.localStorage.setItem(LAST_VERSION_KEY, current);
    if (last !== null) {
        return compareVersions(current, last) > 0 ? changesBetween(last, current) : [];
    }
    // Versions before this dialog did not store the last version: if the
    // startup questions were answered, this is an update from one of them
    // (its exact version unknown, so only the current notes), else a fresh install.
    const settings = await invoke<AppSettings>('get_all_settings');
    return settings.app_update_channel_asked ? changesBetween('0', current).slice(0, 1) : [];
};

export const WhatsNewDialog = () => {
    const { t } = useTranslation();
    const [notes, setNotes] = useState<ChangelogEntry[]>([]);

    useEffect(() => {
        notesToShow()
            .then(setNotes)
            .catch((e: unknown) => console.error('Failed to read the release notes:', e));
    }, []);

    const close = () => setNotes([]);

    return (
        <Dialog open={notes.length > 0} onOpenChange={(open) => !open && close()}>
            <DialogContent className="max-w-2xl" data-testid="whats-new-dialog">
                <DialogHeader>
                    <DialogTitle>{t("What's new in Plumed")}</DialogTitle>
                </DialogHeader>
                <div className="max-h-[60vh] space-y-6 overflow-y-auto pr-2">
                    {notes.map((entry) => (
                        <ChangelogText key={entry.version} markdown={entry.markdown} />
                    ))}
                </div>
                <DialogFooter>
                    <Page.PrimaryButton onClick={close} data-testid="whats-new-close">
                        {t('Got it')}
                    </Page.PrimaryButton>
                </DialogFooter>
            </DialogContent>
        </Dialog>
    );
};
