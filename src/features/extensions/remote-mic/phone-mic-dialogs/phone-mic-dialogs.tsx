import { FlaskConical, RadioTower } from 'lucide-react';
import { Dialog, DialogContent, DialogDescription, DialogHeader, DialogTitle } from '@/components/dialog';
import { useTranslation } from '@/i18n';
import { useAutoConnect } from '../hooks/use-auto-connect';
import { useRemoteMic } from '../hooks/use-remote-mic';
import { useRemoteMicRelays } from '../hooks/use-remote-mic-relays';
import { PhoneMicChoice } from '../hooks/use-phone-mic-choice';
import { RemoteMicRelayDialog } from '../remote-mic-relay-dialog/remote-mic-relay-dialog';
import { RemoteMicSession } from '../remote-mic-session/remote-mic-session';
import { RemoteMicRelay } from '../remote-mic-relay/remote-mic-relay';

/** Mounted only while the popup is open, so it follows the session only then;
 * each open re-evaluates the automatic start (useAutoConnect). */
const SessionContent = ({ choice }: { choice: PhoneMicChoice }) => {
    const session = useRemoteMic();
    const relays = useRemoteMicRelays(choice.settings.savedUrl);
    useAutoConnect(session);
    return (
        <>
            <RemoteMicSession
                snapshot={session.snapshot}
                start={session.start}
                stop={session.stop}
                confirm={session.confirm}
            />
            <RemoteMicRelay
                relays={relays}
                inUse={session.snapshot.relay}
                url={choice.settings.url}
                setUrl={choice.settings.setUrl}
                saveUrl={choice.settings.saveUrl}
                editable={session.snapshot.status === 'stopped'}
            />
        </>
    );
};

// Plumed fork (written with Claude Code): the relay choice (first time) and
// the phone connection popup, opened by choosing PhoneMic as the source.
export const PhoneMicDialogs = ({ choice }: { choice: PhoneMicChoice }) => {
    const { t } = useTranslation();
    return (
        <>
            <RemoteMicRelayDialog
                open={choice.choosingRelay}
                onCancel={choice.cancelRelay}
                onConfirmed={choice.relayConfirmed}
            />
            <Dialog open={choice.sessionOpen} onOpenChange={choice.setSessionOpen}>
                <DialogContent
                    className="w-[calc(100vw-2rem)] max-w-2xl max-h-[90vh] overflow-y-auto"
                    data-testid="phone-mic-dialog"
                >
                    <DialogHeader className="space-y-2">
                        <div className="flex items-center gap-3">
                            <RadioTower className="w-5 h-5 text-sky-400" />
                            <DialogTitle>{t('PhoneMic')}</DialogTitle>
                            <span className="text-xs text-yellow-400">{t('Experimental')}</span>
                        </div>
                        <DialogDescription>
                            {t('Dictate from your phone, even on a different network, through an encrypted relay.')}
                        </DialogDescription>
                        <p className="flex items-center gap-2 text-sm text-yellow-300/90">
                            <FlaskConical className="w-4 h-4 shrink-0" />
                            {t(
                                'Experimental: this feature is a pre-release. Expect bugs, and update Plumed when asked.'
                            )}
                        </p>
                    </DialogHeader>
                    <SessionContent choice={choice} />
                </DialogContent>
            </Dialog>
        </>
    );
};
