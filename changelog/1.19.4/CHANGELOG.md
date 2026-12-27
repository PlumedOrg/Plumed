# Plumed 1.19.4 (2026-12-27)

Changements depuis la 1.19.3 :

- **Windows, anciens processeurs** : Plumed démarre de nouveau sur les processeurs sans AVX2 (par exemple certains Intel Pentium, Celeron ou Atom), où il se fermait aussitôt au lancement.
- **Windows, raccourcis** : un raccourci enregistré distingue maintenant les touches de gauche et de droite (`Alt droit+X` ne se déclenche plus avec `Alt gauche+X`). Les raccourcis existants, dont `Ctrl+Espace` par défaut, marchent toujours avec les deux côtés. La touche `Alt Gr` s'enregistre comme `Ctrl gauche+Alt droit`.
- **macOS** : les touches ne restent plus bloquées comme enfoncées après avoir utilisé un raccourci.
- **Sans micro branché** : la note est plus courte, n'importe quel micro fait l'affaire.

Merci à l'équipe de [Murmure](https://github.com/Kieirra/murmure), d'où viennent les trois premières corrections.
