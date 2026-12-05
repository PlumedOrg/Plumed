import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from '@/components/dialog';
import { Page } from '@/components/page';
import { useTranslation } from '@/i18n';
import { ReportBugButton } from '@/features/bug-report/report-bug-button/report-bug-button';
import { RulesOfflineRow } from '@/features/medical-data/rules-offline-row/rules-offline-row';
import { ModelOfflineRow } from '@/features/model/model-offline-row/model-offline-row';
import { AppOfflineRow } from '@/features/update-checker/app-offline-row/app-offline-row';
import { closeOfflineUpdate, useOfflineUpdateRequest } from './offline-update-store';

// Plumed fork (written with Claude Code): the one offline update window, for
// networks where Plumed cannot download but the browser can. One row per thing
// to update (the models whose download failed, the rules, the app), each with
// the direct link of every file and what picks the downloaded files. Mounted
// once in the sidebar, opened by `openOfflineUpdate` on the row that failed.
export const OfflineUpdateDialog = () => {
    const { t } = useTranslation();
    const request = useOfflineUpdateRequest();

    return (
        <Dialog open={request != null} onOpenChange={(value) => !value && closeOfflineUpdate()}>
            <DialogContent className="max-w-2xl max-h-[85vh] overflow-y-auto" data-testid="offline-update-dialog">
                <DialogHeader>
                    <DialogTitle>{t('Offline update')}</DialogTitle>
                    <DialogDescription>
                        {t(
                            'When Plumed cannot download by itself, download the files with your browser, then choose them here. Plumed checks them before installing.'
                        )}
                    </DialogDescription>
                </DialogHeader>
                {request != null && (
                    <div className="space-y-3">
                        {request.models != null && (
                            <ModelOfflineRow models={request.models} focused={request.focus === 'models'} />
                        )}
                        <RulesOfflineRow focused={request.focus === 'rules'} onInstalled={request.onRulesInstalled} />
                        <AppOfflineRow focused={request.focus === 'app'} />
                    </div>
                )}
                <DialogFooter>
                    <ReportBugButton data-testid="offline-update-bug-report" />
                    <Page.SecondaryButton onClick={closeOfflineUpdate} data-testid="offline-update-close">
                        {t('Close')}
                    </Page.SecondaryButton>
                </DialogFooter>
            </DialogContent>
        </Dialog>
    );
};
