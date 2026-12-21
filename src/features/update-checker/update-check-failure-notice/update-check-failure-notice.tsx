import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { toast } from 'react-toastify';
import { Button } from '@/components/button';
import { ErrorLines } from '@/components/error-lines';
import { logError } from '@/components/lib/log';
import { useTranslation } from '@/i18n';
import { OfflineUpdateActions } from '@/features/offline-update/offline-update-actions';
import { medicalDataCheckErrorMessage } from '@/features/medical-data/medical-data.helpers';
import { failureTitle, UpdateCheckFailure } from './update-check-failure-notice.helpers';

const TOAST_ID = 'update-check-failed';
/** Long enough to read the sentence and click "More info", which keeps it open. */
const AUTO_CLOSE_MS = 20_000;

interface UpdateCheckFailureBodyProps {
    failure: UpdateCheckFailure;
}

/** One sentence; the errors of each source and the offline update only on request. */
export const UpdateCheckFailureBody = ({ failure }: UpdateCheckFailureBodyProps) => {
    const { t } = useTranslation();
    const [expanded, setExpanded] = useState(false);
    const expand = () => {
        setExpanded(true);
        toast.update(TOAST_ID, { autoClose: false });
    };

    return (
        <div className="flex flex-col gap-2 text-sm" data-testid="update-check-failed">
            <p>{failureTitle(failure, t)}</p>
            {expanded ? (
                <>
                    {failure.app != null && (
                        <ErrorLines title={t('Plumed')} detail={failure.app} data-testid="update-check-failed-app" />
                    )}
                    {failure.rules != null && (
                        <ErrorLines
                            title={t('Medical rules')}
                            detail={medicalDataCheckErrorMessage(failure.rules, t)}
                            data-testid="update-check-failed-rules"
                        />
                    )}
                    <OfflineUpdateActions
                        request={{ focus: failure.rules != null ? 'rules' : 'app' }}
                        data-testid="update-check-offline"
                    />
                </>
            ) : (
                <Button
                    variant="secondary"
                    size="sm"
                    className="self-start"
                    onClick={expand}
                    data-testid="update-check-more"
                >
                    {t('More info')}
                </Button>
            )}
        </div>
    );
};

// Plumed fork (written with Claude Code): a short notice when the automatic
// update checks (app, medical rules) failed, every source of each listed only
// behind "More info" (an offline computer used to get a wall of red lines).
// The backend hands the failure out once per launch, so the notice never
// shows twice, even when the page is opened again.
export const UpdateCheckFailureNotice = () => {
    useEffect(() => {
        const show = () => {
            invoke<UpdateCheckFailure | null>('take_update_check_failure')
                .then((failure) => {
                    if (failure != null) {
                        toast.warning(<UpdateCheckFailureBody failure={failure} />, {
                            toastId: TOAST_ID,
                            autoClose: AUTO_CLOSE_MS,
                        });
                    }
                })
                .catch((e) => logError('Failed to read the update check result', e));
        };
        show();
        const unlisten = listen('update-check-failed', show);
        return () => {
            void unlisten.then((stop) => stop());
        };
    }, []);

    return null;
};
