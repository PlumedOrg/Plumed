import { ReactNode, useState } from 'react';
import { Check, Download, Loader2, QrCode, ShieldCheck, Smartphone, X } from 'lucide-react';
import { Typography } from '@/components/typography';
import { WarningNote } from '@/components/warning-note';
import { Page } from '@/components/page';
import { useTranslation } from '@/i18n';
import { RemoteMicSnapshot } from '../remote-mic.types';
import { useAppUpdate } from '@/features/update-checker/hooks/use-app-update';

/** Checks on demand (even with the automatic check disabled), then installs and relaunches. */
const UpdatePlumed = () => {
    const { t } = useTranslation();
    const { isChecking, isInstalling, checkForUpdates, installUpdate } = useAppUpdate();
    const busy = isChecking || isInstalling;
    const update = async () => {
        if (await checkForUpdates(true)) await installUpdate();
    };
    return (
        <Page.PrimaryButton onClick={() => void update()} disabled={busy}>
            {busy ? <Loader2 className="w-4 h-4 animate-spin" /> : <Download className="w-4 h-4" />}
            {t('Update Plumed')}
        </Page.PrimaryButton>
    );
};

interface RemoteMicSessionProps {
    snapshot: RemoteMicSnapshot;
    start: () => void;
    stop: () => void;
    confirm: (fingerprint: string, accepted: boolean) => void;
}

/** The click only binds the phone it was shown for: `fingerprint` identifies it. */
const Candidate = ({
    fingerprint,
    confirm,
}: {
    fingerprint: string;
    confirm: (fingerprint: string, accepted: boolean) => void;
}) => {
    const { t } = useTranslation();
    return (
        <div className="flex flex-col items-center gap-4">
            <Typography.Paragraph className="text-center">
                {t('A phone scanned the QR code. Connect it?')}
            </Typography.Paragraph>
            <div className="flex gap-3">
                <Page.PrimaryButton size="sm" onClick={() => confirm(fingerprint, true)}>
                    <Check className="w-4 h-4" />
                    {t('Connect')}
                </Page.PrimaryButton>
                <Page.SecondaryButton size="sm" onClick={() => confirm(fingerprint, false)}>
                    <X className="w-4 h-4" />
                    {t('Refuse')}
                </Page.SecondaryButton>
            </div>
        </div>
    );
};

/** QR beside its instructions (stacked on a narrow window), sized with the
 * window height so the popup fits without scrolling down to 720 px. */
const PairingQr = ({ qr, hint, children }: { qr: string | null; hint: string; children?: ReactNode }) => (
    <div className="flex flex-col items-center gap-4 sm:flex-row">
        {qr != null && (
            <img
                src={qr}
                alt="QR code"
                className="size-[clamp(160px,32vh,240px)] shrink-0 rounded-lg border border-border bg-white"
            />
        )}
        <div className="flex flex-col items-center gap-3 sm:items-start">
            <Typography.Paragraph className="text-center sm:text-left">{hint}</Typography.Paragraph>
            {children}
        </div>
    </div>
);

/** Hidden behind a click: a QR left on screen while a phone is connected is
 * one photo away from replacing that phone (the desktop still asks to confirm). */
const SwitchPhone = ({ qr }: { qr: string | null }) => {
    const { t } = useTranslation();
    const [shown, setShown] = useState(false);
    if (!shown) {
        return (
            <Page.SecondaryButton size="sm" onClick={() => setShown(true)}>
                <QrCode className="w-4 h-4" />
                {t('Pair another phone')}
            </Page.SecondaryButton>
        );
    }
    return <PairingQr qr={qr} hint={t('To switch to another phone, scan this QR code with it.')} />;
};

const Body = ({ snapshot, start, stop, confirm }: RemoteMicSessionProps) => {
    const { t } = useTranslation();
    const stopButton = (
        <Page.SecondaryButton size="sm" onClick={stop}>
            {t('Disconnect')}
        </Page.SecondaryButton>
    );

    switch (snapshot.status) {
        case 'stopped':
            return (
                <>
                    {snapshot.error != null && (
                        <Typography.Paragraph className="text-center text-yellow-300/90">
                            {t(snapshot.error, snapshot.error_params ?? {})}
                        </Typography.Paragraph>
                    )}
                    {snapshot.update_app && <UpdatePlumed />}
                    <Page.PrimaryButton onClick={start}>
                        <Smartphone className="w-4 h-4" />
                        {t('Connect a phone')}
                    </Page.PrimaryButton>
                </>
            );
        case 'starting':
            return (
                <Typography.Paragraph className="flex items-center gap-2">
                    <Loader2 className="w-4 h-4 animate-spin" />
                    {t('Connecting to the relay')}
                </Typography.Paragraph>
            );
        case 'waiting':
            return (
                <PairingQr qr={snapshot.qr} hint={t('Scan this QR code with the phone camera.')}>
                    {stopButton}
                </PairingQr>
            );
        case 'verify':
            return (
                <>
                    {snapshot.fingerprint != null && <Candidate fingerprint={snapshot.fingerprint} confirm={confirm} />}
                    {stopButton}
                </>
            );
        case 'connected':
            return (
                <>
                    <Typography.Paragraph className="flex items-center gap-2 text-center">
                        <ShieldCheck className="w-5 h-5 text-green-400" />
                        {t('Phone connected. Dictate on the phone: the text is pasted here.')}
                    </Typography.Paragraph>
                    <SwitchPhone qr={snapshot.qr} />
                    {stopButton}
                </>
            );
    }
};

/** A warning from the running session (`Snapshot.warning`, a translation key). */
const SessionWarning = ({ snapshot }: { snapshot: RemoteMicSnapshot }) => {
    const { t } = useTranslation();
    if (snapshot.warning == null || snapshot.status === 'stopped') {
        return null;
    }
    return <WarningNote data-testid="remote-mic-warning">{t(snapshot.warning)}</WarningNote>;
};

export const RemoteMicSession = (props: RemoteMicSessionProps) => (
    <div className="flex flex-col items-center gap-4 py-2">
        <SessionWarning snapshot={props.snapshot} />
        <Body {...props} />
    </div>
);
