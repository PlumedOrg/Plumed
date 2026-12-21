# Politique de confidentialité (Plumed)

**Dernière mise à jour :** 21 décembre 2026

Plumed est une application de bureau de reconnaissance vocale libre, qui place la confidentialité au premier plan. Elle est conçue pour fonctionner sans connexion internet et pour garder vos données vocales sur votre appareil.

## Résumé

- Rien n'est envoyé, sauf si vous acceptez les **statistiques d'utilisation anonymes** (désactivées par défaut, voir plus bas). Elles vont à une instance [Umami](https://umami.is) (logiciel libre de mesure d'audience) auto-hébergée par le mainteneur de Plumed sur un serveur en France, et à aucun service tiers.
- Votre audio et vos transcriptions sont traités **localement** sur votre appareil.
- Plumed ne conserve que ce dont il a besoin pour fonctionner (réglages, mots et règles personnalisés). Aucune transcription n'est écrite sur le disque par défaut, et les transcriptions et enregistrements audio sont effacés au bout d'une heure, ainsi qu'à la fermeture et au démarrage de Plumed (voir « Effacement automatique »).
- Au premier lancement, Plumed télécharge le modèle de reconnaissance vocale que vous choisissez, depuis Hugging Face ou, si Hugging Face est inaccessible, depuis le relais de modèles de Plumed (`models.plumed.fr`, ou `models.plumed.olicorne.org` si ce domaine est bloqué). Il s'agit d'un simple téléchargement de fichiers, sans identifiant ; il a lieu une seule fois et le modèle est conservé lors des mises à jour.
- Dès le démarrage, tant qu'ils manquent, Plumed télécharge aussi les modèles de la page Réunion (distinction des intervenants et reconnaissance des voix, environ 134 Mo), en même temps que le modèle de reconnaissance vocale, depuis les mêmes sources et de la même manière, sans identifiant. Comme tout téléchargement de modèle, il est affiché dans une fenêtre avec sa progression et peut être annulé.
- Au démarrage, puis une fois par jour s'il reste ouvert, Plumed vérifie les mises à jour en téléchargeant un petit fichier depuis GitHub, ou depuis le relais de Plumed (`models.plumed.fr`, ou `models.plumed.olicorne.org` si ce domaine est bloqué) si GitHub est inaccessible ; aucun identifiant n'est envoyé. Vous pouvez choisir les versions stables ou bêta, ou désactiver la vérification automatique, dans Paramètres > En ligne. Le téléchargement des mises à jour est soumis à votre accord.
- Au premier lancement, Plumed demande s'il peut vérifier, à chaque démarrage puis une fois par jour, les mises à jour des règles médicales. Uniquement si vous acceptez (vous pouvez le modifier dans Paramètres > En ligne), il demande à GitHub, au démarrage puis une fois par jour, s'il existe de nouvelles règles médicales, ou au relais de Plumed (`models.plumed.fr`, ou `models.plumed.olicorne.org` si ce domaine est bloqué) si GitHub est inaccessible : un simple téléchargement d'un petit fichier signé, sans identifiant. Rien n'est contacté avant que vous ayez répondu. Les nouvelles règles ne sont téléchargées que lorsque vous cliquez sur « Télécharger ». Vous pouvez aussi les télécharger vous-même avec votre navigateur et les installer avec « Mise à jour hors ligne », ce qui n'effectue aucune requête réseau.
- Le site [plumed.fr](https://plumed.fr) mesure sa fréquentation avec [Umami](https://umami.is), auto-hébergé par le mainteneur de Plumed sur un serveur en France, sans cookie et sans conserver votre adresse IP (voir « Le site plumed.fr »).

## Ce que Plumed ne fait pas

- Il ne vend aucune donnée d'utilisateur et n'en collecte aucune, sauf si vous acceptez les statistiques d'utilisation anonymes.
- Il n'envoie pas vos enregistrements ni vos transcriptions vers un service cloud par défaut.
- Il n'envoie jamais ce que vous dictez, votre audio ou un quelconque texte, même lorsque les statistiques d'utilisation sont activées.

## Données stockées sur votre appareil

Plumed stocke localement les éléments suivants dans le dossier de données de l'application :

- **Les réglages** (raccourcis, paramètres d'affichage, langue)
- **Les mots du dictionnaire personnalisé**
- **Les règles de mise en forme**
- **Les règles médicales** (`medical_rules.json`, vos modifications des corrections des médicaments et des termes médicaux)
- **Les modifications du vocabulaire médical** (`medical_phrases.json`, les expressions que vous avez désactivées ou ajoutées à la liste d'expressions médicales)
- **Les modifications des mots qui se ressemblent** (`medical_confusion_groups.json`, les groupes que vous avez désactivés ou ajoutés)
- **Les modifications des règles de grammaire** (`grammar_rules.json`, les règles de grammaire que vous avez désactivées ou activées)
- **Les modifications des modèles de texte** (`text_templates.json`, les modèles de texte que vous avez ajoutés, modifiés, activés ou désactivés)
- **Les journaux de l'application** (ils ne contiennent pas de transcriptions par défaut)
- **Les compteurs des statistiques d'utilisation** (`telemetry.json`, uniquement si vous les avez acceptées, voir plus bas)
- **Les règles médicales téléchargées** (dossier `medical-data/`, uniquement si vous avez choisi de télécharger une mise à jour des données médicales ; aucune donnée personnelle)
- **Les modèles de reconnaissance vocale** (dossier `models/`, les fichiers de modèle que vous avez téléchargés et celui qui est utilisé ; aucune donnée personnelle)

Par défaut, **aucune transcription n'est conservée sur le disque**. L'historique des transcriptions est conservé uniquement en mémoire et il est effacé au bout d'une heure et à la fermeture de l'application. Si vous activez explicitement l'option « Persistance de l'historique », les 5 dernières transcriptions sont enregistrées sur le disque, dans le dossier de données de l'application, mais elles sont effacées de la même manière : au bout d'une heure, à la fermeture et au démarrage de Plumed. Chaque entrée de l'historique conserve aussi le texte obtenu après chaque étape de traitement (pour montrer sur la page d'accueil ce que chaque étape de correction a modifié) ; ces textes suivent exactement les mêmes règles : en mémoire uniquement par défaut, sur le disque uniquement avec « Persistance de l'historique », et uniquement pour ces 5 dernières transcriptions.

Si vous activez « Détails du décodage » (désactivé par défaut, Paramètres > Avancé), chaque dictée garde aussi, avec son entrée de l'historique, ce que le modèle de reconnaissance a envisagé (les morceaux de mots choisis, leurs alternatives et leurs scores), pour comprendre une erreur de reconnaissance. Ces détails restent **en mémoire uniquement**, jamais sur le disque, même avec « Persistance de l'historique », et disparaissent avec leur transcription (5 dernières, au bout d'une heure, à la fermeture, en vidant l'historique) ou quand vous désactivez l'option. Ils ne sont jamais enregistrés pour une dictée de plus de 3 minutes, la page Réunion, l'API locale ni la ligne de commande.

Ces données locales ne sont pas transmises par défaut.

## Étape de grammaire

Le correcteur grammatical (Grammalecte, étape 7 des corrections) est intégré à Plumed et s'exécute sur votre ordinateur. Le texte qu'il vérifie n'est jamais envoyé nulle part et cette étape ne le conserve pas.

## Microphone

Plumed n'écoute pas votre microphone en dehors d'une session d'enregistrement active.

Pendant un enregistrement, l'audio est écrit dans un fichier WAV temporaire, dans un dossier `plumed_recordings` que seul votre compte utilisateur peut lire : sous Linux, dans le dossier d'exécution de la session (`$XDG_RUNTIME_DIR`, en mémoire, effacé à la déconnexion) lorsqu'il y en a un d'utilisable, sinon dans le dossier de cache de Plumed. Le fichier est supprimé après la transcription, sauf si vous avez activé « Conserver les enregistrements audio », qui conserve les 5 derniers, au plus une heure, et jamais au-delà de la fermeture de Plumed (ils sont aussi supprimés au démarrage, au cas où Plumed n'aurait pas pu les supprimer en se fermant).

## Effacement automatique

Pour que Plumed garde le moins de choses possible, les transcriptions et l'audio des dictées sont effacés **au bout d'une heure**, et tous **à la fermeture et au démarrage de Plumed** (le démarrage rattrape une fermeture brutale), même si vous avez activé « Persistance de l'historique » ou « Conserver les enregistrements audio » :

- l'historique des transcriptions (en mémoire et, avec « Persistance de l'historique », sur le disque), y compris les textes de chaque étape de correction et les détails du décodage ;
- les enregistrements audio conservés ;
- la transcription d'une réunion en mémoire, une heure après la fin de son dernier enregistrement.

La sauvegarde de la réunion, désactivée par défaut, fait exception : elle sert à reprendre une réunion après un plantage et suit ses propres règles (voir « Réunion »).

Dans un établissement, l'administrateur de l'ordinateur peut interdire tout ce qui garderait du texte dicté ou de l'audio sur le poste : historique sur le disque, enregistrements conservés, sauvegarde des réunions (une sauvegarde existante est alors supprimée au démarrage), journaux détaillés (Debug et Trace, qui peuvent recopier le texte dicté), détails du décodage et transcription laissée dans le presse-papiers. Il peut aussi imposer la méthode d'insertion du texte, par exemple la saisie directe, qui ne passe jamais par le presse-papiers.

## Contexte pour les dictées courtes

Activé par défaut. Pour mieux reconnaître les dictées très courtes (moins de 2 secondes, ou 3 mots au plus), Plumed conserve les 10 dernières secondes de l'audio des dictées récentes **en mémoire uniquement** et transcrit la dictée courte à la suite de cet audio. Cet audio n'est jamais écrit sur le disque, ne quitte jamais votre ordinateur et est supprimé 5 minutes après la dernière dictée, à la fermeture de Plumed, ou lorsque l'option est désactivée.

## PhoneMic (expérimental)

Cette fonctionnalité est expérimentale : attendez-vous à des bogues.

PhoneMic (le microphone distant) permet à un téléphone, sur n'importe quel réseau, de servir de microphone, par l'intermédiaire d'un serveur relais (par défaut `https://turn.plumed.fr`, ou le même serveur sous le nom `https://phonemic.plumed.olicorne.org` si ce domaine est bloqué ; configurable). Il est **désactivé par défaut**, et rien n'est envoyé tant que vous n'avez pas cliqué sur « Connecter un téléphone ».

- La page du téléphone et le relais sont propres à Plumed (code source dans `PhoneMic_server/`). L'audio est **chiffré de bout en bout** (échange de clés hybride ECDH P-384 et ML-KEM-1024, résistant aux ordinateurs quantiques, puis AES-256-GCM, avec des clés renouvelées toutes les 5 minutes) entre le téléphone et Plumed : le relais transmet des paquets qu'il ne peut pas déchiffrer. Cela suppose que le relais serve une page de téléphone non modifiée : la page et son code de chiffrement proviennent du relais, donc un relais compromis pourrait servir une page qui divulgue l'audio.
- Le QR code contient un secret d'appairage aléatoire que le relais ne voit jamais, et chaque nouveau téléphone doit être accepté d'un clic sur l'ordinateur avant que tout audio soit accepté. Cela empêche un relais de se faire passer pour le téléphone ou de s'interposer.
- Une fois par session, Plumed télécharge la page du téléphone depuis le relais pour vérifier qu'elle est identique à celle qu'il embarque, et affiche un avertissement si elle diffère (sans arrêter PhoneMic : un proxy du réseau de l'ordinateur, fréquent au travail, modifie aussi les pages, sans effet sur un téléphone en données mobiles). Cette vérification décourage une modification de masse de la page, mais pas une attaque ciblée.
- Le téléphone conserve sa session (clés de chiffrement non extractibles, salon) dans le stockage du navigateur pendant 12 h au plus, pour qu'un rechargement de la page ne demande pas de nouveau scan. Elle est effacée à toute erreur définitive (salon fermé, téléphone remplacé, appairage refusé) et lorsqu'un nouveau QR code est scanné. Aucun audio n'y est conservé.
- Le relais conserve tout en mémoire et n'enregistre aucune adresse IP ni aucun identifiant de salon, mais il voit tout de même des métadonnées réseau : les adresses IP, l'horaire et la taille des paquets chiffrés (donc, approximativement, la durée de chaque dictée). N'utilisez qu'un relais auquel vous-même ou votre établissement faites confiance.
- L'audio est conservé en mémoire jusqu'à sa transcription, puis supprimé. La session prend fin lorsque vous cliquez sur « Déconnecter » ou fermez Plumed.

## Statistiques d'utilisation anonymes (sur consentement)

Plumed demande une fois, au démarrage, si vous souhaitez partager des statistiques d'utilisation anonymes. Elles sont **désactivées sauf si vous répondez oui**, et vous pouvez modifier votre réponse à tout moment dans Paramètres > En ligne. Le bouton « Voir ce qui serait envoyé » affiche les données exactes qui seraient envoyées.

- **Finalité** : améliorer Plumed (savoir quelles versions, quels systèmes et quelles fonctionnalités sont utilisés, et à quelle fréquence des erreurs surviennent). Rien d'autre : ni publicité, ni profilage, ni revente.
- **Base légale** : votre consentement (RGPD, art. 6, paragraphe 1, point a).
- **Ce qui est envoyé**, au plus une fois par jour (ou une fois par semaine si l'administrateur de votre établissement l'a choisi) et uniquement les jours où vous utilisez Plumed : la version de l'application, le canal de mise à jour (stable, bêta ou désactivé), si Plumed est configuré par un administrateur (`institution_mode` : aucune politique, politique appliquée ou politique ignorée ; `admin_preset` : réglages initiaux appliqués, oui/non ; `telemetry_frequency` : quotidienne ou hebdomadaire), le système d'exploitation et l'architecture du processeur, le type d'installateur, la langue de l'interface, le nombre de jours depuis l'activation des statistiques, le nom du modèle (la variante du catalogue utilisée, par exemple `ultra-v1-int8`), le nombre de dictées de la période avec la moyenne et la dispersion de leur durée et de leur longueur en caractères, des tranches de durée (moins de 10 s, de 10 à 30 s, de 30 à 120 s, plus de 120 s), la vitesse de traitement, le nombre d'erreurs (chargement du modèle, microphone, collage), et les fonctionnalités activées (sous forme de oui/non ou de fourchettes grossières comme « 1-10 règles »), y compris le nombre de modèles de texte activés (une fourchette, `text_templates` : 0, 1-10, 11-50 ou plus), si vous êtes allé au bout du tutoriel intégré (`tutorial_completed`, oui/non), si les substances actives sont écrites en majuscules et si les marques sont suivies de leurs substances (`dci_capitals` et `brand_dci`, oui/non), et si l'API de transcription locale est activée (`local_api`, oui/non). Les transcriptions faites par cette API sont comptées à part, avec les mêmes agrégats (nombre, durées, longueurs, vitesse) préfixés par `api_`.
- **Ce qui n'est jamais envoyé** : ce que vous dictez, l'audio, vos règles ou les mots de votre dictionnaire, les chemins de fichiers, les noms d'ordinateur ou d'utilisateur, l'heure de chaque dictée, le détail du matériel.
- **Identifiant** : un identifiant aléatoire, sans lien avec vous ni avec votre ordinateur, permet de distinguer les jours d'une même installation. Il est renouvelé tous les 13 mois et jamais prolongé.
- **Où et combien de temps** : envoyées à une instance [Umami](https://umami.is) (logiciel libre de mesure d'audience) auto-hébergée par le mainteneur de Plumed sur un serveur en France, et non à la version hébergée par l'éditeur d'Umami ni à aucun autre service tiers, et conservées au plus 25 mois. Umami ne stocke pas les adresses IP ; toute localisation qu'il déduit de la connexion n'est pas plus fine que le pays ou la ville. Le serveur web placé devant conserve un journal d'accès technique (date, adresse demandée, adresse IP, identification du navigateur) à des fins de dépannage et de sécurité, supprimé automatiquement après 24 heures (base légale : intérêt légitime à maintenir le service sûr et en état de fonctionner).
- **Sur votre ordinateur** : les compteurs de la période en cours et l'identifiant sont conservés dans `telemetry.json`, dans le dossier de données de l'application, jusqu'à leur envoi.
- **Si vous répondez « Plus tard »** : Plumed conserve sur votre ordinateur, dans `telemetry_ask.json`, le nombre de fois où vous avez refusé, la date, ainsi que le nombre de lancements et de dictées depuis (de simples compteurs, jamais envoyés), uniquement pour reposer la question au bout d'au moins 7 jours, 10 dictées et 3 lancements. La troisième fois, « Ne plus jamais demander » est proposé. Toute réponse définitive supprime ce fichier.
- **Retrait du consentement** : désactiver l'option dans les réglages interrompt tout envoi et supprime immédiatement `telemetry.json` (identifiant et compteurs).

Les versions compilées sans serveur de statistiques configuré (par exemple vos propres compilations) n'affichent jamais la question et n'envoient jamais rien.

## Import et export des réglages

Plumed permet d'exporter et d'importer les réglages sous forme de fichiers `.murmure`. Ces fichiers peuvent contenir : les réglages système, les raccourcis, les règles de mise en forme, les mots du dictionnaire, ainsi que vos modifications des listes de l'onglet Corrections (vocabulaire médical, mots qui se ressemblent, règles médicales, règles de grammaire, modèles de texte). Les réglages de l'API de transcription locale (activation, port, clé) ne sont jamais exportés.

## Réunion (expérimental)

La page Réunion transcrit une réunion et distingue ses intervenants **sur votre ordinateur** : l'audio (microphone, PhoneMic ou fichier) n'est envoyé nulle part. Les modèles de distinction des intervenants et de reconnaissance des voix (environ 134 Mo) sont téléchargés dès le démarrage de Plumed (dans une fenêtre qui affiche la progression et permet d'annuler), une seule fois, depuis Hugging Face ou, à défaut, depuis le relais de modèles de Plumed (`models.plumed.fr`, ou `models.plumed.olicorne.org` si ce domaine est bloqué), comme le modèle de reconnaissance vocale. Les empreintes de voix calculées pour reconnaître les intervenants restent en mémoire et ne sont jamais enregistrées ni envoyées.

Par défaut, la réunion est conservée **en mémoire uniquement** : son audio n'est jamais écrit sur le disque et sa transcription est effacée par « Nouvelle réunion », une heure après la fin de son dernier enregistrement, ou à la fermeture de Plumed.

Si vous activez la **sauvegarde de la réunion** (désactivée par défaut, sur la page Réunion), Plumed enregistre au fil de la réunion, selon vos choix, son audio (`audio.wav`), sa transcription (`transcript.json`) et sa progression (`meeting.json` : heure de début, de dernière sauvegarde, durée transcrite), pour pouvoir la reprendre après un plantage. Ces fichiers sont placés dans un dossier temporaire (`plumed-meeting-backup`) : en mémoire sous Linux (`/dev/shm`, effacé au redémarrage), dans le dossier temporaire du système sous Windows et macOS, ou dans le dossier de données de l'application (`meeting-backup`) si vous choisissez de la garder dans le dossier de l'application. Ils ne quittent jamais votre ordinateur et sont supprimés lorsque vous commencez une nouvelle réunion, cliquez sur « Nouvelle réunion » ou choisissez « Supprimer » au démarrage. Windows ne vidant jamais son dossier temporaire, Plumed y supprime au démarrage une sauvegarde qui n'a pas été modifiée depuis plus de 24 heures. Le dossier temporaire peut être lisible par l'administrateur de l'ordinateur : n'activez pas la sauvegarde sur un ordinateur partagé.

## Utilisation du réseau

**Ce programme ne transférera aucune information vers d'autres systèmes en réseau, sauf demande expresse de l'utilisateur ou de la personne qui l'installe ou l'exploite.**

Lorsque vous utilisez des fonctionnalités liées au réseau, des métadonnées réseau courantes (comme votre adresse IP) sont nécessairement visibles du service que vous contactez.

Plumed peut accéder au réseau uniquement pour :

- **Télécharger le modèle de reconnaissance vocale** (uniquement lorsque vous cliquez sur « Continuer » à l'étape du modèle de l'assistant du premier lancement, ou sur « Télécharger » dans Paramètres > Modèle) : les fichiers du modèle sont récupérés depuis Hugging Face, ou à défaut depuis le relais de modèles de Plumed (`models.plumed.fr`, ou `models.plumed.olicorne.org` si ce domaine est bloqué ; le même serveur sous deux noms, exploité par le mainteneur de Plumed, qui relaie les mêmes fichiers depuis Hugging Face et n'enregistre ni les adresses IP ni les fichiers téléchargés). Aucun identifiant, cookie ou donnée d'utilisation n'est envoyé. Les fichiers sont vérifiés à l'aide d'empreintes SHA-256 intégrées à l'application.
- **Vérifier les mises à jour** (s'exécute automatiquement au lancement puis une fois par jour si Plumed reste ouvert, jamais pour les commandes `plumed serve` et `plumed transcribe`, sauf si vous le désactivez dans Paramètres > En ligne)
- **Télécharger et installer les mises à jour** (uniquement lorsque vous choisissez d'installer une mise à jour)
- **Télécharger les modèles de distinction des intervenants et de reconnaissance des voix de la page Réunion** (au démarrage tant qu'ils manquent, dans une fenêtre qui permet de l'annuler, ou lorsque vous cliquez sur « Télécharger » sur cette page ; mêmes sources et mêmes vérifications que le modèle de reconnaissance vocale)
- **PhoneMic, le microphone distant** (uniquement après que vous l'avez activé et cliqué sur « Connecter un téléphone » ; voir plus haut)
- **Les statistiques d'utilisation anonymes** (uniquement si vous les avez acceptées ; voir plus haut)
- **Tester les connexions pour un signalement de bug** (uniquement lorsque vous ouvrez la fenêtre « Signaler un bug ») : Plumed vérifie si GitHub, Hugging Face et les relais de Plumed (`models.plumed.fr`, `models.plumed.olicorne.org`, `turn.plumed.fr`, `phonemic.plumed.olicorne.org`) répondent, par un simple téléchargement d'un petit fichier, sans identifiant. Les informations de débogage affichées (version, système, principaux réglages, résultat de ces tests) ne sont envoyées nulle part : c'est vous qui choisissez de les copier dans un ticket GitHub ou un e-mail.
- **Vérifier les mises à jour des données médicales** (au lancement puis une fois par jour, depuis GitHub ou, si GitHub est inaccessible, depuis le relais de Plumed, uniquement après que vous l'avez accepté au premier lancement ou avec « Rechercher les mises à jour des règles médicales au démarrage et chaque jour » ; aucun identifiant, cookie ou donnée d'utilisation n'est envoyé) et **les télécharger** (uniquement lorsque vous cliquez sur « Télécharger »)

Sous Windows, si une connexion échoue (téléchargements, vérifications de mises à jour, PhoneMic, statistiques d'utilisation si vous les avez acceptées ; par exemple derrière un proxy d'entreprise qui demande une identification), Plumed refait la même requête avec le module réseau de Windows (WinHTTP ; un envoi n'est refait que si le proxy a demandé une identification ou si la connexion n'a pas pu s'établir, donc jamais en double), qui utilise les réglages de proxy du système (y compris la configuration automatique). Votre session Windows n'est présentée (Negotiate/Kerberos ou NTLM, sans jamais transmettre de mot de passe) qu'à un proxy qui la demande, jamais aux sites contactés ; aucun mot de passe n'est demandé ni enregistré. La fenêtre « Signaler un bug » affiche aussi, sous Windows, un résumé des réglages de proxy du système (leur nature et leur nombre, jamais les adresses), ce qui peut lancer la détection automatique du proxy configurée dans Windows ; rien n'est envoyé.

Les serveurs de Plumed (`plumed.fr`, `olicorne.org` et leurs sous-domaines) sont une seule et même machine, à l'adresse fixe `37.59.96.139`. Si une requête vers l'un de ces noms ne peut pas aboutir à la connexion (par exemple un serveur DNS en panne, lent ou qui répond mal), Plumed retente la même requête directement à cette adresse. Il s'agit du même serveur et de la même requête : le certificat HTTPS est toujours vérifié pour le nom du serveur, et rien de plus n'est envoyé.

Les vérifications de mises à jour n'incluent ni votre audio ni vos transcriptions. Sur un ordinateur sans réseau (câble débranché, Wi-Fi coupé, mode avion), Plumed ne tente pas ces vérifications automatiques et attend qu'une connexion revienne (au plus une journée) : pour le savoir, il demande seulement au système s'il existe une route vers internet, ce qui n'envoie rien.

L'API de transcription locale (désactivée par défaut, Paramètres > Avancé) n'accède pas à internet : elle écoute uniquement sur `127.0.0.1`, donc seuls les programmes de votre propre ordinateur qui connaissent la clé peuvent lui envoyer de l'audio, et le texte leur est renvoyé sans rien écrire dans l'historique.

Politiques de confidentialité des tiers : [Déclaration de confidentialité de GitHub](https://docs.github.com/en/site-policy/privacy-policies/github-privacy-statement), [Politique de confidentialité de Hugging Face](https://huggingface.co/privacy)

## Le site plumed.fr

Le site [plumed.fr](https://plumed.fr) (présentation et documentation) mesure sa fréquentation pour savoir quelles pages sont lues et les améliorer. Il utilise pour cela une instance [Umami](https://umami.is) (logiciel libre de mesure d'audience) auto-hébergée par le mainteneur de Plumed sur un serveur en France, et non la version hébergée par l'éditeur d'Umami, joignable à l'adresse `u.plumed.fr`.

- **Pas de cookie** : Umami ne dépose aucun cookie et n'écrit rien dans votre navigateur. Aucun bandeau de consentement n'est donc nécessaire.
- **Ce qui est mesuré** : la page visitée, la page d'où vous venez (référent), le type de navigateur, de système et d'appareil, la taille de l'écran, la langue, et le pays ou la ville déduits de la connexion.
- **Pas d'adresse IP conservée** : l'adresse IP sert seulement, au moment de la visite, à déduire le pays ou la ville et à calculer un identifiant de visite anonyme (une empreinte de l'adresse IP et du navigateur, mélangée à un secret renouvelé chaque mois, qui ne permet pas de retrouver l'adresse). Ni Umami ni le serveur web de `plumed.fr` et `u.plumed.fr` n'enregistrent l'adresse IP.
- **Pas de suivi d'un site à l'autre** : les données ne servent qu'aux statistiques de plumed.fr, ne sont croisées avec aucune autre donnée et ne sont transmises à personne.
- **Durée** : les statistiques ne permettent pas de reconnaître un visiteur ; elles sont conservées tant qu'elles restent utiles pour suivre l'évolution du site.
- **Vous y opposer** : tout bloqueur de contenu (uBlock Origin, etc.) qui bloque `u.plumed.fr` suffit ; le site fonctionne de la même façon.

## Registre des traitements

Le registre des activités de traitement (RGPD, art. 30) décrit chaque traitement de données personnelles réalisé par le mainteneur de Plumed sur ses serveurs. Il suit le [modèle simplifié de la CNIL](https://www.cnil.fr/fr/RGDP-le-registre-des-activites-de-traitement) et est publié ici par transparence. Tout ce qui se passe sur votre ordinateur (dictée, corrections, réglages) n'est pas un traitement par le mainteneur et n'y figure donc pas.

Responsable du traitement : Olivier Cornelis, mainteneur de Plumed, contact : par e-mail, `contact` suivi de l'arobase (@) puis `plumed.fr`, ou https://olicorne.org/fr/contact. Olivier Cornelis est aussi le délégué à la protection des données (même contact).

### Statistiques d'utilisation anonymes (metrics.plumed.fr)

- **Finalité** : mesurer l'usage de l'application pour l'améliorer, et rien d'autre.
- **Base légale** : consentement (désactivé par défaut, demandé au premier lancement, retirable à tout moment dans Paramètres > En ligne).
- **Personnes concernées** : les utilisateurs qui ont accepté.
- **Données** : un identifiant aléatoire renouvelé tous les 13 mois, la version et le canal de mise à jour, l'usage en établissement (politique d'administrateur, réglages initiaux, fréquence d'envoi), le système, l'architecture, le type d'installateur, la langue, des compteurs agrégés (nombre de dictées et de transcriptions par l'API locale, durées, longueurs, erreurs) et les fonctionnalités activées (oui/non ou fourchettes). Jamais d'audio, de texte, de règles ni de mots du dictionnaire.
- **Destinataires** : le mainteneur uniquement. Aucun transfert hors de l'Union européenne.
- **Hébergement** : Umami auto-hébergé sur un serveur en France.
- **Durées** : statistiques supprimées après 25 mois ; l'adresse IP n'est jamais enregistrée dans les statistiques, seulement dans le journal technique du serveur, effacé après 24 heures.
- **Sécurité** : HTTPS, seule l'adresse d'envoi des statistiques est exposée. Les requêtes passent par le pare-feu applicatif CrowdSec : seule une requête reconnue comme une attaque fait enregistrer l'adresse IP dans sa liste de blocage, partagée avec la communauté CrowdSec (CrowdSec SAS, France).

### Relais PhoneMic (turn.plumed.fr, phonemic.plumed.olicorne.org)

- **Finalité** : transmettre l'audio du téléphone vers Plumed sur l'ordinateur de l'utilisateur.
- **Base légale** : exécution du service demandé par l'utilisateur (fonction désactivée par défaut, lancée par un clic sur « Connecter un téléphone »).
- **Personnes concernées** : les utilisateurs de PhoneMic.
- **Données** : audio chiffré de bout en bout (illisible par le serveur), adresse IP utilisée le temps de l'acheminement.
- **Destinataires** : aucun, le relais ne fait que transmettre.
- **Hébergement** : serveur en France. Ce serveur n'est pas un hébergeur de données de santé (HDS) ; un autre relais, par exemple celui de votre établissement, peut être choisi à la place.
- **Durées** : chaque paquet est supprimé dès sa livraison, tout reste en mémoire ; ni adresse IP ni identifiant de salon ne sont journalisés. Seule une ligne par jour est journalisée : le nombre de salons ayant transporté de l'audio ce jour-là, répartis selon le format audio probable (Opus ou PCM), deviné d'après la taille des paquets chiffrés, sans rien qui permette de relier ce décompte à un salon ou à une personne.
- **Sécurité** : HTTPS et chiffrement de bout en bout. Les requêtes passent par le pare-feu applicatif CrowdSec : seule une requête reconnue comme une attaque fait enregistrer l'adresse IP dans sa liste de blocage, partagée avec la communauté CrowdSec (CrowdSec SAS, France).

### Relais des modèles et des mises à jour (models.plumed.fr, models.plumed.olicorne.org)

- **Finalité** : télécharger le modèle de reconnaissance vocale et vérifier les mises à jour quand Hugging Face ou GitHub sont inaccessibles.
- **Base légale** : intérêt légitime (fournir l'application).
- **Personnes concernées** : les utilisateurs dont le réseau bloque Hugging Face ou GitHub.
- **Données** : adresse IP utilisée le temps de la connexion, fichier demandé. Aucune donnée de l'utilisateur.
- **Destinataires** : aucun.
- **Hébergement** : serveur en France.
- **Durées** : ni adresse IP ni fichier téléchargé ne sont journalisés.

### Mesure d'audience du site (plumed.fr, u.plumed.fr)

- **Finalité** : connaître la fréquentation des pages du site plumed.fr pour l'améliorer.
- **Base légale** : intérêt légitime ; mesure d'audience sans cookie, limitée aux statistiques du site et exemptée de consentement selon les conditions de la CNIL.
- **Personnes concernées** : les visiteurs du site plumed.fr.
- **Données** : page visitée, référent, type de navigateur, de système et d'appareil, taille d'écran, langue, pays ou ville déduits de la connexion, identifiant de visite anonyme (empreinte salée renouvelée chaque mois). Aucune adresse IP conservée, aucun cookie.
- **Destinataires** : mainteneur uniquement. Aucun transfert hors de l'Union européenne.
- **Hébergement** : Umami auto-hébergé sur un serveur en France.
- **Durées** : statistiques conservées tant qu'elles restent utiles, sous une forme qui ne permet pas de reconnaître un visiteur ; le serveur web ne tient pas de journal d'accès pour ces adresses.
- **Sécurité** : HTTPS, seuls le script de mesure et l'adresse d'envoi des statistiques sont exposés sur `u.plumed.fr`.

## Vos droits

Vous disposez d'un droit d'accès, de rectification, d'effacement, d'opposition et de limitation sur les données vous concernant, et du droit de retirer votre consentement à tout moment. Les statistiques étant rattachées à un identifiant aléatoire et non à votre identité, le plus simple est de les désactiver dans Paramètres > En ligne, ce qui supprime aussitôt l'identifiant et les compteurs de votre ordinateur. Pour toute demande, écrivez au responsable du traitement (voir le registre ci-dessus). Vous pouvez aussi adresser une réclamation à la [CNIL](https://www.cnil.fr/fr/plaintes).

## Accès au presse-papiers

Pour insérer les transcriptions dans d'autres applications, Plumed peut :

- écrire temporairement la transcription dans le presse-papiers du système,
- simuler une action de collage,
- restaurer le contenu précédent du presse-papiers, même si le collage a échoué, sauf si vous avez activé une option pour conserver la transcription dans le presse-papiers.

La transcription est placée dans le presse-papiers avec les marqueurs qui demandent aux historiques du presse-papiers de l'ignorer : historique et presse-papiers cloud de Windows, gestionnaires d'historique de macOS qui respectent `org.nspasteboard.ConcealedType`, Klipper (KDE) et les gestionnaires Linux qui respectent `x-kde-passwordManagerHint` sous X11. Sous Wayland, ce marqueur n'est pas disponible. Un gestionnaire d'historique peut aussi ignorer ces marqueurs.

Le contenu du presse-papiers n'est pas transmis par Plumed.

## Pratiques de sécurité

Nous utilisons des outils d'analyse statique tels que **SonarQube** pour aider à détecter d'éventuelles vulnérabilités et problèmes de sécurité. L'analyse automatisée ne couvre pas 100 % du code ni tous les scénarios, et elle ne constitue pas une garantie de sécurité.

## Logiciel libre

Plumed est publié sous la licence GNU AGPL v3. Le code source peut être audité par tous :

[https://github.com/PlumedOrg/Plumed](https://github.com/PlumedOrg/Plumed)

Plumed est un fork de [Murmure](https://www.murmure.app/) (code source : [Kieirra/murmure](https://github.com/Kieirra/murmure)), dont la politique de confidentialité sert de base à ce document.

## Exclusion de garantie (mentions légales)

**LE LOGICIEL EST FOURNI « TEL QUEL », SANS GARANTIE D'AUCUNE SORTE, EXPRESSE OU IMPLICITE.**

Dans toute la mesure permise par la loi, les auteurs et contributeurs ne sauraient être tenus responsables de toute réclamation, de tout dommage ou de toute autre responsabilité découlant du logiciel ou de son utilisation, ou s'y rapportant.
