---
title: Déploiement en établissement
description: Pour les administrateurs, des réglages communs appliqués à tous les utilisateurs d'un ordinateur, et des fonctionnalités verrouillées.
---

Cette page s'adresse aux services informatiques qui installent Plumed sur plusieurs postes. Un utilisateur seul n'en a pas besoin.

## Réglages prédéfinis

Un administrateur peut fournir des réglages de départ communs à tous les utilisateurs d'un ordinateur : raccourcis, règles de mise en forme, mots du dictionnaire, modifications des listes de l'onglet Corrections, etc.

1. Sur un poste, réglez Plumed comme vous le souhaitez, puis exportez les réglages dans **Paramètres > Import / export** (fichier `.murmure`). Ne cochez que les catégories à imposer.
2. Copiez ce fichier, renommé `preset.murmure`, dans le dossier de la machine :

| Système | Emplacement |
| --- | --- |
| Windows | `C:\ProgramData\Plumed\preset.murmure` |
| macOS | `/Library/Application Support/Plumed/preset.murmure` |
| Linux | `/etc/plumed/preset.murmure` |

Au lancement suivant, Plumed importe ce fichier pour l'utilisateur, en le fusionnant avec ses réglages (les entrées du fichier remplacent les siennes, ses autres entrées restent). Il ne le fait qu'une fois par version du fichier : l'utilisateur peut ensuite modifier ses réglages, et ils ne sont réimportés que si vous modifiez le fichier.

### Le fichier doit appartenir à l'administrateur

Pour qu'un utilisateur ne puisse pas imposer ses réglages aux autres utilisateurs du même ordinateur, Plumed ignore le fichier (et l'écrit dans son journal) si le fichier ou son dossier :

- sous Windows, n'appartient pas au groupe Administrateurs, au compte SYSTEM ou à TrustedInstaller (c'est le cas d'un dossier créé depuis une invite de commandes administrateur, pas d'un dossier créé par un utilisateur), donne à quelqu'un d'autre le droit de le modifier, de le supprimer ou d'en changer les permissions, ou est un lien symbolique ou une jonction. Créez donc `C:\ProgramData\Plumed` depuis une invite administrateur et ne donnez jamais aux utilisateurs de droit d'écriture, de suppression ou de modification des permissions sur ce dossier ni sur ses fichiers (la lecture suffit) ;
- sous macOS et Linux, n'appartient pas à `root`, est modifiable par d'autres que lui, ou est un lien symbolique.

Par exemple, sous Linux :

```sh
sudo install -D -o root -g root -m 644 preset.murmure /etc/plumed/preset.murmure
```

Le fichier ne doit pas dépasser 10 Mo.

### Ce qu'un fichier de réglages ne peut pas faire

Un fichier `.murmure` ne contient aucun réglage réseau : il ne peut ni activer les statistiques d'utilisation, ni PhoneMic, ni l'API locale, ni changer un serveur. Les réglages de l'API de transcription locale ne sont jamais exportés.

## Politique (verrouillages)

Le fichier de réglages prédéfinis fixe des valeurs de départ que chaque utilisateur peut ensuite modifier. Pour **interdire** une fonctionnalité, placez un fichier `policy.json` dans le même dossier (`C:\ProgramData\Plumed\`, `/Library/Application Support/Plumed/` ou `/etc/plumed/`), avec les mêmes règles de propriété que ci-dessus. Plumed le lit à chaque démarrage et l'applique lui-même : un réglage verrouillé est grisé avec la mention « Réglé par l'administrateur », et Plumed refuse de le réactiver, même en modifiant ses fichiers de réglages à la main.

Exemple :

```json
{
  "app_update_channel": "stable",
  "allow_telemetry": false,
  "allow_phone_mic": false,
  "hidden_pages": ["meeting"],
  "hidden_settings_tabs": ["logs"]
}
```

Tous les champs sont facultatifs ; un champ absent ne verrouille rien.

| Champ | Effet |
| --- | --- |
| `app_update_channel` | Impose le canal de mise à jour : `"stable"`, `"beta"` ou `"disabled"` (aucune vérification automatique). |
| `allow_telemetry` | `false` : statistiques d'utilisation désactivées, la question n'est jamais posée et les compteurs locaux sont supprimés. |
| `allow_phone_mic` | `false` : PhoneMic désactivé et retiré des sources (Dicter, Réunion). |
| `allow_local_api` | `false` : API de transcription locale désactivée. |
| `allow_medical_data_updates` | `false` : aucune vérification en ligne des mises à jour des règles médicales. L'installation hors ligne de fichiers de règles reste possible, pour que le service informatique puisse les distribuer, sauf si `rules_folder` est défini. |
| `allow_cli_import` | `false` : la commande `plumed import` reste bloquée. |
| `allow_speechmike` | `false` : les boutons du SpeechMike sont ignorés et leur interrupteur disparaît des paramètres (Windows). |
| `hidden_pages` | Pages masquées parmi `"tutorial"`, `"meeting"` (Réunion) et `"corrections"`. Dicter, les paramètres et « Signaler un bug » restent toujours accessibles. |
| `hidden_settings_tabs` | Onglets des paramètres masqués parmi `"shortcuts"`, `"audio"`, `"online"`, `"model"`, `"overlay"`, `"import-export"`, `"advanced"`, `"about"` et `"logs"`. L'onglet Général reste toujours visible. |
| `health_endpoint` | `true` : l'API de transcription locale, si l'utilisateur l'a activée, répond aussi à `GET /api/health` sans clé, pour un outil de supervision (voir [API locale](/docs/fonctionnalites/api-locale/)). Désactivé par défaut : sans clé, n'importe quelle page web ouverte sur l'ordinateur pourrait sinon s'en servir pour savoir que Plumed y est installé. |
| `phone_mic_relay` | Adresse du relais PhoneMic imposé, par exemple `"https://phonemic.mon-hopital.fr"` (en `https`, ou `http` uniquement sur `localhost`). L'utilisateur ne peut plus le changer et n'a plus à le choisir. Pour interdire PhoneMic, utilisez plutôt `allow_phone_mic`. |
| `update_mirror` | Adresse d'un miroir qui remplace GitHub, Hugging Face et les relais de Plumed pour les modèles, les règles et les mises à jour de l'application, par exemple `"https://plumed.mon-hopital.fr"` ou `"https://serveur.mon-hopital.fr/plumed"`. Il doit servir les mêmes adresses que le relais de Plumed (`/releases/...`, `/models/<dépôt>/<fichier>?revision=...`, `/healthz`). En `https` (une adresse `http` sur `localhost` est acceptée, mais ignorée pour les mises à jour de l'application, qui exigent `https`). Les fichiers restent vérifiés (signatures et empreintes intégrées à Plumed) : un miroir ne peut rien modifier. Les liens de la mise à jour hors ligne et les tests de connexion de « Signaler un bug » pointent alors vers ce miroir. |
| `model_folder` | Chemin complet d'un dossier contenant un modèle de reconnaissance vocale déjà installé, par exemple `"C:\\ProgramData\\Plumed\\modele"` ou `"/opt/plumed/modele"`. Le dossier et ses fichiers doivent appartenir à l'administrateur (mêmes règles que `policy.json`, voir plus haut). Les fichiers portent les noms utilisés par Plumed : `encoder-model.int8.onnx`, `decoder_joint-model.int8.onnx`, `nemo128.onnx`, `vocab.txt` et `config.json`. Le dossier est accepté s'il est identique à un des modèles proposés par Plumed (empreintes SHA-256 vérifiées à chaque démarrage, en quelques secondes). La question du modèle au premier lancement et les téléchargements de modèles disparaissent, et l'utilisateur ne peut plus changer de modèle (les modèles de la page Réunion restent téléchargés). Un dossier refusé laisse Plumed sans modèle, la raison est écrite dans le journal. |
| `allow_non_plumed_models` | `true` : accepte aussi dans `model_folder` un modèle qui n'est pas un des modèles de Plumed (seule la présence des cinq fichiers est vérifiée). Désactivé par défaut. |
| `rules_folder` | Chemin complet d'un dossier contenant les règles médicales et de dictée à installer, par exemple `"C:\\ProgramData\\Plumed\\regles"` ou `"/opt/plumed/regles"`. Placez-y les fichiers publiés sur GitHub dans les versions `medical-data` et/ou `dictation-rules` (le manifeste, sa signature `.minisig` et les fichiers de données, compressés en `.gz` ou non), tels quels, sans sous-dossier. Le dossier et chaque fichier doivent appartenir à l'administrateur (mêmes règles que `policy.json`) ; un fichier qui ne lui appartient pas est ignoré. Seules les règles signées par Plumed sont acceptées, avec les mêmes vérifications qu'une mise à jour en ligne. À chaque démarrage, Plumed les installe si elles sont plus récentes que celles qu'il utilise : des règles intégrées à une version plus récente de Plumed restent donc utilisées. La vérification en ligne des mises à jour des règles est désactivée et l'utilisateur ne peut plus installer de règles hors ligne. |

Une politique ne fait que désactiver, à une exception près (`health_endpoint`, qui ajoute une adresse à une API locale déjà activée) : elle ne peut rien activer d'autre. Elle peut en revanche imposer le serveur auquel se connecte une fonctionnalité autorisée (`phone_mic_relay`, `update_mirror`) le modèle de reconnaissance vocale utilisé (`model_folder`) et les règles installées (`rules_folder`). Les champs de personnalisation (voir plus bas) ne changent que l'apparence. Un fichier illisible (JSON invalide, champ inconnu, plus de 10 Mo, encodage autre que UTF-8) verrouille tout ce qui peut l'être (statistiques, PhoneMic, API locale, mises à jour des règles, import en ligne de commande) jusqu'à ce qu'il soit corrigé ; un fichier qui n'appartient pas à l'administrateur est ignoré. Dans les deux cas, la raison est écrite dans le journal de Plumed.

Chaque utilisateur voit dans Paramètres > Général si Plumed est en **mode institutionnel** (une politique ou des réglages prédéfinis de l'administrateur s'appliquent) ou en **mode personnel**, avec la liste de ce que la politique impose et le dossier de l'administrateur. Un fichier illisible y est signalé (avec le conseil de contacter le service informatique), de même qu'un fichier ignoré parce qu'il n'appartient pas à l'administrateur.

## Personnalisation (branding)

Quatre champs facultatifs de `policy.json` adaptent l'apparence de Plumed à votre établissement. Ils ne verrouillent rien et peuvent s'ajouter aux champs ci-dessus.

```json
{
  "institution_name": "Centre hospitalier de Exemple",
  "icon": "/etc/plumed/logo.png",
  "primary_color": "#1e3a8a",
  "hide_author_mention": false
}
```

| Champ | Effet |
| --- | --- |
| `institution_name` | Nom de l'établissement (80 caractères au plus), affiché en haut de la barre latérale, sous le logo, et dans Paramètres > Général. |
| `icon` | Chemin complet d'une image PNG, JPEG, WebP ou SVG (d'après son extension), par exemple `"C:\\ProgramData\\Plumed\\logo.png"` ou `"/etc/plumed/logo.svg"`, affichée à la place du logo de Plumed en haut de la barre latérale. Le fichier doit appartenir à l'administrateur (mêmes règles que `policy.json`) et ne pas dépasser 1 Mo. Une image refusée (fichier absent, trop gros, qui n'est pas une image du type annoncé) laisse le logo de Plumed et la raison est écrite dans le journal. |
| `primary_color` | Couleur principale au format `#rrggbb`, par exemple `"#1e3a8a"`. Le texte posé sur cette couleur passe en noir ou en blanc, selon ce qui se lit le mieux. |
| `hide_author_mention` | `true` : masque les deux lignes sous le logo qui mentionnent l'auteur de Plumed et le soutien d'InterHop. La page « À propos » et les remerciements restent toujours visibles. |

Un chemin d'image qui n'est pas complet, une extension non prise en charge, une couleur ou un nom invalide rendent le fichier illisible, comme un champ inconnu (voir plus haut).

Une demande, si vous le permettez : gardez si possible la mention de l'auteur. Plumed est gratuit et développé par Olivier Cornelis, interne en psychiatrie, sur son temps libre, sans service marketing ni budget de communication. Ces deux lignes discrètes sont la seule visibilité qu'il a auprès des personnes qui utilisent Plumed chaque jour, et c'est souvent par elles que des collègues découvrent le projet. Si votre établissement a vraiment besoin de les masquer, `hide_author_mention` est là pour ça, et la page « À propos » reste de toute façon accessible.

## Dictaphone Philips SpeechMike (Windows)

Sous Windows, Plumed reconnaît les boutons du Philips SpeechMike Premium Air (SMP3700), sans pilote à installer ni réglage à faire :

- **REC** enregistre une dictée, comme le raccourci de dictée et dans le même mode (maintenir pour parler, ou appuyer une fois pour commencer puis une fois pour finir) ;
- **F1** annule la dictée en cours, sans rien transcrire ;
- **F2** colle de nouveau la dernière transcription.

Le dictaphone peut être branché avant ou après le lancement de Plumed : Plumed le cherche toutes les 5 secondes. Les boutons sont ignorés pendant que vous modifiez un raccourci dans les paramètres.

Si un autre logiciel (Dragon, SpeechExec) utilise déjà ces boutons, désactivez « Boutons du Philips SpeechMike » dans Paramètres > Général. L'administrateur peut aussi les couper pour tout le monde avec `"allow_speechmike": false` dans `policy.json`.

Le SpeechMike doit être dans son mode d'événements par défaut (mode 0). Dragon ou SpeechExec peuvent le changer : si les boutons ne font rien, remettez ce mode avec l'outil de configuration de Philips, puis consultez le journal de Plumed (Paramètres > Logs), qui l'indique.

:::caution
Cette prise en charge, reprise du fork de Murmure du Centre Hospitalier de Vauclaire, n'a pas encore été essayée avec un vrai SpeechMike dans Plumed. Merci de signaler tout problème.
:::
