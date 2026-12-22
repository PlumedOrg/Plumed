# Plumed 1.19.2 (2026-12-22)

Changements depuis la 1.19.1 :

- **Interface plus fluide** : certaines actions (ouvrir les Paramètres, lister les micros, etc.) pouvaient figer toute l'interface quelques secondes. Ces opérations se font désormais en arrière-plan : la fenêtre, les onglets et les popups restent réactifs pendant qu'elles tournent.
- **Gels de l'interface notés dans le journal** : si l'interface se fige plus d'une demi-seconde, Plumed l'écrit dans le journal (Paramètres > Logs) avec la page concernée et l'opération en cause, pour pouvoir corriger le problème à partir d'un rapport de bug.
- **Sécurité** : mise à jour du moteur JavaScript qui fait tourner le correcteur grammatical Grammalecte, pour corriger des failles de gestion de la mémoire signalées dans sa version précédente.
