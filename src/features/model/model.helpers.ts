// Plumed fork (written with Claude Code): what the model screens show.
import { formatData } from '@/features/home/statistics/statistics.helpers';
import { ModelDownloadError, ModelDownloadProgress, ModelSource, ModelStatus, OfflineInstallError } from './types';
import { formatPercent } from '@/utils/format-percent';

type Translate = (key: string, options?: Record<string, string>) => string;

/** No model to transcribe with: the download dialog must open. */
export const isModelMissing = (status: ModelStatus): boolean => status.active == null && !status.dev;

/** A size in bytes, for example "668 MB". */
export const formatBytes = (bytes: number, t: Translate, language: string): string =>
    formatData(bytes / 1_000_000, language, { MB: t('MB'), GB: t('GB'), TB: t('TB') });

/** Seconds left at the current speed, null while it is unknown. */
export const secondsLeft = (progress: ModelDownloadProgress): number | null => {
    if (progress.speed <= 0) {
        return null;
    }
    return Math.max(0, (progress.total - progress.downloaded) / progress.speed);
};

/** "12 s left", "about 4 min left". */
export const formatEta = (seconds: number | null, t: Translate): string => {
    if (seconds == null) {
        return t('estimating the time left');
    }
    if (seconds < 60) {
        return t('{{seconds}} s left', { seconds: String(Math.ceil(seconds)) });
    }
    return t('about {{minutes}} min left', { minutes: String(Math.ceil(seconds / 60)) });
};

/** "45% · 12.3 MB/s · about 4 min left". */
export const progressLabel = (progress: ModelDownloadProgress, t: Translate, language: string): string => {
    const percent = progress.total > 0 ? Math.floor((progress.downloaded * 100) / progress.total) : 0;
    const speed = `${formatBytes(progress.speed, t, language)}/s`;
    return `${formatPercent(percent)} · ${speed} · ${formatEta(secondsLeft(progress), t)}`;
};

export const sourceLabel = (source: ModelSource, t: Translate): string => {
    switch (source) {
        case 'hugging_face':
            return t('Hugging Face');
        case 'relay':
            return t('the Plumed relay');
        case 'offline':
            return t('files you downloaded');
    }
};

/** A typed backend error (serialized with a `kind` tag). */
const isKindError = <E extends { kind: string }>(error: unknown): error is E =>
    typeof error === 'object' && error != null && 'kind' in error;

/** Why the download stopped, in the user's language, for `ErrorLines`. */
export interface DownloadErrorParts {
    title: string;
    /** The technical cause, one source per "; " part. */
    detail?: string;
}

export const downloadErrorParts = (error: unknown, t: Translate, language: string): DownloadErrorParts => {
    if (!isKindError<ModelDownloadError>(error)) {
        return { title: t('The download failed.'), detail: String(error) };
    }
    switch (error.kind) {
        case 'network':
            return { title: t('Neither Hugging Face nor the Plumed relay could be reached.'), detail: error.detail };
        case 'disk_space':
            return {
                title: t('Not enough disk space: {{needed}} needed, {{available}} free.', {
                    needed: formatBytes(error.needed, t, language),
                    available: formatBytes(error.available, t, language),
                }),
            };
        case 'checksum':
            return { title: t('The file {{file}} kept arriving damaged.', { file: error.file }) };
        case 'cancelled':
            return { title: t('Download cancelled.') };
        case 'busy':
            return { title: t('Another model is being downloaded.') };
        case 'unavailable':
            return { title: t('This model is not available yet.') };
        case 'io':
            return { title: t('The model could not be saved.'), detail: error.detail };
    }
};

/** Why the offline install installed nothing, for `ErrorLines`. */
export const offlineInstallErrorParts = (error: unknown, t: Translate): DownloadErrorParts => {
    if (!isKindError<OfflineInstallError>(error)) {
        return { title: t('Nothing was installed.'), detail: String(error) };
    }
    switch (error.kind) {
        case 'missing':
            return { title: t('Files missing or damaged:'), detail: error.files.join('; ') };
        case 'busy':
            return { title: t('This model is being downloaded.') };
        case 'unavailable':
            return { title: t('This model is not available yet.') };
        case 'io':
            return { title: t('The model could not be saved.'), detail: error.detail };
    }
};
