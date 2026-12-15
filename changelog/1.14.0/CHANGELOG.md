# Plumed 1.14.0 (2026-12-15)

Changements depuis la 1.13.0 :

- **Mode établissement**, pour les services informatiques qui installent Plumed sur de nombreux postes, sans rien changer pour les utilisateurs à domicile. Guide complet avec des exemples : [plumed.fr/docs/deploiement](https://plumed.fr/docs/deploiement/).
  - Un fichier `policy.json`, déposé par l'administrateur dans le dossier de la machine, verrouille des fonctionnalités (statistiques, PhoneMic, API locale, mises à jour des règles, import en ligne de commande, SpeechMike), masque des pages et des onglets des paramètres, et fixe le canal de mise à jour. La page « À propos » ne peut jamais être masquée.
  - Il peut aussi imposer un relais PhoneMic, un miroir de mises à jour qui remplace GitHub, Hugging Face et les relais de Plumed (tous les fichiers restent vérifiés par les signatures et empreintes intégrées à Plumed), un dossier de modèle préinstallé (accepté s'il correspond à un modèle du catalogue, sinon seulement avec `allow_non_plumed_models`) et un dossier de règles signées. Les questions du premier lancement auxquelles il répond ne sont plus posées.
  - Personnalisation : nom de l'établissement, icône, couleur principale, et, sur demande, masquage de la mention de l'auteur en haut de la barre latérale.
  - Un fichier `preset.murmure` (un export de réglages ordinaire) fournit des réglages communs, appliqués une seule fois, puis de nouveau à chaque nouvelle version du fichier : chacun peut les modifier entre-temps.
  - La route `/api/health` de l'API locale, pour la supervision, n'existe que si `policy.json` contient `"health_endpoint": true`.
  - Plumed n'accepte ces fichiers que s'ils appartiennent à l'administrateur et que personne d'autre ne peut les modifier (propriétaire et droits, et sous Windows propriétaire et liste d'accès), pour qu'un utilisateur ne puisse pas en déposer un lui-même.
  - Paramètres > Général indique si Plumed fonctionne en mode personnel ou en mode établissement, et ce que l'administrateur a fixé.
- **Boutons du Philips SpeechMike sous Windows** (SpeechMike Premium Air) : REC enregistre, F1 annule, F2 colle la dernière transcription. Un interrupteur dans Paramètres > Général permet de les désactiver, et l'administrateur peut les retirer. Repris du fork du Centre Hospitalier de Vauclaire ([dev-vauclaire/murmure-hospital](https://github.com/dev-vauclaire/murmure-hospital)), merci à eux !
- Le SpeechMike et les vérifications des fichiers d'administration sous Windows sont nouveaux et n'ont pas encore été essayés sur de vrais postes : vos retours sont les bienvenus.
