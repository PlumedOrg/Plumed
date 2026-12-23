import clsx from 'clsx';
import { LucideIcon } from 'lucide-react';

/** The large start button under a source choice (Accueil and Réunion pages). */
export const SOURCE_BUTTON = 'h-14 px-10 text-lg [&_svg]:size-6';

export interface SourceOption<T extends string> {
    id: T;
    icon: LucideIcon;
    label: string;
    /** Greys out this card only (the Microphone without a microphone). */
    disabled?: boolean;
}

interface SourceSelectorProps<T extends string> {
    options: SourceOption<T>[];
    value: T;
    onChange: (id: T) => void;
    disabled?: boolean;
    /** `data-testid` of each card: `${testIdPrefix}-${id}`. */
    testIdPrefix: string;
}

// Plumed fork (written with Claude Code): where the audio comes from, as
// equal width cards (Accueil and Réunion pages).
export const SourceSelector = <T extends string>({
    options,
    value,
    onChange,
    disabled = false,
    testIdPrefix,
}: SourceSelectorProps<T>) => (
    <div
        role="radiogroup"
        className="grid gap-2"
        style={{ gridTemplateColumns: `repeat(${options.length}, minmax(0, 1fr))` }}
    >
        {options.map(({ id, icon: Icon, label, disabled: optionDisabled = false }) => {
            const selected = value === id;
            return (
                <button
                    key={id}
                    type="button"
                    role="radio"
                    aria-checked={selected}
                    disabled={disabled || optionDisabled}
                    onClick={() => onChange(id)}
                    data-testid={`${testIdPrefix}-${id}`}
                    className={clsx(
                        'flex flex-col items-center justify-center gap-2 rounded-md border px-3 py-3 text-sm transition-colors disabled:cursor-not-allowed disabled:opacity-50',
                        selected
                            ? 'border-sky-500 bg-sky-500/10 text-foreground'
                            : 'border-border text-muted-foreground hover:border-sky-500/50 hover:text-foreground'
                    )}
                >
                    <Icon className={clsx('w-5 h-5', selected && 'text-sky-400')} />
                    <span className="text-center leading-tight">{label}</span>
                </button>
            );
        })}
    </div>
);
