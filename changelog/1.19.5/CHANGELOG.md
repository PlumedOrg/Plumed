# Plumed 1.19.5 (2026-12-28)

Changements depuis la 1.19.4 :

- **Sécurité, export de configuration** : l'écriture d'un fichier `.murmure` est limitée au fichier choisi dans la boîte de dialogue d'enregistrement. Auparavant, l'application acceptait n'importe quel chemin venant de l'interface, ce qui aurait pu écraser un fichier sans rapport si l'interface était compromise.
- **Sécurité, export du journal** : la même limite s'applique à l'export du journal depuis les paramètres.
