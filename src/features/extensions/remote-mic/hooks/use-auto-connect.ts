import { useEffect, useRef } from 'react';
import { RemoteMicSnapshot } from '../remote-mic.types';

/** What the popup needs from the session to decide on an automatic start. */
interface AutoConnectSession {
    /** False until the first real state is known (the initial snapshot is a placeholder). */
    loaded: boolean;
    snapshot: RemoteMicSnapshot;
    start: () => void;
}

// Plumed fork (written with Mistral Vibe): opening the session popup on a
// stopped, error-free session starts the connection directly (QR code), so
// the relay dialog's OK and the Connect buttons never ask twice. Evaluated
// once per popup open, once the first state is known: a later Disconnect
// never restarts the session, and the popup's connect button remains to
// retry after an error or a required app update.
export const useAutoConnect = (session: AutoConnectSession) => {
    const evaluated = useRef(false);
    useEffect(() => {
        if (evaluated.current || !session.loaded) {
            return;
        }
        evaluated.current = true;
        if (session.snapshot.status === 'stopped' && session.snapshot.error == null && !session.snapshot.update_app) {
            session.start();
        }
    }, [session.loaded, session.snapshot, session.start]);
};
