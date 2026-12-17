import { SettingsUI } from '@/components/settings-ui';
import { Typography } from '@/components/typography';
import { Switch } from '@/components/switch';
import { Slider } from '@/components/slider';
import { ClipboardCheck, Eye, Maximize2, MoveHorizontal, Rows3, Ruler, Subtitles, Timer, Type } from 'lucide-react';
import { useOverlayState } from './hooks/use-overlay-state';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/select';
import { useTranslation } from '@/i18n';
import { Trans } from 'react-i18next';
import { AudioVisualizer } from '@/features/home/audio-visualizer/audio-visualizer';
import clsx from 'clsx';
import { VISUALIZER_CONFIG } from '@/overlay/visualizer-config';

// Plumed fork: factory values, the Rust `impl Default for AppSettings`.
const DEFAULT_RESULT_DURATION_SECS = 2;
const DEFAULT_TEXT_WIDTH_PX = 450;
const DEFAULT_FONT_SIZE_PX = 11;
const DEFAULT_MAX_LINES = 5;
const formatSeconds = (secs: number) => `${secs}s`;
const formatPixels = (value: number) => `${value}px`;

const LINE_HEIGHT_RATIO = 1.625;
const VERTICAL_PADDING_PX = 12;

// Plumed fork (written with Claude Code): the real-time preview comes last as it
// brings its own settings, which are greyed out (never hidden) while it is off.
export const OverlaySettings = () => {
    const {
        overlayMode,
        setOverlayMode,
        overlayPosition,
        setOverlayPosition,
        streamingPreview,
        setStreamingPreview,
        overlaySize,
        setOverlaySize,
        streamingTextWidth,
        streamingFontSize,
        streamingMaxLines,
        setStreamingTextSettings,
        resultPanelMode,
        setResultPanelMode,
        resultPanelDuration,
        setResultPanelDuration,
    } = useOverlayState();
    const { t } = useTranslation();

    return (
        <>
            <SettingsUI.Item>
                <div className="w-full space-y-2">
                    <span className="text-muted-foreground text-xs">{t('Preview')}</span>
                    <div className="dark flex flex-col items-center mx-auto">
                        {(() => {
                            const visualizer = (
                                <div
                                    className={clsx(
                                        'overflow-hidden flex items-center justify-center bg-black',
                                        VISUALIZER_CONFIG[overlaySize].className
                                    )}
                                >
                                    <AudioVisualizer
                                        level={0.5}
                                        bars={VISUALIZER_CONFIG[overlaySize].bars}
                                        rows={9}
                                        audioPixelWidth={VISUALIZER_CONFIG[overlaySize].pixelWidth}
                                        audioPixelHeight={VISUALIZER_CONFIG[overlaySize].pixelHeight}
                                    />
                                </div>
                            );
                            const streamingText = streamingPreview && (
                                <div
                                    className={clsx(
                                        'bg-black rounded-lg px-2.5 py-1.5 leading-relaxed font-sans text-white',
                                        overlayPosition === 'bottom' ? 'mb-0.5' : 'mt-0.5'
                                    )}
                                    style={{
                                        width: `${streamingTextWidth}px`,
                                        fontSize: `${streamingFontSize}px`,
                                        maxHeight: `${Math.ceil(streamingMaxLines * streamingFontSize * LINE_HEIGHT_RATIO) + VERTICAL_PADDING_PX}px`,
                                        overflow: 'hidden',
                                    }}
                                >
                                    {/* Plumed fork: a translated medical sample instead of upstream's English text. */}
                                    <Trans
                                        i18nKey="67-year-old patient admitted for community-acquired <hl>pneumonia</hl>. Started on <hl>amoxicillin</hl> with a good clinical course, no <hl>dyspnea</hl> at discharge. Plumed transcribes as you speak, entirely on your computer, so nothing leaves it..."
                                        components={{ hl: <span className="text-cyan-400" /> }}
                                    />
                                </div>
                            );
                            return overlayPosition === 'bottom' ? (
                                <>
                                    {streamingText}
                                    {visualizer}
                                </>
                            ) : (
                                <>
                                    {visualizer}
                                    {streamingText}
                                </>
                            );
                        })()}
                    </div>
                </div>
            </SettingsUI.Item>
            <SettingsUI.Separator />
            <SettingsUI.Item>
                <SettingsUI.Description
                    factoryDefault={t('{{value}}, on Wayland outside KDE, Hyprland and sway: {{wayland}}', {
                        value: t('While recording'),
                        wayland: t('Hidden'),
                    })}
                >
                    <Typography.Title className="flex items-center gap-2">
                        <Eye className="w-4 h-4 text-muted-foreground" />
                        {t('Overlay visibility')}
                    </Typography.Title>
                    <Typography.Paragraph>{t('Choose when to show the recording overlay.')}</Typography.Paragraph>
                </SettingsUI.Description>

                <div className="flex gap-2">
                    <Select value={overlayMode} onValueChange={setOverlayMode}>
                        <SelectTrigger className="w-[150px]">
                            <SelectValue placeholder={t('Select a mode')} />
                        </SelectTrigger>
                        <SelectContent>
                            <SelectItem value="hidden">{t('Hidden')}</SelectItem>
                            <SelectItem value="recording">{t('While recording')}</SelectItem>
                            <SelectItem value="always">{t('Always')}</SelectItem>
                        </SelectContent>
                    </Select>
                </div>
            </SettingsUI.Item>
            <SettingsUI.Separator />
            <SettingsUI.Item>
                <SettingsUI.Description factoryDefault={t('Bottom')}>
                    <Typography.Title className="flex items-center gap-2">
                        <Ruler className="w-4 h-4 text-muted-foreground" />
                        {t('Overlay position')}
                    </Typography.Title>
                    <Typography.Paragraph>
                        {t('Choose whether the overlay appears at the top or bottom.')}
                    </Typography.Paragraph>
                </SettingsUI.Description>
                <div className="flex gap-2">
                    <Select value={overlayPosition} onValueChange={setOverlayPosition}>
                        <SelectTrigger className="w-[150px]">
                            <SelectValue placeholder={t('Select a position')} />
                        </SelectTrigger>
                        <SelectContent>
                            <SelectItem value="top">{t('Top')}</SelectItem>
                            <SelectItem value="bottom">{t('Bottom')}</SelectItem>
                        </SelectContent>
                    </Select>
                </div>
            </SettingsUI.Item>
            <SettingsUI.Separator />
            <SettingsUI.Item>
                <SettingsUI.Description factoryDefault={t('Small')}>
                    <Typography.Title className="flex items-center gap-2">
                        <Maximize2 className="w-4 h-4 text-muted-foreground" />
                        {t('Overlay size')}
                    </Typography.Title>
                    <Typography.Paragraph>{t('Choose the size of the recording overlay.')}</Typography.Paragraph>
                </SettingsUI.Description>
                <div className="flex gap-2">
                    <Select value={overlaySize} onValueChange={setOverlaySize}>
                        <SelectTrigger className="w-[150px]">
                            <SelectValue placeholder={t('Select a size')} />
                        </SelectTrigger>
                        <SelectContent>
                            <SelectItem value="small">{t('Small')}</SelectItem>
                            <SelectItem value="medium">{t('Medium')}</SelectItem>
                            <SelectItem value="large">{t('Large')}</SelectItem>
                        </SelectContent>
                    </Select>
                </div>
            </SettingsUI.Item>
            <SettingsUI.Separator />
            <SettingsUI.Item>
                <SettingsUI.Description factoryDefault={t('All dictations')}>
                    <Typography.Title className="flex items-center gap-2">
                        <ClipboardCheck className="w-4 h-4 text-muted-foreground" />
                        {t('Show result after dictation')}
                    </Typography.Title>
                    <Typography.Paragraph>
                        {t('Show the transcription with a copy button when a dictation ends')}
                    </Typography.Paragraph>
                </SettingsUI.Description>
                <div className="flex gap-2">
                    <Select value={resultPanelMode} onValueChange={setResultPanelMode}>
                        <SelectTrigger className="w-[150px]">
                            <SelectValue placeholder={t('Select a mode')} />
                        </SelectTrigger>
                        <SelectContent>
                            <SelectItem value="off">{t('Off')}</SelectItem>
                            <SelectItem value="all">{t('All dictations')}</SelectItem>
                        </SelectContent>
                    </Select>
                </div>
            </SettingsUI.Item>
            <SettingsUI.Separator />
            <SettingsUI.Item className={clsx(resultPanelMode === 'off' && 'opacity-50')}>
                <SettingsUI.Description factoryDefault={formatSeconds(DEFAULT_RESULT_DURATION_SECS)}>
                    <Typography.Title className="flex items-center gap-2">
                        <Timer className="w-4 h-4 text-muted-foreground" />
                        {t('Result display duration')}
                    </Typography.Title>
                </SettingsUI.Description>
                <Slider
                    value={[resultPanelDuration]}
                    onValueChange={([secs]) => setResultPanelDuration(secs)}
                    min={2}
                    max={15}
                    step={1}
                    showValue
                    formatValue={formatSeconds}
                    disabled={resultPanelMode === 'off'}
                    className="w-[180px]"
                />
            </SettingsUI.Item>
            <SettingsUI.Separator />
            <SettingsUI.Item>
                <SettingsUI.Description factoryDefault={t('Off')}>
                    <Typography.Title className="flex items-center gap-2">
                        <Subtitles className="w-4 h-4 text-muted-foreground" />
                        {t('Real-time preview')}
                    </Typography.Title>
                    <Typography.Paragraph>
                        {t(
                            'A rough text in the overlay while you speak. It comes from a quick extra transcription, so it often differs from the final text, which is better. Uses more computation.'
                        )}
                    </Typography.Paragraph>
                </SettingsUI.Description>
                <Switch checked={streamingPreview} onCheckedChange={setStreamingPreview} />
            </SettingsUI.Item>
            <SettingsUI.Separator />
            <SettingsUI.Item className={clsx(!streamingPreview && 'opacity-50')}>
                <SettingsUI.Description factoryDefault={formatPixels(DEFAULT_TEXT_WIDTH_PX)}>
                    <Typography.Title className="flex items-center gap-2">
                        <MoveHorizontal className="w-4 h-4 text-muted-foreground" />
                        {t('Text width')}
                    </Typography.Title>
                    <Typography.Paragraph>{t('Width of the streaming text zone in pixels')}</Typography.Paragraph>
                </SettingsUI.Description>
                <Slider
                    value={[streamingTextWidth]}
                    onValueChange={([value]) => setStreamingTextSettings(value, streamingFontSize, streamingMaxLines)}
                    min={200}
                    max={600}
                    step={50}
                    showValue
                    formatValue={formatPixels}
                    disabled={!streamingPreview}
                    className="w-[180px]"
                />
            </SettingsUI.Item>
            <SettingsUI.Separator />
            <SettingsUI.Item className={clsx(!streamingPreview && 'opacity-50')}>
                <SettingsUI.Description factoryDefault={formatPixels(DEFAULT_FONT_SIZE_PX)}>
                    <Typography.Title className="flex items-center gap-2">
                        <Type className="w-4 h-4 text-muted-foreground" />
                        {t('Font size')}
                    </Typography.Title>
                    <Typography.Paragraph>{t('Size of the streaming text')}</Typography.Paragraph>
                </SettingsUI.Description>
                <Slider
                    value={[streamingFontSize]}
                    onValueChange={([value]) => setStreamingTextSettings(streamingTextWidth, value, streamingMaxLines)}
                    min={8}
                    max={18}
                    step={1}
                    showValue
                    formatValue={formatPixels}
                    disabled={!streamingPreview}
                    className="w-[180px]"
                />
            </SettingsUI.Item>
            <SettingsUI.Separator />
            <SettingsUI.Item className={clsx(!streamingPreview && 'opacity-50')}>
                <SettingsUI.Description factoryDefault={String(DEFAULT_MAX_LINES)}>
                    <Typography.Title className="flex items-center gap-2">
                        <Rows3 className="w-4 h-4 text-muted-foreground" />
                        {t('Max lines')}
                    </Typography.Title>
                    <Typography.Paragraph>{t('Maximum number of visible lines')}</Typography.Paragraph>
                </SettingsUI.Description>
                <Slider
                    value={[streamingMaxLines]}
                    onValueChange={([value]) => setStreamingTextSettings(streamingTextWidth, streamingFontSize, value)}
                    min={1}
                    max={8}
                    step={1}
                    showValue
                    formatValue={(v) => `${v}`}
                    disabled={!streamingPreview}
                    className="w-[180px]"
                />
            </SettingsUI.Item>
        </>
    );
};
