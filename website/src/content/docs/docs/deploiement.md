---
title: Guide pour les établissements
description: Pour les services informatiques, installer Plumed sur de nombreux postes, verrouiller des fonctionnalités et fournir des réglages communs, sans déranger les utilisateurs.
---

Cette page s'adresse aux services informatiques qui installent Plumed sur plusieurs postes (hôpital, clinique, cabinet de groupe). Une personne qui utilise Plumed seule n'en a pas besoin.

## À quoi ça sert

Le but est de vous simplifier la vie : vous préparez deux petits fichiers une fois, vous les copiez sur les postes avec vos outils habituels, et Plumed s'y conforme à chaque démarrage. Les utilisateurs n'ont rien à faire et ne voient pas de questions inutiles.

Deux fichiers, tous deux facultatifs :

- **`policy.json`, la politique** : elle verrouille. Elle peut couper des fonctionnalités (statistiques, PhoneMic, mises à jour des règles...), masquer des pages, imposer le canal de mise à jour, imposer le serveur qu'utilise une fonctionnalité autorisée (relais PhoneMic, miroir de téléchargement), fournir le modèle et les règles médicales, et adapter l'apparence (nom et logo de l'établissement). L'utilisateur ne peut pas revenir dessus.
- **`preset.murmure`, les réglages prédéfinis** : des réglages de départ (raccourcis, dictionnaire, règles de mise en forme...), appliqués une fois. L'utilisateur peut les modifier ensuite.

Rien n'est activé dans le dos des utilisateurs : la politique ne fait que désactiver des fonctionnalités ou imposer à quel serveur se connecte une fonctionnalité que l'utilisateur garde le droit d'utiliser. Elle n'allume jamais une fonctionnalité à sa place. La seule exception est `health_endpoint`, qui ajoute une adresse de supervision à l'API locale, et seulement si l'utilisateur a lui-même activé cette API (voir les recettes).

## Démarrage rapide

1. Créez le dossier de l'administrateur (son emplacement selon le système est donné plus bas).
2. Déposez-y `policy.json` et/ou `preset.murmure`.
3. Réglez les droits : le dossier et les fichiers doivent appartenir à l'administrateur et ne pas être modifiables par les utilisateurs (commandes plus bas).
4. Lancez Plumed (ou relancez-le) et ouvrez **Paramètres > Général** : la carte en haut doit indiquer **Mode institutionnel** et lister ce que la politique impose.

Pour un premier essai, ce `policy.json` suffit :

```json
{
  "institution_name": "Centre hospitalier de Exemple"
}
```

## Emplacement des fichiers et droits

| Système | Dossier de l'administrateur |
| --- | --- |
| Windows | `C:\ProgramData\Plumed` |
| macOS | `/Library/Application Support/Plumed` |
| Linux | `/etc/plumed` |

Chaque fichier fait au plus 10 Mo. Plumed lit ces fichiers à son démarrage : après une modification, relancez Plumed sur le poste.

### Linux

```sh
sudo mkdir -p /etc/plumed
sudo cp policy.json preset.murmure /etc/plumed/
sudo chown root:root /etc/plumed /etc/plumed/policy.json /etc/plumed/preset.murmure
sudo chmod 755 /etc/plumed
sudo chmod 644 /etc/plumed/policy.json /etc/plumed/preset.murmure
```

Plumed accepte un fichier qui appartient à root et que ni le groupe ni les autres ne peuvent modifier, dans un dossier qui respecte les mêmes règles. Les liens symboliques sont refusés.

### macOS

```sh
sudo mkdir -p "/Library/Application Support/Plumed"
sudo cp policy.json preset.murmure "/Library/Application Support/Plumed/"
sudo chown root:wheel "/Library/Application Support/Plumed" "/Library/Application Support/Plumed/policy.json" "/Library/Application Support/Plumed/preset.murmure"
sudo chmod 755 "/Library/Application Support/Plumed"
sudo chmod 644 "/Library/Application Support/Plumed/policy.json" "/Library/Application Support/Plumed/preset.murmure"
```

Mêmes règles que sous Linux.

### Windows

Dans PowerShell lancé en tant qu'administrateur :

```powershell
New-Item -ItemType Directory "C:\ProgramData\Plumed"
icacls "C:\ProgramData\Plumed" /inheritance:r /grant:r "*S-1-5-18:(OI)(CI)F" "*S-1-5-32-544:(OI)(CI)F" "*S-1-5-32-545:(OI)(CI)RX"
Copy-Item policy.json, preset.murmure "C:\ProgramData\Plumed\"
icacls "C:\ProgramData\Plumed" /setowner "*S-1-5-32-544" /T
icacls "C:\ProgramData\Plumed\policy.json"
```

Ce que font ces commandes : la deuxième retire les droits hérités du dossier, donne le contrôle total au système (SYSTEM) et aux administrateurs, et la seule lecture aux utilisateurs ; les fichiers copiés ensuite reçoivent les mêmes droits. La quatrième donne le dossier et ses fichiers au groupe Administrateurs. La dernière affiche les droits du fichier pour vérification : seuls le système et les administrateurs doivent avoir `(F)`, les utilisateurs `(RX)`, et personne d'autre ne doit apparaître. Les groupes sont désignés par leur identifiant (`S-1-5-18`, `S-1-5-32-544`, `S-1-5-32-545`) pour que les commandes marchent aussi sur un Windows en français, où les noms des groupes sont traduits.

Copiez les fichiers (`Copy-Item`), ne les déplacez pas : un fichier déplacé garde ses anciens droits au lieu de prendre ceux du dossier.

Plumed accepte un fichier (et son dossier, vérifié en premier) qui n'est pas un lien symbolique ni une jonction, dont le propriétaire est SYSTEM, Administrateurs ou TrustedInstaller, et sur lequel personne d'autre n'a le droit d'écrire, de supprimer ou de changer les droits.

:::caution[Créez le dossier avant les utilisateurs]
Sous Windows, n'importe quel utilisateur peut créer `C:\ProgramData\Plumed` avant l'administrateur. Le dossier ne lui appartenant pas, Plumed ignore alors `policy.json` et `preset.murmure` et fonctionne comme une installation personnelle : Paramètres > Général affiche « Mode personnel » avec un avertissement indiquant que la politique a été ignorée.

Créez donc le dossier en tant qu'administrateur lors du déploiement, avant que les utilisateurs ne se connectent. S'il existe déjà, rendez-le aux administrateurs et retirez aux utilisateurs le droit d'y écrire :

```powershell
takeown /F "C:\ProgramData\Plumed" /A /R /D O
icacls "C:\ProgramData\Plumed" /reset /T
icacls "C:\ProgramData\Plumed" /inheritance:r /grant:r "*S-1-5-32-544:(OI)(CI)F" "*S-1-5-18:(OI)(CI)F" "*S-1-5-32-545:(OI)(CI)RX" /T
```

`/D O` répond « Oui » sur un Windows en français ; sur un Windows en anglais, écrivez `/D Y`.
:::

### Fichier refusé ou inutilisable

- **Fichier qui n'appartient pas à l'administrateur** (mauvais propriétaire, modifiable par un utilisateur) : il est ignoré, comme s'il n'existait pas, et un avertissement est écrit dans le journal. Ainsi, un utilisateur qui crée lui-même le dossier ne peut ni imposer sa politique, ni bloquer les autres.
- **Fichier de confiance mais inutilisable** (JSON invalide, champ inconnu, valeur invalide, fichier trop gros) : Plumed applique la politique la plus stricte, qui coupe toutes les fonctionnalités verrouillables (statistiques d'utilisation, PhoneMic, API locale, mises à jour des règles médicales, ligne de commande `plumed`, boutons du SpeechMike, journaux Debug et Trace, historique sur le disque, enregistrements conservés, sauvegarde des réunions, transcription laissée dans le presse-papiers), et écrit une erreur dans le journal. Une faute de frappe ne peut donc jamais ouvrir ce que vous vouliez fermer.

Dans les deux cas, la carte de Paramètres > Général le signale. Elle liste aussi, comme `/api/health` (voir les recettes), chaque problème rencontré avec les fichiers de l'administrateur : champ ignoré, image refusée, dossier de modèle ou de règles refusé, réglages prédéfinis non appliqués.

## La politique (`policy.json`)

Pour partir d'un fichier complet, **Paramètres > Général > Copier le modèle de policy.json** copie tous les champs avec leur valeur par défaut, qui ne verrouille rien : collez-le dans `policy.json`, puis modifiez ce dont vous avez besoin.

Valeurs recommandées pour un établissement (colonne « Recommandé » du tableau ci-dessous). Remplacez les `TODO` avant de déployer : tant qu'il en reste un, le fichier est invalide et Plumed applique la politique la plus stricte, avec un avertissement dans **Paramètres > Général**.

```json
{
  "app_update_channel": "stable",
  "telemetry": "daily",
  "allow_phone_mic": false,
  "allow_local_api": false,
  "allow_medical_data_updates": true,
  "allow_cli_import": false,
  "allow_command_line": true,
  "allow_speechmike": true,
  "allow_debug_logs": false,
  "allow_saved_history": false,
  "allow_kept_recordings": false,
  "allow_meeting_backup": false,
  "allow_clipboard_copy": false,
  "allow_decoding_details": true,
  "paste_method": null,
  "hidden_pages": [],
  "hidden_settings_tabs": [],
  "health_endpoint": false,
  "phone_mic_relay": null,
  "update_mirror": null,
  "model_folder": null,
  "allow_non_plumed_models": false,
  "rules_folder": null,
  "institution_name": "TODO : nom de l'établissement",
  "icon": "TODO : chemin complet du logo, ou null",
  "primary_color": "TODO : couleur #rrggbb, ou null"
}
```

`null` (sans guillemets) revient à omettre le champ.

Sous Windows, les chemins s'écrivent avec des barres obliques inverses doublées : `"C:\\ProgramData\\Plumed\\modele"`.

| Champ | Depuis | Type | Par défaut | Recommandé | Effet |
| --- | --- | --- | --- | --- | --- |
| `app_update_channel` | 1.14.0 | `"stable"`, `"beta"` ou `"disabled"` | aucun (l'utilisateur choisit) | `"stable"` | Impose le canal de mise à jour de l'application. `"disabled"` coupe la vérification automatique. |
| `telemetry` | 1.15.0 | `"daily"`, `"weekly"` ou `"no_i_really_dont_want_to_contribute_to_the_plumed_dev_statistics"` | `"daily"` | `"daily"` (ou `"weekly"`) | Fréquence maximale d'envoi des statistiques d'utilisation anonymes, pour les utilisateurs qui les ont acceptées (chacun reste libre de refuser). La dernière valeur les coupe : question jamais posée, fichiers de statistiques supprimés. Lisez d'abord la section suivante. |
| `allow_phone_mic` | 1.14.0 | booléen | `true` | `false`, ou `true` avec votre propre `phone_mic_relay` | `false` : PhoneMic (téléphone comme microphone) coupé et retiré des choix de source. |
| `allow_local_api` | 1.14.0 | booléen | `true` | `false`, sauf logiciel qui s'en sert | `false` : API de transcription locale coupée. |
| `allow_medical_data_updates` | 1.14.0 | booléen | `true` | `true`, ou `false` avec `rules_folder` sans internet | `false` : vérification en ligne des mises à jour des règles médicales coupée, question jamais posée. L'installation hors ligne de fichiers de règles reste possible. |
| `allow_cli_import` | 1.14.0 | booléen | `true` | `false` | `false` : la commande `plumed import` reste refusée, l'utilisateur ne peut pas l'autoriser. |
| `allow_command_line` | 1.16.0 | booléen | `true` | `true`, `false` si aucun raccourci ni script n'utilise la commande `plumed` | `false` : toutes les commandes `plumed` sont refusées (`--transcription`, `--paste-last`, `--cancel`, `--quit`, `import`, `transcribe`, `serve`, voir [Ligne de commande](/docs/fonctionnalites/ligne-de-commande/)) ; `--help`, `--version` et le lancement normal de Plumed restent possibles. Implique `allow_cli_import: false`. |
| `allow_speechmike` | 1.14.0 | booléen | `true` | `true`, `false` si Dragon ou SpeechExec gère déjà ses boutons | `false` : boutons du Philips SpeechMike ignorés et interrupteur masqué (Windows). |
| `allow_debug_logs` | 1.15.0 | booléen | `true` | `false` | `false` : niveaux de journal Debug et Trace interdits. Trace recopie le texte dicté dans le fichier de journal ; Debug ne le fait pas, mais il est interdit aussi par prudence. Un niveau plus détaillé est ramené à Info, y compris l'option `-v` de la ligne de commande. |
| `allow_saved_history` | 1.15.0 | booléen | `true` | `false` | `false` : l'historique des cinq dernières transcriptions reste en mémoire, jamais sur le disque. |
| `allow_kept_recordings` | 1.15.0 | booléen | `true` | `false` | `false` : les enregistrements audio sont supprimés après la transcription. |
| `allow_meeting_backup` | 1.15.0 | booléen | `true` | `false` | `false` : sauvegarde de secours des réunions coupée ; une sauvegarde existante est supprimée au démarrage. |
| `allow_clipboard_copy` | 1.15.0 | booléen | `true` | `false` | `false` : la transcription ne reste pas dans le presse-papiers après l'insertion (son ancien contenu est remis). |
| `allow_decoding_details` | 1.18.0 | booléen | `true` | `true` (réglage désactivé par défaut, en mémoire seulement) | `false` : détails du décodage (hypothèses du modèle de reconnaissance, affichées dans l'historique pour comprendre une erreur) interdits et interrupteur grisé. |
| `paste_method` | 1.15.0 | `"ctrl_v"`, `"ctrl_shift_v"` ou `"direct"` | aucun | `null`, ou TODO : la méthode qui marche dans votre dossier patient | Impose la méthode d'insertion du texte (Standard, Terminal ou Direct) et garde l'insertion automatique activée. `"direct"` tape le texte sans jamais passer par le presse-papiers (expérimental sous Wayland). |
| `hidden_pages` | 1.14.0 | liste parmi `"tutorial"`, `"meeting"`, `"corrections"` | vide | `[]` | Masque ces pages (Tutoriel, Réunion, Corrections). Dicter, Paramètres et « Signaler un bug » restent toujours. Masquer Réunion évite aussi le téléchargement de ses modèles au démarrage. |
| `hidden_settings_tabs` | 1.14.0 | liste parmi `"shortcuts"`, `"audio"`, `"online"`, `"model"`, `"overlay"`, `"import-export"`, `"advanced"`, `"faq"` (depuis 1.16.0), `"logs"` | vide | `[]` | Masque ces onglets des paramètres. L'onglet Général reste toujours. |
| `health_endpoint` | 1.14.0 | booléen | `false` | `false`, `true` seulement avec un outil de supervision | `true` : ajoute l'adresse de supervision `/api/health` à l'API locale, si l'utilisateur l'a activée (voir les recettes). |
| `phone_mic_relay` | 1.14.0 | adresse `https://...` (`http://` seulement sur localhost) | aucun | `null`, ou TODO : l'adresse de votre relais | Impose le relais PhoneMic. L'utilisateur ne peut pas en choisir un autre. |
| `update_mirror` | 1.14.0 | adresse `https://...`, chemin autorisé | aucun | `null`, ou TODO : l'adresse de votre miroir sans internet | Remplace GitHub, Hugging Face et les relais de Plumed pour tous les téléchargements et vérifications (voir les recettes). |
| `model_folder` | 1.14.0 | chemin complet | aucun | `null`, ou TODO : le dossier du modèle sans internet | Impose un modèle de reconnaissance vocale déjà installé dans ce dossier, sans téléchargement. |
| `allow_non_plumed_models` | 1.14.0 | booléen | `false` | `false` | `true` : accepte dans `model_folder` un modèle qui ne fait pas partie du catalogue de Plumed. |
| `rules_folder` | 1.14.0 | chemin complet | aucun | `null`, ou TODO : le dossier des règles sans internet | Installe au démarrage les règles médicales et de dictée signées déposées dans ce dossier. Coupe la vérification en ligne et l'installation hors ligne par l'utilisateur. |
| `institution_name` | 1.14.0 | texte, 1 à 80 caractères | aucun | TODO : nom de l'établissement | Nom de l'établissement, affiché dans la barre latérale et dans Paramètres > Général. |
| `icon` | 1.14.0 | chemin complet d'une image | aucun | TODO : chemin du logo, ou `null` | Remplace le logo de Plumed en haut de la barre latérale. |
| `primary_color` | 1.14.0 | couleur `#rrggbb` | aucune | TODO : couleur, ou `null` | Couleur principale de l'interface. |

Un champ inconnu ou une valeur invalide (mauvais type, comme `"false"` entre guillemets au lieu de `false`, canal inconnu, adresse en `http://` hors localhost, chemin vide, relatif ou contenant des caractères de contrôle, page ou onglet cité deux fois, couleur mal écrite...) rend tout le fichier inutilisable, donc applique la politique la plus stricte (voir plus haut). Le message d'erreur nomme le champ en cause et la version de Plumed installée.

Un champ valide mais rendu inutile par un autre est accepté avec un avertissement : `allow_non_plumed_models` sans `model_folder`, `health_endpoint` avec `"allow_local_api": false`, `phone_mic_relay` avec `"allow_phone_mic": false`.

### Mises à jour de Plumed et compatibilité

- **Un fichier écrit pour une version de Plumed reste valable dans toutes les suivantes**, avec le même sens. Un champ n'est jamais renommé, supprimé ni détourné : un champ retiré reste compris et converti, avec un avertissement dans **Paramètres > Général** qui dit quoi écrire à la place (tableau ci-dessous). Vous pouvez donc mettre Plumed à jour sans toucher à `policy.json`.
- **L'inverse n'est pas vrai** : un champ ou une valeur plus récent que la version installée (par exemple `"faq"` dans `hidden_settings_tabs` sur Plumed 1.15.0) rend le fichier inutilisable sur cette version, donc applique la politique la plus stricte. Si plusieurs versions de Plumed cohabitent dans l'établissement, écrivez la politique pour la plus ancienne : vérifiez la colonne « Depuis », ou partez du modèle copié depuis **Paramètres > Général** de cette version.
- Une nouvelle version peut ajouter des fonctionnalités verrouillables : elles restent autorisées tant que vous n'ajoutez pas leur champ. Lisez les notes de version avant de déployer.

Champs retirés :

| Champ | Depuis | Retiré dans | Remplacé par |
| --- | --- | --- | --- |
| `allow_telemetry` | 1.14.0 | 1.15.0 | `telemetry` : `false` est converti en `"no_i_really_dont_want_to_contribute_to_the_plumed_dev_statistics"`, avec un avertissement ; refusé s'il contredit `telemetry` (`"weekly"`). |
| `hide_author_mention` | 1.14.0 | 1.15.0 | Rien : ignoré avec un avertissement, la mention de l'auteur reste toujours affichée. |

## Statistiques d'utilisation : une demande du développeur

Plumed est développé par une seule personne. Les statistiques d'utilisation anonymes sont le seul moyen de savoir combien de personnes l'utilisent, sur quels systèmes, quelles fonctionnalités servent vraiment et quelles erreurs surviennent : c'est ce qui guide les corrections et les priorités.

Elles ne contiennent jamais de texte dicté, d'audio, de règle ni de nom : seulement des compteurs agrégés et des oui/non, détaillés dans la [politique de confidentialité](/confidentialite/). Chaque utilisateur doit de toute façon les accepter lui-même, et peut les refuser ou les couper à tout moment. Elles indiquent aussi si Plumed est utilisé en établissement (politique appliquée ou non, réglages prédéfinis ou non), sans jamais dire lequel.

Merci donc de ne pas les couper pour tout l'établissement. Si un envoi quotidien vous gêne, choisissez `"telemetry": "weekly"` (au plus un envoi par semaine). La valeur qui les coupe porte volontairement un nom long, pour que ce choix reste réfléchi.

## Serveurs de Plumed et hébergement de données de santé (HDS)

Pour l'instant, les serveurs de Plumed ne sont **pas certifiés HDS** (hébergement de données de santé) : ni le serveur de statistiques (`metrics.plumed.fr`), ni les relais (`turn.plumed.fr` pour PhoneMic, `models.plumed.fr` pour les modèles et les mises à jour). Ce qui y passe :

- **Statistiques** : des compteurs agrégés et des oui/non, jamais de texte dicté ni d'audio (voir la [politique de confidentialité](/confidentialite/)).
- **Relais PhoneMic** : l'audio du téléphone, chiffré de bout en bout ; le relais ne peut ni l'écouter ni le modifier, mais il voit passer les paquets chiffrés.
- **Modèles et mises à jour** : uniquement des fichiers publics, vérifiés par Plumed avec les signatures intégrées à l'application.

Tous ces noms (sous `plumed.fr` et `plumed.olicorne.org`) désignent un même serveur, à l'adresse `37.59.96.139`. Si un nom ne peut pas être joint (par exemple un serveur DNS en panne ou lent), Plumed retente directement à cette adresse, en vérifiant toujours le certificat HTTPS pour le nom. Pour autoriser ces serveurs dans un pare-feu, autorisez donc cette adresse (HTTPS, port 443).

L'hébergement du relais PhoneMic sur le serveur HDS d'[InterHop.org](https://interhop.org/) est prévu. D'ici là, si votre établissement l'exige, coupez PhoneMic (`"allow_phone_mic": false`) ou imposez votre propre relais (`phone_mic_relay`), et servez les téléchargements depuis votre propre miroir (`update_mirror`) : voir les recettes ci-dessous.

Tout est libre et open source (le relais est dans le dossier `PhoneMic_server/` du [dépôt](https://github.com/PlumedOrg/Plumed), les statistiques reposent sur [Umami](https://umami.is/)). Le développeur sera ravi de vous aider à déployer ces serveurs sur les vôtres ou chez un hébergeur HDS : écrivez à `contact` suivi de l'arobase (@) puis `plumed.fr`, ou ouvrez un ticket sur [GitHub](https://github.com/PlumedOrg/Plumed/issues/new/choose).

## Recettes

### Minimale : seulement le nom de l'établissement

```json
{
  "institution_name": "Centre hospitalier de Exemple"
}
```

Rien n'est verrouillé : Plumed affiche le nom de l'établissement et passe en mode institutionnel.

### Hôpital verrouillé

Pas de PhoneMic, pas d'API locale, aucun texte dicté ni audio conservé sur le poste, statistiques hebdomadaires, mises à jour stables seulement, interface réduite à l'essentiel :

```json
{
  "app_update_channel": "stable",
  "telemetry": "weekly",
  "allow_phone_mic": false,
  "allow_local_api": false,
  "allow_cli_import": false,
  "allow_debug_logs": false,
  "allow_saved_history": false,
  "allow_kept_recordings": false,
  "allow_meeting_backup": false,
  "allow_clipboard_copy": false,
  "allow_decoding_details": false,
  "hidden_pages": ["meeting"],
  "hidden_settings_tabs": ["advanced", "import-export"],
  "institution_name": "Centre hospitalier de Exemple"
}
```

### Réseau sans accès à internet, avec un miroir interne

```json
{
  "update_mirror": "https://plumed-miroir.exemple.local",
  "phone_mic_relay": "https://plumed-relais.exemple.local"
}
```

Avec `update_mirror`, Plumed ne contacte plus GitHub, Hugging Face ni les relais de Plumed : le modèle, les mises à jour de l'application et celles des règles viennent uniquement du miroir. Le miroir doit répondre comme le relais de Plumed (code dans le dossier `PhoneMic_server/` du dépôt) :

- `GET /healthz` répond `ok` ;
- `/models/<propriétaire>/<nom>/<fichier>?revision=<commit>` pour les fichiers des modèles ;
- `/releases/latest/download/latest.json` et `/releases/download/<version>/<fichier>` pour les mises à jour de l'application et des règles ;
- `/releases/list` pour le canal bêta.

Le relais de Plumed fait tout cela en allant chercher les fichiers sur GitHub et Hugging Face : installé sur un serveur de votre établissement qui, lui, a accès à internet, il sert de miroir aux postes qui n'y ont pas accès. Tous les fichiers restent vérifiés par Plumed avec les signatures et les empreintes intégrées à l'application : un miroir ne peut rien modifier. Un miroir en `http://` n'est accepté que sur localhost, et seulement pour le modèle et les règles : les mises à jour de l'application exigent `https://`.

### Modèle et règles déjà installés

```json
{
  "model_folder": "/etc/plumed/modele",
  "rules_folder": "/etc/plumed/regles"
}
```

**Modèle.** Le dossier contient les cinq fichiers du modèle, sous ces noms : `encoder-model.int8.onnx`, `decoder_joint-model.int8.onnx`, `nemo128.onnx`, `vocab.txt`, `config.json`. Le plus simple est de les copier depuis un poste où Plumed a déjà téléchargé le modèle. Plumed calcule leurs empreintes SHA-256 une fois par lancement et les compare au catalogue de Plumed. Avec `allow_non_plumed_models: true`, un autre modèle est accepté : seule la présence des cinq fichiers est alors vérifiée. Le dossier et ses fichiers doivent appartenir à l'administrateur, comme `policy.json`. Un dossier refusé laisse Plumed sans modèle, et rien n'est téléchargé. Tant que le modèle est imposé, l'étape du modèle de l'assistant du premier lancement n'apparaît pas, et l'utilisateur ne peut pas en choisir un autre dans Paramètres > Modèle.

**Règles.** Déposez dans le dossier les fichiers publiés des versions `medical-data` et/ou `dictation-rules` du dépôt GitHub de Plumed (le manifeste, sa signature et les fichiers de données, compressés ou non). Au démarrage, Plumed installe chaque ensemble plus récent que celui qu'il utilise, après en avoir vérifié la signature et les empreintes. Les fichiers doivent appartenir à l'administrateur ; un fichier refusé est ignoré et signalé dans le journal.

### Supervision avec `/api/health`

```json
{
  "health_endpoint": true
}
```

L'API de transcription locale doit aussi être activée par l'utilisateur dans Paramètres > Avancé : ni la politique ni les réglages prédéfinis ne peuvent l'activer à sa place (voir [API locale](/docs/fonctionnalites/api-locale/)). Elle n'écoute que sur l'ordinateur lui-même (`127.0.0.1`, port 4800 par défaut). Un outil de supervision installé sur le poste peut alors l'interroger, sans clé :

```sh
curl http://127.0.0.1:4800/api/health
```

Réponse `200` avec `"status":"ready"` quand un modèle est chargé, sinon `503` avec `"status":"not_ready"`. Le champ `policy` dit ce qu'est devenue la politique (`status` : `"none"` sans fichier, `"applied"`, `"unreadable"` pour un fichier inutilisable, `"untrusted"` pour un fichier ignoré) et liste dans `warnings` chaque problème rencontré avec les fichiers de l'administrateur, tel qu'écrit dans le journal :

```json
{
  "policy": {
    "status": "applied",
    "warnings": ["Administrator policy: hide_author_mention ignored (removed: the author mention always stays)"]
  },
  "service": "plumed",
  "status": "ready"
}
```

Sans `health_endpoint`, cette adresse n'existe pas : n'importe quelle page web pourrait sinon s'en servir pour savoir que le visiteur utilise Plumed.

## Les réglages prédéfinis (`preset.murmure`)

1. Sur un poste, réglez Plumed comme vous le souhaitez, puis exportez les réglages dans **Paramètres > Import / export** (fichier `.murmure`). Ne cochez que les catégories à imposer.
2. Copiez ce fichier sous le nom `preset.murmure` dans le dossier de l'administrateur, avec les mêmes droits que `policy.json`.

Au démarrage suivant, Plumed fusionne ces réglages avec ceux de chaque utilisateur, une seule fois : l'utilisateur peut ensuite les modifier. Si vous remplacez le fichier par un autre contenu, il est de nouveau appliqué une fois. Comme tout import, il ne peut pas activer une fonctionnalité réseau.

Petit exemple valide (langue, son de début et de fin de dictée, raccourci, un mot du dictionnaire) :

```json
{
  "version": 1,
  "app_version": "1.13.0",
  "exported_at": "2026-12-15T10:00:00Z",
  "categories": {
    "settings": {
      "language": "fr",
      "sound_enabled": true,
      "sound_volume": 30
    },
    "shortcuts": {
      "record_shortcut": "ctrl+space"
    },
    "dictionary": ["Vauclaire"]
  }
}
```

Sous Linux, une seule commande copie le fichier avec les bons droits :

```sh
sudo install -D -o root -g root -m 644 preset.murmure /etc/plumed/preset.murmure
```

## Ce que voient les utilisateurs

- En haut de **Paramètres > Général**, une carte indique **Mode institutionnel** (une politique ou des réglages prédéfinis s'appliquent) ou **Mode personnel**, avec la liste de ce que la politique impose. Un fichier inutilisable ou ignoré y est signalé par un avertissement.
- Les réglages verrouillés sont désactivés, avec la mention **« Réglé par l'administrateur »**.
- Les pages et onglets masqués n'apparaissent pas ; une fonctionnalité interdite (PhoneMic par exemple) disparaît des choix.
- Les questions du premier lancement auxquelles la politique répond déjà ne sont pas posées : statistiques d'utilisation, mises à jour des règles médicales, canal de mise à jour, et choix du modèle quand `model_folder` est utilisé.

## Personnalisation

Les champs `institution_name`, `icon` et `primary_color` adaptent l'apparence de Plumed à votre établissement. Ils ne verrouillent rien.

- `institution_name` : affiché sous le logo, au-dessus de la mention de l'auteur.
- `icon` : une image PNG, JPEG, WebP ou SVG (le type est déduit de l'extension), de 1 Mo au plus, qui doit appartenir à l'administrateur comme `policy.json`, par exemple `"C:\\ProgramData\\Plumed\\logo.png"` ou `"/etc/plumed/logo.svg"`. Une image refusée (absente, trop grosse, dont le contenu ne correspond pas à l'extension) laisse le logo de Plumed, et la raison est écrite dans le journal.
- `primary_color` : par exemple `"#1e3a8a"`. Le texte posé sur cette couleur passe en noir ou en blanc, selon ce qui se lit le mieux.

Sous le logo, deux lignes discrètes mentionnent toujours l'auteur de Plumed et le soutien d'InterHop : aucun champ ne les masque. Plumed est gratuit et développé par une seule personne, Olivier Cornelis, interne en psychiatrie, sur son temps libre, sans équipe marketing ni budget de communication : ces deux lignes sont sa seule visibilité auprès des personnes qui utilisent Plumed chaque jour. La page « À propos » et les remerciements restent eux aussi toujours accessibles, car les licences des logiciels sur lesquels Plumed s'appuie l'exigent.

## Dictaphone Philips SpeechMike (Windows)

Sous Windows, Plumed reconnaît les boutons du Philips SpeechMike Premium Air (SMP3700), sans pilote à installer ni réglage à faire :

- **REC** enregistre une dictée, comme le raccourci de dictée et dans le même mode (maintenir pour parler, ou appuyer une fois pour commencer puis une fois pour finir) ;
- **F1** annule la dictée en cours, sans rien transcrire ;
- **F2** colle de nouveau la dernière transcription.

Le dictaphone peut être branché avant ou après le lancement de Plumed : Plumed le cherche toutes les 5 secondes. Les boutons sont ignorés pendant que vous modifiez un raccourci dans les paramètres.

Si un autre logiciel (Dragon, SpeechExec) utilise déjà ces boutons, désactivez « Boutons du Philips SpeechMike » dans Paramètres > Général. L'administrateur peut aussi les couper pour tout le monde avec `"allow_speechmike": false` dans `policy.json`.

Le SpeechMike doit être dans son mode d'événements par défaut (mode 0). Dragon ou SpeechExec peuvent le changer : si les boutons ne font rien, consultez le journal de Plumed (Paramètres > Logs), qui l'indique, et remettez ce mode avec l'outil de configuration de Philips.

:::caution
Cette prise en charge, reprise du fork de Murmure du Centre Hospitalier de Vauclaire, n'a pas encore été essayée avec un vrai SpeechMike dans Plumed. Merci de signaler tout problème.
:::

## Questions fréquentes et dépannage

**J'ai modifié `policy.json` mais rien ne change.** Plumed lit les fichiers à son démarrage : quittez Plumed complètement (y compris depuis son icône dans la zone de notification) et relancez-le.

**La carte indique que le fichier est ignoré.** Le fichier ou son dossier n'appartient pas à l'administrateur, ou un utilisateur peut le modifier. Reprenez les commandes de la section « Emplacement des fichiers et droits ». Sous Windows, vérifiez avec `icacls` que le fichier n'a pas gardé d'anciens droits (fichier déplacé au lieu d'être copié).

**Tout est coupé alors que je n'ai rien demandé de tel.** Le fichier est de confiance mais inutilisable : JSON invalide, champ mal orthographié ou valeur invalide. Plumed applique alors la politique la plus stricte. Le journal (Paramètres > Logs, ou le fichier exporté depuis cet onglet) indique la cause. Un validateur JSON aide à trouver une virgule en trop.

**Les réglages prédéfinis ne s'appliquent plus.** Ils ne s'appliquent qu'une fois par contenu de fichier, pour laisser l'utilisateur les modifier. Pour les appliquer de nouveau, changez le contenu du fichier.

**Peut-on activer une fonctionnalité réseau pour tout le monde ?** Non : la politique ne fait que couper ou imposer un serveur, et les réglages prédéfinis ne peuvent pas toucher aux réglages réseau. Ce qui se connecte à internet reste un choix de l'utilisateur.

**Peut-on mémoriser un téléphone pour PhoneMic, sans rescanner le QR code ?** Non, et c'est voulu. L'appairage est éphémère : les clés ne sont jamais écrites sur le disque du poste, elles restent en mémoire au plus 12 h. Fermer Plumed, redémarrer le poste ou cliquer sur « Déconnecter » oblige donc à scanner de nouveau le QR code. Mémoriser un téléphone imposerait de garder une clé durable sur le poste et sur le téléphone : un téléphone perdu ou volé pourrait alors dicter vers le poste des jours plus tard, sans validation sur l'ordinateur. Le détail technique est dans le [modèle de menace du protocole](https://github.com/PlumedOrg/Plumed/blob/medmain/PhoneMic_server/protocol_details.md#pas-dappairage-durable-choix-délibéré).

**Où trouver le journal ?** Dans Paramètres > Logs (si l'onglet n'est pas masqué par la politique), qui permet aussi de l'exporter.
