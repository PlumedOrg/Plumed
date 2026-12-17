import { cn } from '@/components/lib/utils';
import { ExternalLink as ExternalLinkIcon } from 'lucide-react';

interface ExternalLinkProps extends React.AnchorHTMLAttributes<HTMLAnchorElement> {
    withIcon?: boolean;
}

export const ExternalLink = ({ children, withIcon = true, className, ...props }: ExternalLinkProps) => {
    return (
        <a
            {...props}
            target="_blank"
            rel="noopener noreferrer"
            // cn (tailwind-merge) so a className overrides the default colour and weight
            className={cn(
                'text-highlight-400 hover:text-highlight-300 underline underline-offset-2 font-bold',
                withIcon && 'inline-flex items-center gap-0.5',
                className
            )}
        >
            {withIcon && <ExternalLinkIcon className="w-4 h-4 px-0.5 translate-y-px" />}
            {children}
        </a>
    );
};
