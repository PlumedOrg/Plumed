import { TriangleAlert } from 'lucide-react';
import { ReactNode } from 'react';

interface WarningNoteProps {
    children: ReactNode;
    className?: string;
    'data-testid'?: string;
}

/** Amber box with a warning sign, for cautions inside a page or a dialog. */
export const WarningNote = ({ children, className = '', 'data-testid': testId }: WarningNoteProps) => (
    <div
        className={`flex gap-2 rounded-md border border-amber-500/30 bg-amber-500/10 px-3 py-2 text-sm text-amber-500 ${className}`}
        role="note"
        data-testid={testId}
    >
        <TriangleAlert className="w-4 h-4 shrink-0 mt-0.5" aria-hidden />
        <div>{children}</div>
    </div>
);
