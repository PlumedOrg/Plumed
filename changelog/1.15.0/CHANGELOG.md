# Plumed 1.15.0 (2026-12-16)

Changements depuis la 1.14.0 :

- **Recherche dans les paramètres** : un champ au-dessus des onglets cherche un mot dans tous les réglages à la fois (par exemple « collage » ou « presse-papier »), sans tenir compte des majuscules ni des accents. Les réglages trouvés s'utilisent directement dans les résultats.
- **FAQ dans les paramètres** : un nouvel onglet reprend la FAQ de [plumed.fr](https://plumed.fr/docs/faq/), avec un lien vers la version en ligne, toujours à jour.
- **Mode établissement** (guide : [plumed.fr/docs/deploiement](https://plumed.fr/docs/deploiement/)) :
  - Nouveaux verrous de confidentialité dans `policy.json` : interdire les journaux détaillés (qui peuvent contenir le texte dicté), l'historique enregistré sur le disque, la conservation des enregistrements, la sauvegarde des réunions et la copie dans le presse-papier, et imposer la méthode d'insertion du texte.
  - Nouvelle clé `telemetry` pour choisir la fréquence des statistiques d'utilisation (quotidienne ou hebdomadaire). Ces statistiques anonymes m'aident beaucoup à améliorer Plumed : merci de les laisser actives si vous le pouvez. Elles indiquent désormais si Plumed fonctionne en mode établissement.
  - Validation plus stricte du fichier : chaque valeur est vérifiée, et une clé inconnue, en double ou inutile est signalée. Tous les problèmes des fichiers d'administration apparaissent dans Paramètres > Général et dans la route `/api/health`.
  - Paramètres > Général propose un bouton pour copier un modèle de `policy.json` contenant toutes les clés, et le guide en ligne les décrit dans un tableau avec des valeurs recommandées.
  - La mention de l'auteur et d'InterHop.org en haut de la barre latérale reste toujours affichée : l'option qui la masquait est retirée (elle est ignorée, avec un avertissement).
- Le site et la barre latérale disent désormais « avec InterHop.org ».
