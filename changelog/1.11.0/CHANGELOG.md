# Plumed 1.11.0 (TODO date)

Changements depuis la 1.10.1 :

- **PhoneMic derrière un proxy d'entreprise** : sur certains réseaux, le QR code disparaissait au bout de quelques secondes, car un proxy ou un antivirus modifiait la page du téléphone en chemin et Plumed arrêtait alors PhoneMic. Une page modifiée affiche désormais un avertissement dans la fenêtre PhoneMic, sans arrêter la session : un proxy du réseau de l'ordinateur n'a aucun effet sur un téléphone en données mobiles. Si votre réseau n'explique pas cette différence, n'utilisez pas PhoneMic et signalez-le.
- **PhoneMic plus tolérant aux coupures** : la création d'un salon est retentée quand le réseau coupe la connexion ou que le relais répond par une erreur serveur, au lieu de mettre fin à la session.
- **Onglet Journaux** : un nouvel onglet Paramètres > Journaux affiche le journal de Plumed au fil de l'eau, en couleur selon le niveau, avec des filtres (niveau, texte), un bouton d'export, l'ouverture du fichier et de son dossier, et l'effacement après confirmation.
- **Journal de PhoneMic plus détaillé** : chaque début et fin de session PhoneMic est noté dans le journal (relais utilisé, vérification de la page, téléphone accepté ou refusé, et la raison de l'arrêt), sans jamais y écrire d'identifiant de salon, de secret ou de lien.
- **« Faire le point »** : « faire le point », « faire un point », « faire des points », « faire un nouveau point » et les expressions proches ne sont plus transformés en point final.
- **Acronymes des soins psychiatriques** : HAV, SPDT, SPPI, SPDRE et SDRE sont toujours écrits en majuscules, y compris quand le modèle les écrit en minuscules ou avec des points (« s.p.d.t » devient « SPDT »).
- **Mises à jour conseillées** : l'assistant du premier lancement précise que Plumed est mis à jour très souvent et s'améliore vite, et conseille vivement de garder les vérifications de mises à jour.
- **Points d'exclamation du modèle** : un point d'exclamation que le modèle écrit de lui-même est remplacé par une virgule au milieu d'une ligne (« Il va bien ! Le traitement » devient « Il va bien, le traitement ») ou par un point en fin de ligne. Un « point d'exclamation » dicté est conservé.
- **Fenêtre d'enregistrement plus rapide sous Linux (X11)** : la petite fenêtre qui s'affiche pendant l'enregistrement est préparée en arrière-plan après chaque dictée, au lieu d'être chargée après l'appui sur le raccourci, et apparaît donc sans attendre.
