# Plumed 1.8.0-beta.3 (TODO)

Changements depuis la 1.8.0-beta.2 :

- **Reconnaissance** : le vocabulaire médical est réglé pour UltiMed v1 (le modèle par défaut) : les noms de médicaments sont favorisés plus fortement que les autres termes médicaux, et le réglage précédent, prévu pour UltiMed v2, est abandonné. Sur 400 dictées de test, le taux d'erreur passe de 4,22 % à 4,18 %, et de 5,06 % à 4,70 % sur les dictées contenant des médicaments. Ce réglage arrive aussi par la mise à jour des règles médicales.
- **Ralentir l'audio** : la vitesse par défaut passe de 60 % à 80 %. À 60 %, le modèle faisait plus d'erreurs à un débit normal (mots erronés, pluriels perdus, mots composés coupés) ; 80 % reste utile à ceux qui parlent vite. Si vous aviez gardé la valeur par défaut, elle passe à 80 % ; une autre valeur choisie est conservée.
