import { Globe } from 'lucide-react';
import { SettingsUI } from '@/components/settings-ui';
import { Typography } from '@/components/typography';
import { useTranslation } from '@/i18n';
import { MedicalDataSettings } from '@/features/medical-data/medical-data-settings/medical-data-settings';
import { useMedicalDataStatus } from '@/features/medical-data/hooks/use-medical-data-status';
import { useTelemetryAvailable } from '@/features/telemetry/hooks/use-telemetry-available';
import { TelemetrySettings } from '../telemetry-settings/telemetry-settings';
import { AppUpdateSettings } from '../app-update-settings/app-update-settings';

// Plumed fork (written with Claude Code): the "Online" tab of the System page
// gathers everything that makes Plumed reach the network, with an intro that
// says what goes online and when. Each part is listed only when this build has
// it: usage statistics need a Umami website id, medical rules updates the
// signing public key (see docs/ARCHITECTURE.md). The app update channel
// is always listed.
export const OnlineSettings = () => {
    const { t } = useTranslation();
    const telemetryAvailable = useTelemetryAvailable();
    const { status: medicalDataStatus } = useMedicalDataStatus();
    const medicalDataAvailable = medicalDataStatus?.available === true;

    return (
        <div className="space-y-6" data-testid="online-settings">
            <SettingsUI.Container className="space-y-3 p-4">
                <Typography.Title className="flex items-center gap-2">
                    <Globe className="w-4 h-4 text-muted-foreground" />
                    {t('What goes online')}
                </Typography.Title>
                <Typography.Paragraph>
                    {t(
                        'Plumed transcribes on your computer: your voice, your text and your lists never leave it. Only these connections exist:'
                    )}
                </Typography.Paragraph>
                <ul className="list-disc space-y-2 pl-5 text-sm text-muted-foreground">
                    <li>
                        {t(
                            'App updates (below): at every start, then once a day if it stays open, Plumed downloads a small file from GitHub (latest.json), or else from the Plumed relay, to see whether a newer version exists. An update is only installed when you click it, and only if its signature is valid.'
                        )}
                    </li>
                    <li>
                        {t(
                            'Speech model: downloaded once, when you choose it (Model tab), from Hugging Face or else from the Plumed relay (models.plumed.fr, or models.plumed.olicorne.org when that domain is blocked). Like any website, they see your IP address, nothing else.'
                        )}
                    </li>
                    {medicalDataAvailable && (
                        <li>
                            {t(
                                'Medical rules updates (below): at every start, then once a day if it stays open, Plumed asks GitHub (or else the Plumed relay) whether newer signed medical lists exist. Off unless you agreed; nothing is downloaded without your click.'
                            )}
                        </li>
                    )}
                    <li>
                        {t(
                            'PhoneMic, only if you turn it on, carries the audio of your phone through a relay, encrypted end to end.'
                        )}
                    </li>
                    <li>
                        {t(
                            'Bug report: opening "Report a bug" tests whether GitHub, Hugging Face and the Plumed relays answer, with a plain download and no identifier, so the report can say which ones are blocked.'
                        )}
                    </li>
                    {telemetryAvailable && (
                        <li>
                            {t(
                                'Anonymous usage statistics (below): aggregated counts sent at most once a day on days you use Plumed. Off unless you agreed.'
                            )}
                        </li>
                    )}
                </ul>
            </SettingsUI.Container>
            <SettingsUI.Container>
                <AppUpdateSettings />
            </SettingsUI.Container>
            <MedicalDataSettings />
            {telemetryAvailable && (
                <SettingsUI.Container>
                    <TelemetrySettings />
                </SettingsUI.Container>
            )}
        </div>
    );
};
