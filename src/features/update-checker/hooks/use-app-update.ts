import { createElement, useEffect, useRef, useState } from 'react';
import { Channel, invoke } from '@tauri-apps/api/core';
import { relaunch } from '@tauri-apps/plugin-process';
import { toast } from 'react-toastify';
import { AppUpdateFailure } from '../app-update-failure/app-update-failure';
import { AppUpdateOffer, refreshAppUpdateOffer } from './use-app-update-offer';
import { logError } from '@/components/lib/log';
import { i18n } from '@/i18n';

// Plumed fork (written with Claude Code): checking for and installing an app
// update (the work runs in Rust, `src-tauri/src/app_update.rs`), shared by the
// sidebar button and PhoneMic's "update Plumed" offer.
export const useAppUpdate = () => {
    const [isChecking, setIsChecking] = useState(false);
    const [updateAvailable, setUpdateAvailable] = useState(false);
    const [isInstalling, setIsInstalling] = useState(false);
    const [downloadProgress, setDownloadProgress] = useState(0);
    const [showUpToDate, setShowUpToDate] = useState(false);
    const upToDateTimeoutRef = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);

    useEffect(
        () => () => {
            if (upToDateTimeoutRef.current) clearTimeout(upToDateTimeoutRef.current);
        },
        []
    );

    /** `manual` checks even when the automatic check is disabled. Resolves to whether an update was found. */
    const checkForUpdates = async (manual: boolean) => {
        try {
            setIsChecking(true);
            const found = (await invoke<AppUpdateOffer | null>('check_app_update', { manual })) !== null;
            setUpdateAvailable(found);
            void refreshAppUpdateOffer();
            setShowUpToDate(manual && !found);
            if (manual && !found) {
                if (upToDateTimeoutRef.current) clearTimeout(upToDateTimeoutRef.current);
                upToDateTimeoutRef.current = setTimeout(() => setShowUpToDate(false), 3000);
            }
            return found;
        } catch (e) {
            logError('Failed to check for updates', e);
            return false;
        } finally {
            setIsChecking(false);
        }
    };

    const installUpdate = async () => {
        try {
            setIsInstalling(true);
            setDownloadProgress(0);
            const onProgress = new Channel<number>();
            onProgress.onmessage = setDownloadProgress;
            await invoke('install_app_update', { onProgress });
            try {
                await relaunch();
            } catch (e) {
                logError('Failed to relaunch after install', e);
            }
        } catch (e) {
            // the Rust MEETING_RUNNING error of app_update::quiet
            if (e === 'meeting-running') {
                toast.error(i18n.t('Stop the meeting before installing the update.'));
                return;
            }
            logError('Failed to install update', e);
            toast.error(createElement(AppUpdateFailure, { detail: String(e) }), { autoClose: false });
        } finally {
            setIsInstalling(false);
            setDownloadProgress(0);
        }
    };

    return {
        isChecking,
        updateAvailable,
        setUpdateAvailable,
        isInstalling,
        downloadProgress,
        showUpToDate,
        checkForUpdates,
        installUpdate,
    };
};
