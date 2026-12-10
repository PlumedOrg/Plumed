# Plumed 1.12.0 (2026-12-10)

Changements depuis la 1.11.2 :

- Nouvelles règles médicales UltiMed (59 673 règles, extraites d'enregistrements variés avec le modèle UltiMed v2.1) : davantage de mots médicaux mal reconnus sont corrigés. Les règles qui commencent par un article ne s'appliquent plus juste après une élision, donc « l'asperlatine » ne devient plus « l'la scarlatine ».
- Mises à jour des règles plus légères : les fichiers des règles médicales sont désormais publiés compressés, et chaque fichier peut atteindre 100 Mo. Le fichier compressé et le fichier décompressé sont tous les deux vérifiés par la signature, et la décompression s'arrête dès que le fichier dépasse la taille signée.
- Lorsqu'une mise à jour des règles demande une version de Plumed plus récente, Plumed n'affiche plus d'erreur : il attend simplement d'être mis à jour.
- Barre latérale : le nom de l'auteur et la ligne InterHop en haut à gauche ne sont plus soulignés.

Les prochaines mises à jour des règles médicales seront publiées compressées et nécessiteront Plumed 1.12.0 : pensez à mettre Plumed à jour.
