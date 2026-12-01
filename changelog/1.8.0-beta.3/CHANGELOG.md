# Plumed 1.8.0-beta.3 (TODO)

Changements depuis la 1.8.0-beta.2 :

- **Reconnaissance** : le vocabulaire médical est réglé pour UltiMed v1 (le modèle par défaut) : les noms de médicaments sont favorisés plus fortement que les autres termes médicaux, et le réglage précédent, prévu pour UltiMed v2, est abandonné. Sur 400 dictées de test, le taux d'erreur passe de 4,22 % à 4,18 %, et de 5,06 % à 4,70 % sur les dictées contenant des médicaments. Ce réglage arrive aussi par la mise à jour des règles médicales.
- **Ralentir l'audio** : la vitesse par défaut passe de 60 % à 80 %. À 60 %, le modèle faisait plus d'erreurs à un débit normal (mots erronés, pluriels perdus, mots composés coupés) ; 80 % reste utile à ceux qui parlent vite. Un réglage à 60 % passe une fois à 80 % ; toute autre valeur est conservée.
- **Confidentialité** : les transcriptions et l'audio des dictées sont effacés au bout d'une heure, ainsi qu'à la fermeture et au démarrage de Plumed, même avec « Persistance de l'historique » ou « Conserver les enregistrements audio ». La transcription d'une réunion est effacée une heure après la fin de son dernier enregistrement. La sauvegarde de la réunion, qui sert à la reprendre après un plantage, n'est pas concernée.
- **Règles de dictée** : les durées et les heures s'écrivent en abrégé : « quarante minutes » donne « 40min », « dix-sept heures dix » donne « 17h10 », « neuf heures cinq » donne « 9h05 », « deux heures » donne « 2h » (donc « 2h/nuit » au lieu de « 2 h/nuit ») et « un an » donne « 1 an ». Ces règles arrivent aussi par la mise à jour des règles de dictée.
