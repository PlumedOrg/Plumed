import {
    MedicalDataCheckReport,
    MedicalDataSetError,
    MedicalDataSetKind,
    MedicalDataSetVersion,
    MedicalDataStatus,
} from './types';

type Translate = (key: string, options?: Record<string, string>) => string;

/** What a set holds, as shown to the user. */
export const medicalDataSetName = (kind: MedicalDataSetKind, t: Translate): string =>
    kind === 'medical' ? t('drug and medical term rules') : t('dictation rules');

/** Example: "drug and medical term rules 2026.11.28.1, dictation rules 2026.11.30.1". */
export const medicalDataSetVersions = (sets: MedicalDataSetVersion[], t: Translate): string =>
    sets.map((set) => `${medicalDataSetName(set.kind, t)} ${set.version}`).join(', ');

/** "Version of the <set>: ..." line, naming the downloaded version when one is in use. */
export const medicalDataVersionLabel = (kind: MedicalDataSetKind, status: MedicalDataStatus, t: Translate): string => {
    const name = medicalDataSetName(kind, t);
    const [bundled, downloaded] =
        kind === 'medical'
            ? [status.bundled_version, status.downloaded_version]
            : [status.dictation_bundled_version, status.dictation_downloaded_version];
    return downloaded == null
        ? t('Version of the {{name}}: bundled {{bundled}}', { name, bundled })
        : t('Version of the {{name}}: downloaded {{downloaded}} (bundled {{bundled}})', { name, downloaded, bundled });
};

/** "Last check: <date>, <result>" line of the settings. */
export const medicalDataLastCheckLabel = (
    report: MedicalDataCheckReport | null,
    t: Translate,
    language: string
): string => {
    if (report == null) {
        return t('No check since Plumed started.');
    }
    const date = new Date(report.checked_at).toLocaleString(language);
    switch (report.outcome) {
        case 'up_to_date':
            return t('Last check: {{date}}, up to date.', { date });
        case 'update_found':
            return t('Last check: {{date}}, available: {{versions}}.', {
                date,
                versions: medicalDataSetVersions(report.found, t),
            });
        case 'failed':
            return t('Last check: {{date}}, failed ({{error}}).', { date, error: report.error });
    }
};

const isSetError = (error: unknown): error is MedicalDataSetError =>
    typeof error === 'object' && error != null && 'kind' in error;

/** Why downloaded files were refused, in the user's language. */
export const medicalDataSetErrorMessage = (error: unknown, t: Translate): string => {
    if (!isSetError(error)) {
        return String(error);
    }
    switch (error.kind) {
        case 'missing_file':
            return t('The file {{name}} is missing from the chosen files.', { name: error.name });
        case 'bad_signature':
            return t(
                'The signature does not match: these files were not published by the Plumed maintainer, or were changed.'
            );
        case 'invalid_manifest':
            return t('The manifest is not valid: {{detail}}', { detail: error.detail });
        case 'wrong_model':
            return t('These files are for the model {{model}}, Plumed uses {{expected}}.', {
                model: error.model,
                expected: error.expected,
            });
        case 'app_too_old':
            return t('These files need Plumed {{version}} or newer, update Plumed first.', {
                version: error.min_app_version,
            });
        case 'not_newer':
            return t('Version {{version}} is not newer than the data in use ({{active}}).', {
                version: error.version,
                active: error.active,
            });
        case 'file_mismatch':
            return t('The file {{name}} does not match the manifest (changed, or incomplete download).', {
                name: error.name,
            });
        case 'other':
            return error.detail;
    }
};

/** The end of a check error whose signature still did not match after a retry (`PUBLISHING_HINT` in data_update.rs). */
const PUBLISHING_HINT = 'a new version may be being published right now, try again in a few minutes';

/** Whether a check failed only because a new version is being published (GitHub serving files of two uploads). */
export const isMedicalDataPublishingRace = (error: unknown): boolean => String(error).includes(PUBLISHING_HINT);

/** Why an update check failed, in the user's language when it is the publishing race. */
export const medicalDataCheckErrorMessage = (error: unknown, t: Translate): string =>
    isMedicalDataPublishingRace(error)
        ? t('A new version may be being published right now: try again in a few minutes.')
        : String(error);
