# Plumed 1.8.0-beta.1 (2026-12-01)

Changements depuis la 1.7.0 :

- **Raccourcis** : la touche C annule désormais l'enregistrement par défaut, même pendant que Ctrl+Espace est maintenu en mode « maintenir pour parler ». Si vous aviez gardé l'ancien raccourci par défaut (Échap ou Ctrl+Retour arrière), il passe à C. Sous Windows et Linux (X11), l'application au premier plan reçoit quand même la touche (un « c », ou Ctrl+C si Ctrl+Espace est maintenu).
- **Raccourcis** : le bouton « Réinitialiser » et la mention « Par défaut » de l'onglet Raccourcis lisent les valeurs par défaut de l'application elle-même, ils ne peuvent donc plus s'en écarter.
- **Règles de dictée** : les règles portant sur des chiffres s'appliquent aussi aux nombres dictés en lettres (« J cinq » donne « J5 », « EVA cinq sur dix » donne « EVA 5/10 », « trois par mois » donne « 3/mois »).
- **Correction des textes courts** : les mots avec une majuscule à l'intérieur gardent leurs majuscules (« syndrome de DiGeorge », « Prader-Willi »).
- **Règles médicales et de dictée** (UltiMed v2.1.17, déjà proposées en mise à jour en ligne) : « tachyphémie », BSPP, BSPM et SAU en majuscules, « Prader-Willi », « DiGeorge » ; les heures s'écrivent « h » (« une heure par nuit » donne « 1 h/nuit »), « par nuit », « par jour », « par semaine » et « par mois » donnent « /nuit », « /j », « /sem » et « /mois » (« 3 fois par nuit » donne « 3x/nuit », « une fois par jour » donne « 1/j ») ; « X sur Y » donne « X/Y » ; « J 5 » donne « J5 » ; « coq-à-l'âne » ; « deux points » ne double plus un deux-points déjà présent ; « Di » suivi d'un mot devient « Dit » (« Di venir de Paris ») ; « auto- ou » devient « auto ou » ; « à la ligne de base » et « à la ligne isoélectrique » ne vont plus à la ligne.
- **Windows** : les installateurs (NSIS et MSI) sont en français.
- **Premier lancement** : les boutons de l'assistant passent à la ligne au lieu de déborder quand leur libellé est long.
