import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { MicOff, TriangleAlert } from 'lucide-react';
import { toast } from 'react-toastify';
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from '@/components/dialog';
import { Page } from '@/components/page';
import { useTranslation } from '@/i18n';

// Plumed fork (written with Claude Code): when no microphone is found, the
// Accueil and Réunion pages offer the phone as microphone, once per version
// (the backend decides when it is due). "Use my phone" chooses PhoneMic as
// the source, which asks for the relay.
export const NoMicrophonePrompt = ({ onUsePhone }: { onUsePhone: () => void }) => {
    const { t } = useTranslation();
    const [open, setOpen] = useState(false);

    useEffect(() => {
        invoke<boolean>('remote_mic_prompt_due').then(setOpen);
    }, []);

    const answer = async (usePhone: boolean) => {
        setOpen(false);
        try {
            // PhoneMic is enabled by the relay choice, not here
            await invoke('answer_remote_mic_prompt', { enable: false });
        } catch (e) {
            toast.error(t('Failed to save the PhoneMic setting'));
            console.error(e);
            return;
        }
        if (usePhone) {
            onUsePhone();
        }
    };

    return (
        <Dialog open={open} onOpenChange={(isOpen) => !isOpen && void answer(false)}>
            <DialogContent className="max-w-lg" overlayClassName="backdrop-blur-sm" data-testid="no-microphone-prompt">
                <DialogHeader className="space-y-3">
                    <div className="flex items-center gap-3">
                        <div className="w-8 h-8 bg-sky-500/15 rounded-full flex items-center justify-center flex-shrink-0">
                            <MicOff className="w-4 h-4 text-sky-400" />
                        </div>
                        <DialogTitle>{t('No microphone found')}</DialogTitle>
                    </div>
                    <DialogDescription>
                        {t(
                            'Plumed did not find a microphone on this computer. Do you want to use your phone as a microphone instead, with PhoneMic?'
                        )}
                    </DialogDescription>
                </DialogHeader>
                <div className="flex gap-2 rounded-md border border-amber-500/30 bg-amber-500/10 px-3 py-2 text-sm text-amber-500">
                    <TriangleAlert className="w-4 h-4 shrink-0 mt-0.5" />
                    <span>{t('PhoneMic is an experimental feature: avoid sending sensitive content through it.')}</span>
                </div>
                <p className="text-sm">
                    {t(
                        'Any cheap microphone works well with Plumed: a USB or headset microphone costs less than 5 euros online.'
                    )}
                </p>
                <DialogFooter>
                    <Page.SecondaryButton onClick={() => void answer(false)} data-testid="remote-mic-prompt-no">
                        {t('No thanks')}
                    </Page.SecondaryButton>
                    <Page.PrimaryButton onClick={() => void answer(true)} data-testid="remote-mic-prompt-yes">
                        {t('Use my phone')}
                    </Page.PrimaryButton>
                </DialogFooter>
            </DialogContent>
        </Dialog>
    );
};
