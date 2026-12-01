import { describe, expect, it } from 'vitest';
import { isMedicalDataPublishingRace, medicalDataCheckErrorMessage } from './medical-data.helpers';

const t = (key: string) => `fr:${key}`;
// as joined by `check_now` in data_update.rs
const race =
    'medical-data: Bad signature: The signature verification failed (a new version may be being published right now, try again in a few minutes)';

describe('the publishing race of a medical rules check', () => {
    it('is told apart from other failures', () => {
        expect(isMedicalDataPublishingRace(race)).toBe(true);
        expect(isMedicalDataPublishingRace('medical-data: network unreachable')).toBe(false);
    });

    it('is explained in the user language, other errors as they are', () => {
        expect(medicalDataCheckErrorMessage(race, t)).toBe(
            'fr:A new version may be being published right now: try again in a few minutes.'
        );
        expect(medicalDataCheckErrorMessage('offline', t)).toBe('offline');
    });
});
