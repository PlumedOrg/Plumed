# Plumed 1.4.0-beta.5 (2026-11-28)

- **Accueil page**: a source choice sits between the spectrogram and the recent activity: Microphone, PhoneMic or Audio file. With Microphone, a big "Start recording" button dictates without the shortcut (the text is copied to the clipboard and kept in the history, not pasted). An audio file is transcribed with the same corrections as a dictation, then copied.
- **PhoneMic** is no longer a page of the sidebar: choosing PhoneMic on the Accueil or Réunion page opens it in a window (the relay is asked the first time). The "Active" switch is gone: choosing PhoneMic turns it on, choosing Microphone (Accueil or Réunion page) turns it off. The question asked at startup when no microphone is found now appears on these two pages instead.
- **Réunion page**: new "Computer sound + microphone" source to transcribe a video call (what the computer plays is mixed with your microphone; wear headphones). Linux needs `parec` (pulseaudio-utils), macOS needs 14.6 or newer. The source choice uses the same cards as the Accueil page, and the start button is bigger.
- **Font**: the interface uses Atkinson Hyperlegible Next, designed for readability, bundled with the app.

Beta.4 was never published: its changes ship in this release.
