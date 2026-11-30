use crate::shortcuts::types::{ShortcutAction, ShortcutBinding};

/// Ctrl, Shift, Alt, Meta (Windows virtual key codes, used on every OS).
pub(crate) const MODIFIER_KEYS: &[i32] = &[0x11, 0x10, 0x12, 0x5B];

/// Whether `binding` fires given which keys `is_pressed` reports down.
///
/// Every key of the binding must be down, and no modifier the binding lacks:
/// Ctrl+Shift+Space must not fire a Ctrl+Space binding. The cancel binding is
/// the exception, since the modifiers of the push-to-talk shortcut are still
/// held when the user wants to cancel: with Ctrl+Space held, C (the default)
/// must cancel even though Ctrl is down.
pub(crate) fn binding_fires(binding: &ShortcutBinding, is_pressed: impl Fn(i32) -> bool) -> bool {
    let all_pressed = binding.keys.iter().all(|&k| is_pressed(k));
    if binding.action == ShortcutAction::CancelRecording {
        return all_pressed;
    }
    let extra_modifier = MODIFIER_KEYS
        .iter()
        .any(|&vk| !binding.keys.contains(&vk) && is_pressed(vk));
    all_pressed && !extra_modifier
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
}
