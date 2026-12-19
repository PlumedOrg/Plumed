# Plumed 1.17.0 (2026-12-19)

Changements depuis la 1.16.0 :

- **Mises à jour sans perte de dictée** : une mise à jour de Plumed attend désormais la fin des dictées en cours avant de s'installer, au lieu de redémarrer l'application en plein milieu (dictée perdue, ou texte laissé dans le presse-papier). Pendant l'installation, une nouvelle dictée affiche « Mise à jour en cours » sur l'indicateur, et l'installation est refusée tant qu'une Réunion est en cours.
- **Modèles** : la variante expérimentale « redux w2a8 », qui n'était pas proposée, est retirée (deux fois plus d'erreurs que w4a8 pour peu de mémoire gagnée).
- **macOS** : Plumed est signé et notarisé par Apple depuis la 1.16.0, il s'ouvre donc sans manipulation de Gatekeeper.
- Davantage de tests automatiques (mise à jour hors ligne, téléchargement des modèles, signalement de bug).
