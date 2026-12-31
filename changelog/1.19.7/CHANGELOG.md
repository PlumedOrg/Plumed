# Plumed 1.19.7 (2026-12-31)

Changes since 1.19.6:

- **Dictation, numeric ranges**: spoken ranges such as « un à 2 », « un à 10 » and « un à deux » are now written as « 1 à 2 », « 1 à 10 » and « 1 à 2 ». The rule runs after number conversion, and existing numeric ranges such as « 1 à 2 » are left unchanged.
- **Wayland, paste reliability**: Plumed retries `/dev/uinput` initialization and recreates the virtual keyboard after a failure. Paste and clipboard-restore failures are reported separately, and dictations remain available in Dicter history.
- **Wayland, setup guidance**: the app now gives AppImage-specific command examples and clearer NixOS instructions. Ctrl+V, Ctrl+Shift+V and Direct typing all require `/dev/uinput`.
