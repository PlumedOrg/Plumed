use crate::shortcuts::types::{ShortcutAction, ShortcutBinding};

/// Ctrl, Shift, Alt, Meta (Windows virtual key codes, used on every OS).
pub(crate) const MODIFIER_KEYS: &[i32] = &[0x11, 0x10, 0x12, 0x5B];

/// Shift, Ctrl and Alt: generic Windows virtual key code, then its left and
/// right codes. Windows reports a held left Ctrl as both 0x11 and 0xA2; macOS
/// and X11 report only the generic code.
const SIDED_MODIFIERS: [(i32, [i32; 2]); 3] = [
    (0x10, [0xA0, 0xA1]),
    (0x11, [0xA2, 0xA3]),
    (0x12, [0xA4, 0xA5]),
];

const META: i32 = 0x5B;

/// Whether `binding` fires given which keys `is_pressed` reports down.
///
/// Every key of the binding must be down, and no modifier the binding lacks:
/// Ctrl+Shift+Space must not fire a Ctrl+Space binding. A generic modifier
/// (Ctrl) accepts either side; a sided one (left Ctrl) refuses the other side,
/// so right Alt+X does not fire on left Alt+X. The cancel binding is the
/// exception, since the modifiers of the push-to-talk shortcut are still held
/// when the user wants to cancel: with Ctrl+Space held, C (the default) must
/// cancel even though Ctrl is down.
pub(crate) fn binding_fires(binding: &ShortcutBinding, is_pressed: impl Fn(i32) -> bool) -> bool {
    let all_pressed = binding.keys.iter().all(|&k| is_pressed(k));
    if binding.action == ShortcutAction::CancelRecording {
        return all_pressed;
    }
    all_pressed && !has_extra_modifier(&binding.keys, is_pressed)
}

fn has_extra_modifier(keys: &[i32], is_pressed: impl Fn(i32) -> bool) -> bool {
    let extra_sided = SIDED_MODIFIERS.iter().any(|(generic, sides)| {
        if keys.contains(generic) {
            return false;
        }
        let extra_side = sides
            .iter()
            .any(|side| !keys.contains(side) && is_pressed(*side));
        let names_a_side = sides.iter().any(|side| keys.contains(side));
        extra_side || (!names_a_side && is_pressed(*generic))
    });
    extra_sided || (!keys.contains(&META) && is_pressed(META))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shortcuts::types::ActivationMode;

    const CTRL: i32 = 0x11;
    const SHIFT: i32 = 0x10;
    const SPACE: i32 = 0x20;
    const ESCAPE: i32 = 0x1B;
    const C: i32 = 0x43;

    fn binding(action: ShortcutAction, keys: &[i32]) -> ShortcutBinding {
        ShortcutBinding {
            keys: keys.to_vec(),
            action,
            activation_mode: ActivationMode::PushToTalk,
        }
    }

    fn fires(binding: &ShortcutBinding, down: &[i32]) -> bool {
        binding_fires(binding, |vk| down.contains(&vk))
    }

    #[test]
    fn escape_cancels_while_the_push_to_talk_modifiers_are_held() {
        let cancel = binding(ShortcutAction::CancelRecording, &[ESCAPE]);
        assert!(fires(&cancel, &[ESCAPE]));
        assert!(fires(&cancel, &[CTRL, SPACE, ESCAPE]));
        assert!(!fires(&cancel, &[CTRL, SPACE]));

        let cancel = binding(ShortcutAction::CancelRecording, &[C]);
        assert!(fires(&cancel, &[CTRL, SPACE, C]));
        assert!(!fires(&cancel, &[CTRL, SPACE]));
    }

    #[test]
    fn other_bindings_refuse_extra_modifiers() {
        let record = binding(ShortcutAction::StartRecording, &[CTRL, SPACE]);
        assert!(fires(&record, &[CTRL, SPACE]));
        assert!(fires(&record, &[CTRL, SPACE, ESCAPE]));
        assert!(!fires(&record, &[CTRL, SHIFT, SPACE]));
        assert!(!fires(&record, &[SPACE]));
    }

    const LCTRL: i32 = 0xA2;
    const RCTRL: i32 = 0xA3;
    const ALT: i32 = 0x12;
    const LALT: i32 = 0xA4;
    const RALT: i32 = 0xA5;
    const X: i32 = 0x58;

    #[test]
    fn generic_modifiers_accept_either_side() {
        let record = binding(ShortcutAction::StartRecording, &[CTRL, SPACE]);
        // Windows reports the generic code and the side.
        assert!(fires(&record, &[CTRL, LCTRL, SPACE]));
        assert!(fires(&record, &[CTRL, RCTRL, SPACE]));
        // macOS and X11 report the generic code only.
        assert!(fires(&record, &[CTRL, SPACE]));
        assert!(!fires(&record, &[CTRL, LCTRL, ALT, LALT, SPACE]));
    }

    #[test]
    fn sided_modifiers_refuse_the_other_side() {
        let right_alt_x = binding(ShortcutAction::StartRecording, &[RALT, X]);
        assert!(fires(&right_alt_x, &[ALT, RALT, X]));
        assert!(!fires(&right_alt_x, &[ALT, LALT, X]));
        assert!(!fires(&right_alt_x, &[ALT, LALT, RALT, X]));
        assert!(!fires(&right_alt_x, &[ALT, RALT, CTRL, LCTRL, X]));
        // macOS and X11 never report a side, so a sided binding never fires.
        assert!(!fires(&right_alt_x, &[ALT, X]));
    }

    #[test]
    fn alt_gr_is_left_ctrl_and_right_alt() {
        let alt_gr = [CTRL, LCTRL, ALT, RALT];
        let x_down = [CTRL, LCTRL, ALT, RALT, X];
        assert!(fires(
            &binding(ShortcutAction::StartRecording, &[LCTRL, RALT]),
            &alt_gr
        ));
        assert!(fires(
            &binding(ShortcutAction::StartRecording, &[CTRL, ALT]),
            &alt_gr
        ));
        assert!(!fires(
            &binding(ShortcutAction::StartRecording, &[RALT]),
            &alt_gr
        ));
        assert!(!fires(
            &binding(ShortcutAction::StartRecording, &[RALT, X]),
            &x_down
        ));
    }
}
