import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { getVersion } from '@tauri-apps/api/app';
import { Download, Loader2 } from 'lucide-react';
import { toast } from 'react-toastify';
import { useTranslation } from '@/i18n';
import { ChangelogEntries } from '@/features/changelog/changelog-entries';
import { notesToOffer } from '@/features/changelog/changelog.helpers';
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from '@/components/dialog';
import { Page } from '@/components/page';
import { Typography } from '@/components/typography';
import { isStartupWizardDue } from '@/features/onboarding/startup-prompts.helpers';
import { PLUMED_LATEST_RELEASE_URL } from '@/utils/plumed-links';
import { formatPercent } from '@/utils/format-percent';
import { useAppUpdate } from '../hooks/use-app-update';
import { useAppUpdateOffer } from '../hooks/use-app-update-offer';
import { useIsPacmanManaged } from '../hooks/use-is-pacman-managed';
import { setAppUpdateDialogRequested, useAppUpdateDialogRequested } from './app-update-dialog-store';
import { logError } from '@/components/lib/log';

// Plumed fork (written with Claude Code): offers an app update found by a
// check (startup, daily, channel change) with the release notes of every
// version since the running one (`notesToOffer`), like the
// medical rules dialog. "Not now" waits for the next launch, "Skip this
// version" is saved (`app_update_skipped_version`); the sidebar button keeps
// offering the update either way and opens this popup again
// (`openAppUpdateDialog`). Not shown by itself on a launch that opens the
// startup wizard, so dialogs never stack.

// The version answered with "Not now" in this run of the app.
let postponed: string | null = null;
// Whether this launch opens the startup wizard, read once.
let wizardDue: Promise<boolean> | null = null;

export const AppUpdateDialog = () => {
    const { t } = useTranslation();
    const offer = useAppUpdateOffer();
    const isPacmanManaged = useIsPacmanManaged();
    const { isInstalling, downloadProgress, installUpdate } = useAppUpdate();
    const [currentVersion, setCurrentVersion] = useState('');
    const [allowed, setAllowed] = useState(false);
    const [closed, setClosed] = useState<string | null>(postponed);
    const requested = useAppUpdateDialogRequested();

    useEffect(() => {
        getVersion()
            .then(setCurrentVersion)
            .catch((e: unknown) => logError('Failed to read the app version', e));
        wizardDue ??= isStartupWizardDue().catch((e: unknown) => {
            logError('Failed to check the startup questions', e);
            return true;
        });
        void wizardDue.then((due) => setAllowed(!due));
    }, []);

    const notes = offer == null ? [] : notesToOffer(offer.notes, currentVersion, offer.version);
    const open = offer != null && (requested || (allowed && !offer.skipped && offer.version !== closed));

    const later = () => {
        if (offer == null) return;
        postponed = offer.version;
        setClosed(offer.version);
        setAppUpdateDialogRequested(false);
    };

    const skip = () => {
        if (offer == null) return;
        setClosed(offer.version);
        setAppUpdateDialogRequested(false);
        invoke('skip_app_update_version', { version: offer.version }).catch((e: unknown) => {
            toast.error(t('Failed to save the update setting'));
            logError('Failed to save the update setting', e);
        });
    };

    return (
        <Dialog
            open={open || isInstalling}
            onOpenChange={(isOpen) => {
                if (!isOpen && !isInstalling) later();
            }}
        >
            <DialogContent className="max-w-lg" data-testid="app-update">
                <DialogHeader className="space-y-3">
                    <div className="flex items-center gap-3">
                        <div className="w-8 h-8 bg-sky-500/15 rounded-full flex items-center justify-center flex-shrink-0">
                            <Download className="w-4 h-4 text-sky-400" />
                        </div>
                        <DialogTitle>{t('New version of Plumed available')}</DialogTitle>
                    </div>
                    <DialogDescription>
                        {t('Version {{version}} is available (you have {{current}}).', {
                            version: offer?.version ?? '',
                            current: currentVersion,
                        })}
                    </DialogDescription>
                </DialogHeader>

                {notes.length > 0 && (
                    <div className="max-h-72 overflow-y-auto rounded border border-border p-3">
                        <ChangelogEntries entries={notes} />
                    </div>
                )}
                <Typography.Paragraph className="text-xs">
                    {t(
                        'The installer is signed by the Plumed maintainer and checked before it runs. Plumed restarts once it is installed.'
                    )}
                </Typography.Paragraph>

                <DialogFooter>
                    <Page.SecondaryButton onClick={skip} disabled={isInstalling} data-testid="app-update-skip">
                        {t('Skip this version')}
                    </Page.SecondaryButton>
                    <Page.SecondaryButton
                        autoFocus
                        onClick={later}
                        disabled={isInstalling}
                        data-testid="app-update-later"
                    >
                        {t('Not now')}
                    </Page.SecondaryButton>
                    {isPacmanManaged ? (
                        <Page.PrimaryButton asChild data-testid="app-update-install">
                            <a href={PLUMED_LATEST_RELEASE_URL} target="_blank" rel="noopener noreferrer">
                                {t('Open the release page')}
                            </a>
                        </Page.PrimaryButton>
                    ) : (
                        <Page.PrimaryButton
                            onClick={() => void installUpdate()}
                            disabled={isInstalling}
                            data-testid="app-update-install"
                        >
                            {isInstalling && <Loader2 className="h-4 w-4 animate-spin mr-2" />}
                            {isInstalling ? formatPercent(downloadProgress) : t('Install')}
                        </Page.PrimaryButton>
                    )}
                </DialogFooter>
            </DialogContent>
        </Dialog>
    );
};
