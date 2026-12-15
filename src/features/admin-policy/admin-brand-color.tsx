import { useEffect } from 'react';
import { contrastForeground } from './admin-policy.helpers';
import { useAdminPolicy } from './hooks/use-admin-policy';

/** The CSS variables a policy color replaces (src/tailwind.css), with whether each one is a text color on it. */
const BRAND_VARIABLES: [string, boolean][] = [
    ['--primary', false],
    ['--sidebar-primary', false],
    ['--primary-foreground', true],
    ['--sidebar-primary-foreground', true],
];

/**
 * Plumed fork: applies the policy's `primary_color` to the whole window, with
 * black or white text on it (whichever contrasts more). Inline styles on the
 * root element win over the stylesheet; they are removed without a color.
 */
export const AdminBrandColor = () => {
    const color = useAdminPolicy()?.primary_color ?? null;
    useEffect(() => {
        if (color == null) {
            return;
        }
        const style = document.documentElement.style;
        const foreground = contrastForeground(color);
        BRAND_VARIABLES.forEach(([name, isText]) => style.setProperty(name, isText ? foreground : color));
        return () => BRAND_VARIABLES.forEach(([name]) => style.removeProperty(name));
    }, [color]);
    return null;
};
