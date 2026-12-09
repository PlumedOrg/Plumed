import { useEffect } from 'react';
import { NumberInput } from '@/components/number-input';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/select';
import { SettingsUI } from '@/components/settings-ui';
import { Slider } from '@/components/slider';
import { Switch } from '@/components/switch';
import { Typography } from '@/components/typography';
import { useTranslation } from '@/i18n';
import { useFormattingRules } from '@/features/personalize/formatting-rules/hooks/use-formatting-rules';
import { useRemoveHesitations } from '@/features/personalize/formatting-rules/hooks/use-remove-hesitations';
import { RULES_ANCHORS, TextStepId, cleanUpOptionTiming, pipelineStepTitle, stepNumber } from '../corrections.helpers';

interface CleanUpTabProps {
    /** Id of the block to scroll to once loaded (see `RULES_ANCHORS`). */
    anchor: string | null;
}

/** "Clean-up and standardization" tab: the pre-installed options of step 4. */
export const CleanUpTab = ({ anchor }: CleanUpTabProps) => {
    const { t } = useTranslation();
    const { settings, isLoading, updateBuiltInOption } = useFormattingRules();
    const { removeHesitations, setRemoveHesitations } = useRemoveHesitations();
    const shortTextThreshold = settings.built_in.short_text_correction;

    useEffect(() => {
        if (anchor == null || isLoading) {
            return;
        }
        document.getElementById(anchor)?.scrollIntoView({ behavior: 'smooth', block: 'center' });
    }, [anchor, isLoading]);

    if (isLoading) {
        return <div className="text-muted-foreground">{t('Loading...')}</div>;
    }

    // "Short text correction (applied after step 5)": every block is part of
    // step 4 (the tab is), the options that run later say when.
    const stepHeading = (id: TextStepId) => {
        const timing = cleanUpOptionTiming(id, t);
        return (
            <Typography.Title className="flex items-center gap-2">
                {pipelineStepTitle(id, t)}
                {timing !== null && <span className="text-xs font-normal text-muted-foreground">({timing})</span>}
            </Typography.Title>
        );
    };

    return (
        <div className="space-y-6" data-testid="built-in-options">
            <Typography.Paragraph>
                {t(
                    'The pre-installed options that clean up and standardize the text, step {{step}} of the Explanation tab. Short text correction, the pre-installed formatting and the drug names run later in the chain, as noted next to them.',
                    { step: stepNumber('clean_up') }
                )}
            </Typography.Paragraph>
            <section className="space-y-3">
                {stepHeading('clean_up')}
                <SettingsUI.Container id={RULES_ANCHORS.hesitations}>
                    <SettingsUI.Item>
                        <SettingsUI.Description className="w-150">
                            <Typography.Title>{t('Remove hesitation sounds')}</Typography.Title>
                            <Typography.Paragraph>
                                {t(
                                    'Removes sounds like "euh", "um" and "hmm" from transcriptions, and a determiner said twice while hesitating ("du du foie" gives "du foie").'
                                )}
                                <br />
                                <span className="text-xs italic text-muted-foreground">
                                    {t('Example: "I um think so" → "I think so"')}
                                </span>
                            </Typography.Paragraph>
                        </SettingsUI.Description>
                        <Switch
                            checked={removeHesitations}
                            onCheckedChange={setRemoveHesitations}
                            data-testid="option-remove-hesitations"
                        />
                    </SettingsUI.Item>
                </SettingsUI.Container>
            </section>

            <section className="space-y-3">
                {stepHeading('short_text')}
                <SettingsUI.Container id={RULES_ANCHORS.shortText}>
                    <SettingsUI.Item>
                        <SettingsUI.Description className="w-150">
                            <Typography.Title>{t('Short text correction')}</Typography.Title>
                            <Typography.Paragraph>
                                {shortTextThreshold > 0 ? (
                                    <>
                                        {t(
                                            'Removes capitalization and punctuation for transcriptions of {{count}} word(s) or fewer.',
                                            { count: shortTextThreshold }
                                        )}
                                        <br />
                                        <span className="text-xs italic text-muted-foreground">
                                            {t('Example: "Hello." → "hello"')}
                                        </span>
                                    </>
                                ) : (
                                    <span className="italic text-muted-foreground">
                                        {t('Disabled. Move the slider to activate.')}
                                    </span>
                                )}
                            </Typography.Paragraph>
                        </SettingsUI.Description>
                        <Slider
                            value={[shortTextThreshold]}
                            onValueChange={([value]) => updateBuiltInOption('short_text_correction', value)}
                            min={0}
                            max={5}
                            step={1}
                            showValue
                            className="w-28"
                            data-testid="option-short-text-correction"
                        />
                    </SettingsUI.Item>
                </SettingsUI.Container>
            </section>

            <section className="space-y-3">
                {stepHeading('built_in_formatting')}
                <SettingsUI.Container id={RULES_ANCHORS.formattingOptions}>
                    <SettingsUI.Item>
                        <SettingsUI.Description className="w-150">
                            <Typography.Title>{t('Add space before ? and !')}</Typography.Title>
                            <Typography.Paragraph>
                                {t(
                                    'Automatically adds a space before question marks and exclamation points if missing.'
                                )}
                                <br />
                                <span className="text-xs italic text-muted-foreground">
                                    {t('Example: "Hello?" → "Hello ?"')}
                                </span>
                            </Typography.Paragraph>
                        </SettingsUI.Description>
                        <Switch
                            checked={settings.built_in.space_before_punctuation}
                            onCheckedChange={(checked) => updateBuiltInOption('space_before_punctuation', checked)}
                            data-testid="option-space-before-punctuation"
                        />
                    </SettingsUI.Item>
                </SettingsUI.Container>

                <SettingsUI.Container>
                    <SettingsUI.Item>
                        <SettingsUI.Description className="w-150">
                            <Typography.Title>{t('Add space at end of transcription')}</Typography.Title>
                            <Typography.Paragraph>
                                {t(
                                    'Ensures each transcription ends with a space. Prevents consecutive transcriptions from "sticking" together.'
                                )}
                            </Typography.Paragraph>
                        </SettingsUI.Description>
                        <Switch
                            checked={settings.built_in.trailing_space}
                            onCheckedChange={(checked) => updateBuiltInOption('trailing_space', checked)}
                            data-testid="option-trailing-space"
                        />
                    </SettingsUI.Item>
                </SettingsUI.Container>

                <SettingsUI.Container>
                    <SettingsUI.Item>
                        <SettingsUI.Description className="w-150">
                            <Typography.Title>{t('Convert text numbers to digits')}</Typography.Title>
                            <Typography.Paragraph>
                                {t('Automatically converts numbers written in letters to digits.')}
                                <br />
                                <span className="text-xs italic text-muted-foreground">
                                    {t('Example: "one" → "1", "twenty-three" → "23"')}
                                </span>
                            </Typography.Paragraph>
                        </SettingsUI.Description>
                        <Switch
                            checked={settings.built_in.convert_text_numbers}
                            onCheckedChange={(checked) => updateBuiltInOption('convert_text_numbers', checked)}
                            data-testid="option-convert-text-numbers"
                        />
                    </SettingsUI.Item>
                    {settings.built_in.convert_text_numbers && (
                        <>
                            <SettingsUI.Separator />
                            <SettingsUI.Item>
                                <SettingsUI.Description className="flex-1">
                                    <Typography.Title>{t('Language for number conversion')}</Typography.Title>
                                    <Typography.Paragraph>
                                        {t('Choose the language for text-to-number conversion')}
                                    </Typography.Paragraph>
                                </SettingsUI.Description>
                                <Select
                                    value={settings.built_in.text_numbers_language}
                                    onValueChange={(value) => updateBuiltInOption('text_numbers_language', value)}
                                >
                                    <SelectTrigger className="w-45">
                                        <SelectValue placeholder={t('Select language')} />
                                    </SelectTrigger>
                                    <SelectContent>
                                        <SelectItem value="en">English</SelectItem>
                                        <SelectItem value="fr">Français</SelectItem>
                                        <SelectItem value="de">Deutsch</SelectItem>
                                        <SelectItem value="it">Italiano</SelectItem>
                                        <SelectItem value="es">Español</SelectItem>
                                        <SelectItem value="nl">Nederlands</SelectItem>
                                        <SelectItem value="pt">Português</SelectItem>
                                    </SelectContent>
                                </Select>
                            </SettingsUI.Item>
                            <SettingsUI.Separator />
                            <SettingsUI.Item>
                                <SettingsUI.Description className="w-150">
                                    <Typography.Title>{t('Conversion threshold')}</Typography.Title>
                                    <Typography.Paragraph>
                                        {t('Do not convert numbers that are strictly below this threshold.')}
                                    </Typography.Paragraph>
                                </SettingsUI.Description>
                                <div className="w-30">
                                    <NumberInput
                                        value={settings.built_in.text_numbers_threshold}
                                        onValueChange={(value) =>
                                            updateBuiltInOption('text_numbers_threshold', value ?? 10)
                                        }
                                        min={0}
                                        max={50}
                                    />
                                </div>
                            </SettingsUI.Item>
                        </>
                    )}
                </SettingsUI.Container>
            </section>

            <section className="space-y-3">
                {stepHeading('drug_names')}
                <SettingsUI.Container id={RULES_ANCHORS.drugNames}>
                    <SettingsUI.Item>
                        <SettingsUI.Description className="w-150">
                            <Typography.Title>{t('Write active substances in capitals')}</Typography.Title>
                            <Typography.Paragraph>
                                {t(
                                    'Writes the international nonproprietary names (DCI) of the French drug database in capitals, so they stand out in a report.'
                                )}
                                <br />
                                <span className="text-xs italic text-muted-foreground">
                                    {t('Example: "paracétamol" → "PARACÉTAMOL"')}
                                </span>
                            </Typography.Paragraph>
                        </SettingsUI.Description>
                        <Switch
                            checked={settings.built_in.dci_capitals}
                            onCheckedChange={(checked) => updateBuiltInOption('dci_capitals', checked)}
                            data-testid="option-dci-capitals"
                        />
                    </SettingsUI.Item>
                    <SettingsUI.Separator />
                    <SettingsUI.Item>
                        <SettingsUI.Description className="w-150">
                            <Typography.Title>{t('Follow brand names with their active substances')}</Typography.Title>
                            <Typography.Paragraph>
                                {t(
                                    'Adds ® and the active substances after a brand name. Brands that are also everyday words, first names or places are left alone, and a brand already followed by ® or by its substances is not changed again.'
                                )}
                                <br />
                                <span className="text-xs italic text-muted-foreground">
                                    {t('Example: "doliprane" → "Doliprane® (PARACÉTAMOL)"')}
                                </span>
                            </Typography.Paragraph>
                        </SettingsUI.Description>
                        <Switch
                            checked={settings.built_in.brand_dci}
                            onCheckedChange={(checked) => updateBuiltInOption('brand_dci', checked)}
                            data-testid="option-brand-dci"
                        />
                    </SettingsUI.Item>
                </SettingsUI.Container>
            </section>
        </div>
    );
};
