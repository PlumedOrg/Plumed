import { useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { RotateCcw } from 'lucide-react';
import { toast } from 'react-toastify';
import { Button } from '@/components/button';
import {
    Dialog,
    DialogClose,
    DialogContent,
    DialogDescription,
    DialogFooter,
    DialogHeader,
    DialogTitle,
} from '@/components/dialog';
import { Page } from '@/components/page';
import { Typography } from '@/components/typography';
import { useTranslation } from '@/i18n';

// Plumed fork (written with Claude Code): factory reset of the settings, with
// or without the user's lists (command `reset_settings`, which restarts the app).

/** Kept across a reset: the last version seen, so the "what's new" note does not show again. */
const KEPT_LOCAL_KEYS = new Set(['plumed:last-version']);

/** Forgets the UI state kept in the webview (tutorial progress, folded panels...). */
const clearLocalState = () => {
    Object.keys(window.localStorage)
        .filter((key) => !KEPT_LOCAL_KEYS.has(key))
        .forEach((key) => window.localStorage.removeItem(key));
};

type ResetKind = 'settings' | 'everything';

export const ResetSection = () => {
    const { t } = useTranslation();
    const [confirming, setConfirming] = useState<ResetKind | null>(null);
    const [busy, setBusy] = useState(false);

    const reset = async (kind: ResetKind) => {
        setBusy(true);
        try {
            clearLocalState();
            await invoke('reset_settings', { includeLists: kind === 'everything' });
        } catch (e: unknown) {
            toast.error(t('Reset failed: {{error}}', { error: String(e) }));
            setBusy(false);
        }
    };

    return (
        <div className="space-y-4">
            <Typography.Title className="font-semibold text-sky-400!">{t('Reset')}</Typography.Title>
            <Typography.Paragraph>
                {t(
                    'Puts Plumed back as on its first launch: every setting returns to its default value and the startup questions are asked again. Plumed restarts afterwards.'
                )}
            </Typography.Paragraph>
            <div className="flex flex-wrap gap-2">
                <Button variant="subtle" onClick={() => setConfirming('settings')} data-testid="reset-settings">
                    <RotateCcw />
                    {t('Reset the settings, keep my lists')}
                </Button>
                <Button variant="subtle" onClick={() => setConfirming('everything')} data-testid="reset-everything">
                    <RotateCcw />
                    {t('Reset everything, my lists included')}
                </Button>
            </div>
            <Dialog open={confirming != null} onOpenChange={(open) => !open && setConfirming(null)}>
                <DialogContent>
                    <DialogHeader>
                        <DialogTitle>
                            {confirming === 'everything'
                                ? t('Reset everything, my lists included')
                                : t('Reset the settings, keep my lists')}
                        </DialogTitle>
                        <DialogDescription>
                            {confirming === 'everything'
                                ? t(
                                      'Every setting and startup answer returns to its default, and your formatting rules, dictionary words, changes to the medical lists, grammar rules and text templates, the downloaded medical rules, the history and the statistics of the home page are deleted. Export your settings first to keep a copy. Plumed then restarts.'
                                  )
                                : t(
                                      'Every setting and startup answer returns to its default (usage statistics turned off). Your formatting rules, dictionary words, Corrections lists and history are kept. Plumed then restarts.'
                                  )}
                        </DialogDescription>
                    </DialogHeader>
                    <DialogFooter>
                        <DialogClose asChild>
                            <Page.SecondaryButton>{t('Cancel')}</Page.SecondaryButton>
                        </DialogClose>
                        <Button
                            variant="destructive"
                            disabled={busy}
                            onClick={() => confirming != null && void reset(confirming)}
                            data-testid="reset-confirm"
                        >
                            {t('Reset and restart')}
                        </Button>
                    </DialogFooter>
                </DialogContent>
            </Dialog>
        </div>
    );
};
