/** `https://turn.plumed.fr` gives `turn.plumed.fr`. */
export const relayHost = (origin: string): string => {
    try {
        return new URL(origin).host;
    } catch {
        return origin;
    }
};

export type RelayState =
    /** No session yet: the relay tried first, then its backups. */
    | { kind: 'planned'; first: string; backups: string[] }
    /** The session uses the first relay. */
    | { kind: 'first'; relay: string }
    /** The relays before `relay` did not answer, the session uses a backup. */
    | { kind: 'backup'; relay: string; failed: string[] };

/** What to say about the relays, from the ordered candidates and the one in use (hosts only). */
export const relayState = (relays: string[], inUse: string | null): RelayState | null => {
    if (inUse != null) {
        const index = relays.indexOf(inUse);
        if (index > 0) {
            return { kind: 'backup', relay: relayHost(inUse), failed: relays.slice(0, index).map(relayHost) };
        }
        return { kind: 'first', relay: relayHost(inUse) };
    }
    if (relays.length > 0) {
        return { kind: 'planned', first: relayHost(relays[0]), backups: relays.slice(1).map(relayHost) };
    }
    return null;
};
