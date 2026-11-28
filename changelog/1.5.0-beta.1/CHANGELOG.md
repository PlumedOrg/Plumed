# Plumed 1.5.0-beta.1 (2026-11-28)

- **Tutorial**: it is now interactive. It asks for one voice command at a time, in order, and shows the next one only once Plumed heard the current one. A text field shows what you just dictated, and "Plumed heard" shows the words before the corrections, so you can see what went wrong. Paired commands are practiced together ("ouvrez la parenthèse" with "fermez la parenthèse", "ouvrez les guillemets" with "fermez les guillemets", which was missing). A "Skip" button avoids getting stuck, "Start over" resets the progress.
- **Sidebar**: the Tutorial entry shows a counter (for example 3/21) that grows as you practice each command. Until the tutorial is finished, it comes first in the sidebar. Réunion now sits above Corrections.
- **Réunion page**: the start button is centred, like on the Accueil page.
- **Slow down the audio** is no longer experimental and is on for everyone: a slider sets the speed the audio is played at before being transcribed, 75% by default (slowed down by 25%), from 50% to 100% (100% leaves the audio alone). It helps fast speakers. The old on/off switch is ignored, so existing installs move to 75%.
