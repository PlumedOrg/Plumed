import { useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { open } from '@tauri-apps/plugin-dialog';
import { relaunch } from '@tauri-apps/plugin-process';
import { FolderOpen, Loader2, TriangleAlert } from 'lucide-react';
import { Button } from '@/components/button';
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from '@/components/dialog';
import { ErrorLines } from '@/components/error-lines';
import { Page } from '@/components/page';
import { useTranslation } from '@/i18n';
import { appUpdateOfflineErrorParts, fileName } from '../app-update.helpers';
import { useAppUpdateOffer } from '../hooks/use-app-update-offer';
import { setOfflineAppUpdateOpen, useOfflineAppUpdateOpen } from './offline-app-update-store';

interface FilePickerProps {
    label: string;
    path: string | null;
    disabled?: boolean;
    onPick: () => void;
    'data-testid': string;
}

const FilePicker = ({ label, path, disabled = false, onPick, 'data-testid': testId }: FilePickerProps) => {
    const { t } = useTranslation();
    return (
        <div className={`flex items-center gap-3 ${disabled ? 'opacity-50' : ''}`}>
            <Button variant="secondary" size="sm" disabled={disabled} onClick={onPick} data-testid={testId}>
                <FolderOpen />
                {label}
            </Button>
            <span className="text-sm break-all">{path == null ? t('No file chosen') : fileName(path)}</span>
        </div>
    );
};

// Plumed fork (written with Claude Code): "Offline update" of the app, for
// networks where Plumed cannot download the installer: the user picks the
// installer downloaded in the browser and its .sig, and the backend checks the
// signature before installing (`app_update::offline`). The .sig is optional
// when a check found the update (its signature is known), and the check can be
// skipped on purpose (off by default).
export const OfflineAppUpdateDialog = () => {
    const { t } = useTranslation();
    const isOpen = useOfflineAppUpdateOpen();
    const offer = useAppUpdateOffer();
    const [installer, setInstaller] = useState<string | null>(null);
    const [signature, setSignature] = useState<string | null>(null);
    const [skipSignature, setSkipSignature] = useState(false);
    const [installing, setInstalling] = useState(false);
    const [error, setError] = useState<unknown>(null);

    const close = () => {
        setOfflineAppUpdateOpen(false);
        setInstaller(null);
        setSignature(null);
        setSkipSignature(false);
        setError(null);
    };

    const pick = async (title: string, set: (path: string) => void) => {
        const path = await open({ title, multiple: false, directory: false });
        if (path != null) {
            set(path);
            setError(null);
        }
    };

    const install = async () => {
        setInstalling(true);
        setError(null);
        try {
            await invoke('install_app_update_offline', {
                installer,
                signature: skipSignature ? null : signature,
                skipSignature,
            });
        } catch (e) {
            setError(e);
            setInstalling(false);
            return;
        }
        // Windows quits by itself to run the installer; elsewhere, restart.
        await relaunch();
    };

    const canInstall = installer != null && (skipSignature || signature != null || offer != null) && !installing;

    return (
        <Dialog open={isOpen} onOpenChange={(value) => !value && !installing && close()}>
            <DialogContent className="max-w-lg" data-testid="offline-app-update">
                <DialogHeader>
                    <DialogTitle>{t('Offline update')}</DialogTitle>
                    <DialogDescription>
                        {t('Choose the installer downloaded in your browser and its signature file (.sig).')}
                    </DialogDescription>
                </DialogHeader>
                <div className="space-y-3">
                    <FilePicker
                        label={t('Installer')}
                        path={installer}
                        onPick={() => void pick(t('Choose the downloaded installer'), setInstaller)}
                        data-testid="offline-app-update-installer"
                    />
                    <FilePicker
                        label={t('Signature (.sig)')}
                        path={signature}
                        disabled={skipSignature}
                        onPick={() => void pick(t('Choose the signature file (.sig)'), setSignature)}
                        data-testid="offline-app-update-signature"
                    />
                    {offer != null && signature == null && !skipSignature && (
                        <p className="text-xs">
                            {t('Optional for version {{version}}: its signature is already known.', {
                                version: offer.version,
                            })}
                        </p>
                    )}
                    <label className="flex items-center gap-2 text-sm cursor-pointer">
                        <input
                            type="checkbox"
                            className="accent-primary w-4 h-4"
                            checked={skipSignature}
                            onChange={(event) => setSkipSignature(event.target.checked)}
                            data-testid="offline-app-update-skip-signature"
                        />
                        {t('Skip the signature check (not recommended)')}
                    </label>
                    {skipSignature && (
                        <div
                            className="flex gap-2 rounded-md border border-amber-500/30 bg-amber-500/10 px-3 py-2 text-sm text-amber-500"
                            role="note"
                        >
                            <TriangleAlert className="w-4 h-4 mt-0.5 flex-shrink-0" aria-hidden />
                            <span>
                                {t(
                                    'Nothing then proves the file comes from Plumed. Use only an installer from the Plumed releases page.'
                                )}
                            </span>
                        </div>
                    )}
                    {error != null && (
                        <ErrorLines {...appUpdateOfflineErrorParts(error, t)} data-testid="offline-app-update-error" />
                    )}
                </div>
                <DialogFooter>
                    <Page.SecondaryButton onClick={close} disabled={installing}>
                        {t('Cancel')}
                    </Page.SecondaryButton>
                    <Page.PrimaryButton
                        disabled={!canInstall}
                        onClick={() => void install()}
                        data-testid="offline-app-update-install"
                    >
                        {installing && <Loader2 className="animate-spin" />}
                        {t('Install')}
                    </Page.PrimaryButton>
                </DialogFooter>
            </DialogContent>
        </Dialog>
    );
};
