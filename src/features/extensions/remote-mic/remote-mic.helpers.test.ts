import { describe, expect, it } from 'vitest';
import { relayHost, relayState } from './remote-mic.helpers';

const RELAYS = ['https://turn.plumed.fr', 'https://phonemic.plumed.olicorne.org'];

describe('relayHost', () => {
    it('keeps the host of an origin', () => {
        expect(relayHost('https://turn.plumed.fr')).toBe('turn.plumed.fr');
        expect(relayHost('https://relay.example.org:8443')).toBe('relay.example.org:8443');
    });

    it('leaves something that is not a URL as it is', () => {
        expect(relayHost('not a url')).toBe('not a url');
    });
});

describe('relayState', () => {
    it('lists the backups before a session', () => {
        expect(relayState(RELAYS, null)).toEqual({
            kind: 'planned',
            first: 'turn.plumed.fr',
            backups: ['phonemic.plumed.olicorne.org'],
        });
    });

    it('names the first relay when it answered', () => {
        expect(relayState(RELAYS, RELAYS[0])).toEqual({ kind: 'first', relay: 'turn.plumed.fr' });
    });

    it('says which relays did not answer when a backup is used', () => {
        expect(relayState(RELAYS, RELAYS[1])).toEqual({
            kind: 'backup',
            relay: 'phonemic.plumed.olicorne.org',
            failed: ['turn.plumed.fr'],
        });
    });

    it('names a relay in use even when the list is not known yet', () => {
        expect(relayState([], RELAYS[1])).toEqual({ kind: 'first', relay: 'phonemic.plumed.olicorne.org' });
    });

    it('says nothing without any relay', () => {
        expect(relayState([], null)).toBeNull();
    });
});
