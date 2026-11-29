# Plumed 1.7.0-beta.3 (2026-11-29)

Changements depuis la 1.7.0-beta.1 (la 1.7.0-beta.2 n'a pas été publiée, ses changements sont repris ici) :

- **Raccourcis** : un raccourci maintenu enfoncé (par exemple Ctrl+Espace) ne relance plus l'enregistrement en boucle, avec le son de début rejoué, quand l'ordinateur est occupé à transcrire.
- **Tutoriel** : la ponctuation que le modèle ajoute de lui-même (par exemple une virgule dans « À l'entrée, TA : 120/80 » ou « Attention, allergie ! ») n'empêche plus de valider l'étape.
- **Tutoriel** : les phrases à lire sont des phrases complètes d'au moins dix mots, plus proches d'une vraie dictée (la reconnaissance est meilleure sur une phrase entière que sur quelques mots).
- **Règles de dictée** (UltiMed v2.1.16) : « nouveau tirai » donne un tiret, « pou », « poux » ou « poul » suivis d'un nombre donnent « FC ... bpm », « ouvait la parenthèse » ouvre une parenthèse, « sous du ligne » va à la ligne, « pas de tout » devient « pas de toux » et « auquain » ou « auqua » deviennent « aucun ».
- **Site** : la page d'installation montre où cliquer pour passer l'avertissement SmartScreen de Windows, tant que l'installateur n'est pas signé.
- **Mises à jour** : quand une nouvelle version de Plumed est disponible, une fenêtre la présente avec ses notes de version et propose « Installer », « Plus tard » (redemandé au prochain lancement) ou « Ignorer cette version » (plus de fenêtre pour cette version ; le bouton de la barre latérale reste disponible).
- **Réglages** : l'onglet Import / export propose deux boutons de réinitialisation : « Réinitialiser les réglages, garder mes listes » et « Tout réinitialiser, mes listes comprises » (règles, dictionnaire, listes de Corrections, règles médicales téléchargées, historique et statistiques de la page d'accueil). Les deux remettent Plumed comme à son premier lancement (questions du démarrage reposées, statistiques d'utilisation désactivées) puis le redémarrent.
- **Réglages** : « Baisser les autres sons pendant l'enregistrement » passe dans l'onglet Audio, l'onglet En ligne présente les mises à jour de l'application, puis celles des règles médicales, puis les statistiques, et l'onglet Avancé est désormais l'avant-dernier.
