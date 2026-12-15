import { useState } from 'react';
import { Server } from 'lucide-react';
import { Input } from '@/components/input';
import { Page } from '@/components/page';
import { useTranslation } from '@/i18n';
import { AdminLockedNote } from '@/features/admin-policy/admin-locked-note';
import { useAdminPolicy } from '@/features/admin-policy/hooks/use-admin-policy';
import { relayState } from '../remote-mic.helpers';

interface RemoteMicRelayProps {
    /** Relays tried, in order (`get_remote_mic_relays`). */
    relays: string[];
    /** Relay the session uses, `null` without a session. */
    inUse: string | null;
    url: string;
    setUrl: (url: string) => void;
    saveUrl: () => void;
    /** The URL can only change while no session runs. */
    editable: boolean;
}

/** Names the relay in use (or tried first) and its backups, so a fallback to
 * another domain is never silent; the relay URL is edited behind "Change",
 * unless the administrator policy imposes it. */
export const RemoteMicRelay = ({ relays, inUse, url, setUrl, saveUrl, editable }: RemoteMicRelayProps) => {
    const { t } = useTranslation();
    const imposed = useAdminPolicy()?.phone_mic_relay != null;
    const canEdit = editable && !imposed;
    const [editing, setEditing] = useState(false);
    const state = relayState(relays, inUse);

    const describe = () => {
        if (state == null) {
            return t('Relay server');
        }
        switch (state.kind) {
            case 'planned':
                if (state.backups.length > 0) {
                    return t(
                        'Relay: {{relay}}. If it does not answer: {{backups}} (the same server under another domain).',
                        { relay: state.first, backups: state.backups.join(', ') }
                    );
                }
                return t('Relay: {{relay}}.', { relay: state.first });
            case 'first':
                return t('Relay in use: {{relay}}.', { relay: state.relay });
            case 'backup':
                return t(
                    'Relay in use: {{relay}}, the backup, because {{failed}} did not answer (the same server under another domain).',
                    { relay: state.relay, failed: state.failed.join(', ') }
                );
        }
    };

    return (
        <div className="space-y-2 rounded-md border border-border px-3 py-2 text-sm" data-testid="remote-mic-relay">
            <div className="flex items-center gap-2">
                <Server
                    className={
                        state?.kind === 'backup' ? 'w-4 h-4 shrink-0 text-amber-400' : 'w-4 h-4 shrink-0 text-sky-400'
                    }
                />
                <span className="min-w-0 flex-1">{describe()}</span>
                {canEdit && (
                    <Page.SecondaryButton size="sm" onClick={() => setEditing(!editing)}>
                        {editing ? t('Close') : t('Change')}
                    </Page.SecondaryButton>
                )}
            </div>
            {canEdit && editing && (
                <div className="space-y-1">
                    <Input
                        value={url}
                        onChange={(e) => setUrl(e.target.value)}
                        onBlur={saveUrl}
                        placeholder="https://turn.plumed.fr"
                        aria-label={t('Relay URL')}
                    />
                    <p>
                        {t(
                            'Server that forwards the encrypted audio between the phone and this computer. Use only a server you or your institution trust.'
                        )}
                    </p>
                </div>
            )}
            {imposed && <AdminLockedNote />}
        </div>
    );
};
