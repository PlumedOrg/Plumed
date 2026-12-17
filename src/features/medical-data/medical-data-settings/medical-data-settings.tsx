import { useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { Loader2 } from 'lucide-react';
import { toast } from 'react-toastify';
import { Button } from '@/components/button';
import { SettingsUI } from '@/components/settings-ui';
import { Switch } from '@/components/switch';
import { Typography } from '@/components/typography';
import { useTranslation } from '@/i18n';
import { useMedicalDataChangeToast } from '../hooks/use-medical-data-change-toast';
import { useAdminPolicy } from '@/features/admin-policy/hooks/use-admin-policy';
import { locksMedicalDataUpdates } from '@/features/admin-policy/admin-policy.helpers';
import { AdminLockedNote } from '@/features/admin-policy/admin-locked-note';
import { RulesFailure, RulesOfflineActions } from '../rules-offline-actions/rules-offline-actions';
import { MedicalDataUpdateDialog } from '../medical-data-update-dialog/medical-data-update-dialog';
import { useMedicalDataStatus } from '../hooks/use-medical-data-status';
import {
    isMedicalDataPublishingRace,
    medicalDataCheckErrorMessage,
    medicalDataLastCheckLabel,
    medicalDataVersionLabel,
} from '../medical-data.helpers';
import { MedicalDataChange, MedicalDataOffer, MedicalDataSetKind } from '../types';
import { logError } from '@/components/lib/log';

const SET_KINDS: MedicalDataSetKind[] = ['medical', 'dictation'];

// Plumed fork (written with Claude Code): which medical and dictation rules are in use, the
// startup check toggle with the last check result, "Check now", the offline
// update and "Return to the bundled data". Hidden in builds
// without the signing public key.
export const MedicalDataSettings = () => {
    const { t, i18n } = useTranslation();
    const showChange = useMedicalDataChangeToast();
    const policy = useAdminPolicy();
    const locked = locksMedicalDataUpdates(policy);
    const { status, refresh } = useMedicalDataStatus();
    const [offer, setOffer] = useState<MedicalDataOffer | null>(null);
    const [busy, setBusy] = useState(false);

    if (status == null || !status.available) {
        return null;
    }

    const whileBusy = async (job: () => Promise<void>) => {
        setBusy(true);
        try {
            await job();
        } finally {
            setBusy(false);
        }
    };

    // Also counts as the answer to the first launch question.
    const setCheckEnabled = async (enabled: boolean) => {
        try {
            await invoke('set_medical_data_update_check', { enabled });
        } catch (e) {
            toast.error(t('Failed to save the medical rules update setting'));
            logError('Failed to save the medical rules update setting', e);
        }
        refresh();
    };

    const checkNow = () =>
        whileBusy(async () => {
            try {
                const found = await invoke<MedicalDataOffer | null>('check_medical_data_update');
                if (found == null) {
                    toast.info(t('The medical rules is up to date.'));
                }
                setOffer(found);
            } catch (e) {
                if (isMedicalDataPublishingRace(e)) {
                    // the backend keeps checking and opens the update dialog once the files match
                    toast.info(t('A new version is being published: it will be offered in a few minutes.'));
                } else {
                    toast.error(
                        <RulesFailure
                            title={t('Could not check for rules updates.')}
                            detail={medicalDataCheckErrorMessage(e, t)}
                            onInstalled={refresh}
                        />,
                        { autoClose: false }
                    );
                }
            }
            refresh();
        });

    const returnToBundled = () =>
        whileBusy(async () => {
            try {
                showChange(await invoke<MedicalDataChange>('reset_medical_data'));
                refresh();
            } catch (e) {
                toast.error(`${t('Failed to return to the bundled medical rules')}: ${String(e)}`);
            }
        });

    return (
        <SettingsUI.Container>
            <SettingsUI.Item>
                <SettingsUI.Description className="w-150" factoryDefault={t('Off')}>
                    <Typography.Title>{t('Medical rules updates')}</Typography.Title>
                    {SET_KINDS.map((kind) => (
                        <Typography.Paragraph key={kind} data-testid={`medical-data-version-${kind}`}>
                            {medicalDataVersionLabel(kind, status, t)}
                        </Typography.Paragraph>
                    ))}
                    <Typography.Paragraph className="text-xs">
                        {t(
                            'At startup, asks GitHub (or else the Plumed relay) whether newer signed rules exist for this model, and also newer dictation rules. Nothing is downloaded without your click, and your own edits are kept.'
                        )}
                    </Typography.Paragraph>
                    <Typography.Paragraph className="text-xs" data-testid="medical-data-last-check">
                        {medicalDataLastCheckLabel(status.last_check, t, i18n.language)}
                    </Typography.Paragraph>
                    {locked && <AdminLockedNote />}
                </SettingsUI.Description>
                <Switch
                    checked={status.check_enabled}
                    disabled={locked}
                    onCheckedChange={(enabled) => void setCheckEnabled(enabled)}
                    aria-label={t('Check for medical rules updates at startup and daily')}
                    data-testid="medical-data-update-check"
                />
            </SettingsUI.Item>
            <div className="flex items-center gap-2 px-4 pb-2">
                <Button
                    variant="secondary"
                    size="sm"
                    disabled={busy || locked}
                    onClick={() => void checkNow()}
                    data-testid="medical-data-check-now"
                >
                    {busy && <Loader2 className="h-4 w-4 animate-spin" />}
                    {t('Check now')}
                </Button>
                {status.downloaded_version != null && (
                    <Button
                        variant="ghost"
                        size="sm"
                        disabled={busy}
                        onClick={() => void returnToBundled()}
                        data-testid="medical-data-reset"
                    >
                        {t('Return to the bundled data')}
                    </Button>
                )}
            </div>
            <div className="flex flex-col gap-2 px-4 pb-4">
                <Typography.Paragraph className="text-xs">{t('No access to GitHub from Plumed?')}</Typography.Paragraph>
                <RulesOfflineActions onInstalled={refresh} withBugReport={false} />
            </div>
            <MedicalDataUpdateDialog offer={offer} onClose={() => setOffer(null)} onInstalled={refresh} />
        </SettingsUI.Container>
    );
};
