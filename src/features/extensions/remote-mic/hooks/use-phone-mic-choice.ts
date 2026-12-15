import { useState } from 'react';
import { useAdminPolicy } from '@/features/admin-policy/hooks/use-admin-policy';
import { useRemoteMicSettings } from './use-remote-mic-settings';

// Plumed fork (written with Claude Code): PhoneMic is chosen as a source on
// the Accueil and Réunion pages. The first time, the relay is chosen (which
// enables PhoneMic), then the connection popup opens. A relay imposed by the
// administrator policy skips that choice.
export const usePhoneMicChoice = () => {
    const settings = useRemoteMicSettings();
    const imposedRelay = useAdminPolicy()?.phone_mic_relay ?? null;
    const [choosingRelay, setChoosingRelay] = useState(false);
    const [sessionOpen, setSessionOpen] = useState(false);

    const selectPhone = () => {
        if (settings.enabled) {
            setSessionOpen(true);
        } else if (imposedRelay != null) {
            relayConfirmed(imposedRelay);
        } else {
            setChoosingRelay(true);
        }
    };

    const relayConfirmed = (origin: string) => {
        setChoosingRelay(false);
        settings.applySavedUrl(origin);
        void settings.setEnabled(true);
        setSessionOpen(true);
    };

    /** Back to the computer microphone: PhoneMic off, the phone disconnected. */
    const disablePhone = () => {
        if (settings.enabled) {
            void settings.setEnabled(false);
        }
    };

    return {
        settings,
        enabled: settings.enabled,
        selectPhone,
        disablePhone,
        choosingRelay,
        cancelRelay: () => setChoosingRelay(false),
        relayConfirmed,
        sessionOpen,
        setSessionOpen,
    };
};

export type PhoneMicChoice = ReturnType<typeof usePhoneMicChoice>;
