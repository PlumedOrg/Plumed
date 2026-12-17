import clsx from 'clsx';
import { type LucideIcon } from 'lucide-react';
import { Page } from '@/components/page';
import { Typography } from '@/components/typography';
import { ACCENT_COLORS, type ColorScheme } from '@/components/lib/color-scheme';

interface ExtensionHeaderProps {
    icon: LucideIcon;
    title: string;
    colorScheme: ColorScheme;
    titleTestId: string;
    subtitle?: string;
    badge?: string;
}

export const ExtensionHeader = ({
    icon: Icon,
    title,
    colorScheme,
    titleTestId,
    subtitle,
    badge,
}: ExtensionHeaderProps) => {
    const accentColor = ACCENT_COLORS[colorScheme];

    return (
        <Page.Header>
            <div className={clsx('flex items-center justify-between gap-4', subtitle != null && 'mb-4')}>
                <Typography.MainTitle className="flex items-center gap-2 !mb-0" data-testid={titleTestId}>
                    <Icon className="w-6 h-6" style={{ color: accentColor }} />
                    {title}
                    {badge != null && (
                        <span className="align-middle text-xs font-medium px-2 py-0.5 rounded-full bg-highlight-500/15 text-highlight-400 border border-highlight-500/30">
                            {badge}
                        </span>
                    )}
                </Typography.MainTitle>
            </div>
            {subtitle != null && <Typography.Paragraph>{subtitle}</Typography.Paragraph>}
        </Page.Header>
    );
};
