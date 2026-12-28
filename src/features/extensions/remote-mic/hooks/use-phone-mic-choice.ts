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
            void relayConfirmed(imposedRelay);
        } else {
            setChoosingRelay(true);
        }
    };

    // Plumed fork (written with Mistral Vibe): the enabled setting is saved
    // before the popup opens, so the popup's automatic start never races the
    // save (remote_mic_start refuses while PhoneMic is still disabled).
    const relayConfirmed = async (origin: string) => {
        setChoosingRelay(false);
        settings.applySavedUrl(origin);
        await settings.setEnabled(true);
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
