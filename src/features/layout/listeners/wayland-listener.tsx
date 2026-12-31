import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { listen, UnlistenFn } from '@tauri-apps/api/event';
import { toast } from 'react-toastify';
import { useTranslation } from '@/i18n';
import { Button } from '@/components/button';
import { useLinuxDistroInfo } from '@/components/hooks/use-linux-session-type';
import uinputRulesFile from '../../../../packaging/linux/60-plumed-uinput.rules?raw';
import { logError, logWarn } from '@/components/lib/log';

const INJECT_TOAST_ID = 'wayland-inject-unavailable';

interface WaylandInjectState {
    available: boolean;
    last_error: string | null;
    last_error_kind: 'init' | 'write' | null;
}

const unsubscribeAll = (promises: Promise<UnlistenFn>[]) => {
    promises.forEach((p) => {
        p.then((fn) => fn()).catch((e) => logWarn('Failed to unlisten Wayland event', e));
    });
};

/** The rule lines of the packaging file, without its comments. */
const UINPUT_RULE = uinputRulesFile
    .split('\n')
    .filter((line) => line.trim() !== '' && !line.startsWith('#'))
    .join('\n');

const UINPUT_FIX_COMMAND = `sudo tee /etc/udev/rules.d/60-plumed-uinput.rules > /dev/null <<'EOF'
${UINPUT_RULE}
EOF
sudo udevadm control --reload-rules
sudo udevadm trigger --property-match=DEVNAME=/dev/uinput`;

const NIXOS_FIX_CONFIG = `boot.kernelModules = [ "uinput" ];
services.udev.extraRules = ''
  ${UINPUT_RULE}
'';`;

const InjectUnavailableBody = ({ state }: { state: WaylandInjectState }) => {
    const { t } = useTranslation();
    const distroInfo = useLinuxDistroInfo();
    const [copied, setCopied] = useState(false);
    const isInitFailure = state.last_error_kind === 'init';
    const isNixOS = distroInfo?.os_name?.toLowerCase().includes('nixos') ?? false;
    const fixText = isNixOS ? NIXOS_FIX_CONFIG : UINPUT_FIX_COMMAND;
    const copyLabel = isNixOS ? t('Copy') : t('Copy command');

    const handleCopy = async () => {
        try {
            await navigator.clipboard.writeText(fixText);
            setCopied(true);
            setTimeout(() => setCopied(false), 2000);
        } catch (e) {
            logError('Failed to copy fix command', e);
        }
    };

    return (
        <div className="flex flex-col gap-2">
            <p className="text-sm">
                {isInitFailure
                    ? t(
                          'Wayland keystroke injection is unavailable: Plumed could not open /dev/uinput. Automatic paste and Direct typing will fail, but dictations are saved in Dicter history.'
                      )
                    : t(
                          'Wayland keystroke injection failed. The next paste will retry with a fresh virtual keyboard. Dictations are saved in Dicter history.'
                      )}
            </p>
            {state.last_error && (
                <pre className="text-xs bg-muted rounded p-2 overflow-x-auto whitespace-pre-wrap break-all">
                    {state.last_error}
                </pre>
            )}
            {isInitFailure && (
                <>
                    <p className="text-xs text-muted-foreground">
                        {isNixOS
                            ? t(
                                  'Merge this into your existing NixOS configuration. If boot.kernelModules or services.udev.extraRules already exists, add these values to that definition instead of declaring it again. Then run sudo nixos-rebuild switch && sudo modprobe uinput, or reboot. After modprobe, log out and back in. The next paste retries automatically:'
                              )
                            : t(
                                  'Run this in a terminal, then log out and back in. The next paste retries automatically:'
                              )}
                    </p>
                    <pre className="text-[10px] bg-muted rounded p-2 overflow-x-auto whitespace-pre-wrap break-all">
                        {fixText}
                    </pre>
                    <Button
                        type="button"
                        variant="default"
                        size="sm"
                        onClick={handleCopy}
                        disabled={copied}
                        className="self-start"
                    >
                        {copied ? t('Copied!') : copyLabel}
                    </Button>
                </>
            )}
        </div>
    );
};

/**
 * Surfaces Wayland-specific failure events from the backend as toast
 * warnings. Each event uses a stable toastId so repeated emissions do
 * not spam the user: react-toastify dedupes by id.
 */
export const WaylandListener = () => {
    useEffect(() => {
        let active = true;
        let receivedStateEvent = false;
        const showUnavailable = (state: WaylandInjectState) => {
            if (state.available || !state.last_error) {
                return;
            }
            toast.warning(<InjectUnavailableBody state={state} />, {
                toastId: INJECT_TOAST_ID,
                autoClose: false,
            });
        };
        const unavailableListener = listen<WaylandInjectState | null>('wayland-inject-unavailable', (event) => {
            // A null payload carries no state; leave rehydration able to supply it.
            if (!event.payload) {
                return;
            }
            receivedStateEvent = true;
            showUnavailable(event.payload);
        });
        const unlistens: Promise<UnlistenFn>[] = [
            unavailableListener,
            listen('wayland-inject-available', () => {
                receivedStateEvent = true;
                toast.dismiss(INJECT_TOAST_ID);
            }),
        ];

        // Register both first, then rehydrate the last state. An event cannot
        // fall between the query and listener registration during startup.
        // A newer event also wins over a stale query response.
        Promise.all(unlistens)
            .then(() => (active ? invoke<WaylandInjectState | null>('get_wayland_inject_state') : null))
            .then((state) => {
                if (active && !receivedStateEvent && state) {
                    showUnavailable(state);
                }
            })
            .catch((e) => logWarn('Failed to listen or query Wayland injection state', e));

        return () => {
            active = false;
            unsubscribeAll(unlistens);
        };
    }, []);

    return null;
};
