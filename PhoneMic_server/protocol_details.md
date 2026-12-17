# Protocole PhoneMic de Plumed

Spécification du microphone distant de Plumed : le téléphone (page servie par le relais), le relais (`server/`) et l'application de bureau (`src-tauri/src/remote_mic/`). Le protocole est dérivé de celui de ParakeetWeb mais n'est pas compatible avec lui.

Sources de vérité, à modifier en même temps que ce document :

| Sujet | Rust | JavaScript (téléphone) |
| --- | --- | --- |
| Format filaire (enveloppes, `seq \|\| op \|\| payload`, opcodes) | `protocol/src/lib.rs` | `server/static/wire.js` |
| Cryptographie | `src-tauri/src/remote_mic/crypto.rs` | `server/static/crypto.js` |
| Appairage côté ordinateur (sans E/S) | `src-tauri/src/remote_mic/protocol.rs` | |
| Cycle de vie de la session côté ordinateur | `src-tauri/src/remote_mic/session.rs` | |
| Session côté téléphone | | `server/static/app.js`, `store.js`, `outbox.js` |

Les deux implémentations sont verrouillées par `protocol/test-vectors.json` (tests `cargo test` et `node --test server/static-tests/*.test.mjs`).

Les routes HTTP, les codes de réponse et les limites du relais sont décrits dans le [README](README.md#api-http) et ne sont pas répétés ici.

## 0. Version

Le protocole entier (format filaire, cryptographie, appairage) porte une version, `PROTOCOL_VERSION` dans `protocol/src/lib.rs` (actuellement `6.0.0`), reprise dans `wire.js` et dans `test-vectors.json`, ainsi que l'identifiant de la suite d'échange de clés, `SUITE` (`P384+MLKEM1024`).

- Le relais la sert sur `GET /api/version` : `{"protocol": "6.0.0", "pages": [4]}`, `pages` listant les versions de la page téléphone qu'il sert (voir ci-dessous).
- Avant d'ouvrir le moindre salon, Plumed la compare à la sienne et refuse toute différence (ou un `404`, relais antérieur au versionnage) avec le message : « Le relais utilise le protocole de chiffrement vX.Y.Z et notre version est vA.B.C : impossible de l'utiliser. La rétrocompatibilité du protocole n'est volontairement pas prise en charge, pour réduire la surface d'attaque. »
- Elle fait partie du sel HKDF avec la suite (section 4) : même un pair d'une autre version ou d'une autre suite qui passerait la vérification ne pourrait rien déchiffrer.

Toute modification du protocole doit incrémenter la version et régénérer les vecteurs de test : `node protocol/gen-test-vectors.mjs protocol/test-vectors.json` (le script lit la version et la suite dans `protocol/src/lib.rs` ; il calcule P-384 avec Node `crypto` et ML-KEM-1024 avec la copie de noble que sert la page, si bien que les tests Rust vérifient aws-lc-rs contre elle).

### Version de la page

La page du téléphone a sa propre version, `PAGE_VERSION` (un entier) dans `protocol/src/page.rs`, indépendante du protocole : un changement purement cosmétique de la page n'oblige donc ni à changer de protocole ni à mettre Plumed à jour.

- Le relais sert chaque version de la page sous `/p/<version>/` : la page courante (`server/static/`) et les anciennes archivées dans `server/pages/<version>/`. `/` redirige vers la page courante.
- Chaque Plumed envoie le téléphone vers sa propre version de page (lien du QR code, section 3) et ne vérifie que celle-là.
- Si le relais ne sert pas la version de Plumed : s'il n'en a que de plus récentes, Plumed n'est pas à jour et propose de se mettre à jour (même si la vérification automatique des mises à jour est désactivée) ; sinon c'est le relais qui n'est pas à jour.
- Toute modification de `server/static/` impose d'archiver la page précédente dans `server/pages/<ancienne version>/` et d'incrémenter `PAGE_VERSION` (un test épingle une somme de contrôle de la page avec sa version et échoue sinon). Une même version désigne donc toujours exactement les mêmes octets.
- Le relais ne parle qu'un protocole : un changement de protocole vide `server/pages/` (un test vérifie que chaque page archivée parle le protocole courant).
- Les pages archivées sont gardées indéfiniment (quelques centaines de Kio chacune) : un changement de protocole les retire de toute façon.

## 1. Salons et boîtes de réception

Un salon possède un secret par rôle (`desktop`, `phone`), transmis dans l'en-tête `x-room-secret`, et des boîtes de réception :

- `/api/rooms/{room}/desktop` : la boîte de l'ordinateur. Le téléphone y écrit (secret du téléphone), l'ordinateur la lit (secret de l'ordinateur).
- `/api/rooms/{room}/phone/{tag}` : une boîte par téléphone. `tag` est choisi au hasard par le téléphone (16 octets aléatoires en base64url, 22 caractères ; le relais accepte 16 à 43 caractères `[A-Za-z0-9_-]`). L'ordinateur y écrit, le téléphone la lit.

Règle générale : on lit sa propre boîte avec son propre secret, on écrit dans celle de l'autre avec le secret de l'autre côté. Le QR code ne contient que le secret du téléphone : qui le photographie ne peut ni lire la boîte de l'ordinateur ni fermer le salon.

Une lecture (`GET`) est un long-poll de 25 s qui renvoie tout ce qui est en attente sous forme d'une seule enveloppe, ou `204`.

Deux sortes de salons :

- le **salon d'accueil** (lobby), celui du QR code ;
- un **salon privé** par téléphone appairé, ouvert par l'ordinateur après confirmation.

## 2. Enveloppe

Corps de chaque `POST` et de chaque réponse `200` : des trames bout à bout, chacune `kind(u8) || len(u32 big-endian) || octets`.

- `kind = 0` : texte UTF-8 (JSON, uniquement les messages de poignée de main non authentifiés) ;
- `kind = 1` : binaire (un paquet chiffré).

Une trame fait au plus 256 Kio, un corps au plus 1 Mio. Deux enveloppes concaténées forment une enveloppe valide : le relais met les corps en file tels quels après validation.

Exemple : une trame texte `"hi"` suivie d'une trame binaire `[0xAB]` donne `00 00000002 6869 01 00000001 AB`.

## 3. Lien du QR code

```
https://turn.plumed.fr/p/{version de page}/#{room}.{secret du téléphone}.{clé publique de l'ordinateur}.{secret d'appairage}
```

La clé publique est un point P-384 non compressé (97 octets, préfixe `0x04`, 130 caractères), le secret d'appairage 32 octets aléatoires (43 caractères), tous deux encodés en base64url sans remplissage. Le lien fait environ 245 caractères (QR code version 11, 61 x 61 modules, correction d'erreur M). Le secret d'appairage change en même temps que la clé. Tout est dans le fragment (`#`), donc jamais envoyé au serveur. La page retire le fragment de la barre d'adresse dès qu'elle l'a lu, mais le navigateur l'a déjà enregistré dans son historique (section 10).

## 4. Cryptographie

Suite `P384+MLKEM1024` : échange de clés hybride, ECDH P-384 combiné à ML-KEM-1024 (FIPS 203, résistant à un ordinateur quantique). Les clés restent secrètes tant que l'un des deux tient. Côté ordinateur : `aws-lc-rs` ; côté téléphone : WebCrypto pour P-384 et `@noble/post-quantum` 0.7.1 (copie embarquée, `server/static/noble-ml-kem1024.js`) pour ML-KEM-1024.

- ECDH P-384 : chaque côté génère une paire éphémère ; côté ordinateur, une clé ne sert qu'à une seule poignée de main. `x` = coordonnée x du secret partagé (48 octets).
- ML-KEM-1024 : le téléphone génère une paire éphémère et envoie sa clé d'encapsulation `ek` (1568 octets) dans le `hello` ; l'ordinateur encapsule et renvoie le chiffré `ct` (1568 octets) en clair (message `kem`, section 6). `ss` = secret partagé ML-KEM (32 octets). L'ordinateur refuse une `ek` de mauvaise longueur ou dont un coefficient n'est pas réduit modulo q (contrôle d'entrée de FIPS 203).
- Sel HKDF = UTF-8 `Plumed-RemoteMic-{version}|{suite}`, soit `Plumed-RemoteMic-6.0.0|P384+MLKEM1024`.
- Preuve du `hello` = HKDF-SHA256(sel, IKM = `x || secret d'appairage`, info = `"hello-proof" || clé publique de l'ordinateur (97) || clé publique du téléphone (97) || SHA-256(ek)`, L = 32). Elle prouve la lecture du QR code et engage la clé ML-KEM : le relais ne peut pas la remplacer par la sienne.
- Transcript `T` = SHA-256(`clé publique de l'ordinateur || clé publique du téléphone || ek || ct`).
- Une chaîne de clés par sens (`direction` = `phone-to-desktop` ou `desktop-to-phone`) :
  - `chain_0` = HKDF-SHA256(sel, IKM = `x || ss || secret d'appairage`, info = `direction || T`, L = 32) ;
  - `chain_{n+1}` = HKDF-SHA256(sel vide, IKM = `chain_n`, info = UTF-8 `{sel}|{direction}|chain|{n}`, L = 32) ;
  - `key_n` = HKDF-SHA256(sel vide, IKM = `chain_n`, info = UTF-8 `{sel}|{direction}|{n}`, L = 32), la clé AES-256-GCM de l'époque `n`.

  Une chaîne par sens, liée à toute la poignée de main : un paquet ne peut être ni renvoyé à son expéditeur ni rejoué dans un autre appairage.
- Paquet : `époque(u32 big-endian, 4 octets) || IV(12 octets aléatoires) || AES-256-GCM(clair) || tag(16)`, l'époque en clair étant authentifiée comme donnée associée (AAD) : au moins 41 octets avec un clair vide de payload.

### Renouvellement des clés

Aucun message n'annonce un changement d'époque :

- L'émetteur passe à l'époque suivante au premier paquet qu'il chiffre une fois son époque vieille de 5 minutes (`REKEY_INTERVAL` dans `crypto.rs`, `REKEY_INTERVAL_MS` dans `crypto.js`), d'un seul cran au plus par paquet, même après un long silence. Il oublie alors `chain_n` et `key_n`. Un paquet renvoyé (section 5) garde son chiffré et donc son époque.
- Le numéro de séquence et l'époque croissent donc ensemble. Le récepteur garde l'époque du dernier paquet accepté dans l'ordre ; il refuse toute époque plus ancienne et dérive au plus 144 époques en avance (12 h / 5 min : l'émetteur ne peut pas aller plus loin pendant la durée de vie d'un appairage, section 8). Un paquet qui ne s'authentifie pas, ou qui suit un trou, ne fait pas avancer le récepteur : le paquet manquant, renvoyé sous son ancienne époque, s'ouvre encore. Exemple : `seq` 7 (époque 0) se perd, 8 et 9 partent en époque 1 ; l'ordinateur ouvre 8 sans l'accepter (trou), reçoit 7 renvoyé, l'accepte, puis 8 et 9, et seulement alors refuse l'époque 0.
- Effet : une chaîne ou une clé lue plus tard (mémoire de l'ordinateur, IndexedDB du téléphone) ne déchiffre que l'époque en cours et les suivantes, jamais les précédentes. Une époque dure au moins 5 minutes, davantage si rien n'est envoyé.
- Le téléphone conserve dans IndexedDB la chaîne courante de chaque sens (une `CryptoKey` HKDF non extractible), son époque, et pour l'envoi l'instant où elle a commencé. Il enregistre la nouvelle chaîne d'envoi avant que le premier paquet de cette époque ne parte : après un rechargement, il reprend à l'époque enregistrée (jamais à une époque que l'ordinateur a déjà quittée) et le délai de 5 minutes continue de courir. Les paquets non acquittés au moment du rechargement sont perdus (la file de renvoi est en mémoire) ; le START suivant saute le trou (section 5).

Le secret d'appairage ne passe jamais par le relais (il est dans le fragment). Sans lui, le relais ne peut ni se faire passer pour un téléphone (preuve invalide) ni s'interposer entre les deux (clés impossibles à dériver) : aucun code n'a besoin d'être comparé à l'écran. ML-KEM protège en plus le trafic enregistré aujourd'hui contre un futur ordinateur quantique capable de casser P-384, à condition que le secret d'appairage (dans le QR code) n'ait pas fuité.

## 5. Clair d'un paquet chiffré

```
seq(u64 big-endian) || op(u8) || payload
```

Chaque côté numérote ses paquets à partir de 1. Le récepteur ignore tout `seq` inférieur ou égal au dernier reçu (rejeu, réordonnancement).

### Acquittement et renvoi (téléphone -> ordinateur)

Le téléphone renvoie ses POST jusqu'à obtenir un `204`, mais un paquet peut encore se perdre entre le relais et l'ordinateur (réponse de long-poll coupée en route) ou être retenu par un relais malveillant. D'où :

- L'ordinateur n'accepte que des paquets contigus (`seq == dernier + 1`). Un paquet qui suit un trou est ignoré : un enregistrement n'est donc jamais transcrit amputé (un « pas » manquant inverse le sens d'une phrase).
- Il envoie ACK(dernier `seq` reçu dans l'ordre) tous les 16 paquets, à chaque END, et au premier paquet ignoré pour un trou.
- Le téléphone garde chaque paquet envoyé jusqu'à son acquittement. Si le plus ancien n'est pas acquitté au bout de 4 s (et que sa propre file d'envoi est vide), il renvoie tous ceux qui restent, dans l'ordre. Au-delà de 8 Mio en attente (environ 4 minutes d'audio en PCM, plus de 30 minutes en Opus), il les abandonne.
- Seul un START peut sauter un trou : il abandonne l'enregistrement inachevé. Le téléphone peut ainsi toujours repartir, y compris après un rechargement qui fait sauter sa numérotation (ci-dessous).

Le téléphone conserve sa session dans IndexedDB ; il y enregistre une borne `seq` en avance de 2^20 sur le dernier numéro envoyé, pour qu'après un rechargement il ne réutilise jamais un numéro déjà émis.

### Opcodes

| op | Sens | Payload | Signification |
| --- | --- | --- | --- |
| `0x01` START | téléphone -> ordinateur | `sample_rate(u32 BE)`, 8000 à 96000, puis `codec(u8)` facultatif (voir « Codecs audio ») | Début d'un enregistrement. Un START sans END préalable abandonne l'enregistrement précédent |
| `0x02` AUDIO | téléphone -> ordinateur | PCM mono s16le, ou paquets Opus selon le codec du START | Audio de l'enregistrement en cours |
| `0x03` END | téléphone -> ordinateur | vide | Enregistrement terminé : à transcrire |
| `0x04` CANCEL | téléphone -> ordinateur | vide | Abandonner l'enregistrement en cours |
| `0x10` BOUND | ordinateur -> téléphone | `{room}.{secret du téléphone}` (ASCII) | Appairage confirmé ; désigne le salon privé où le téléphone doit se déplacer |
| `0x11` RECEIVED | ordinateur -> téléphone | vide | Enregistrement reçu, en cours de transcription |
| `0x12` DENIED | ordinateur -> téléphone | vide | Appairage refusé (ou laissé expirer) |
| `0x13` REPLACED | ordinateur -> téléphone | vide | Un autre téléphone a été appairé à la place |
| `0x14` ACK | ordinateur -> téléphone | `seq(u64 BE)` | Dernier paquet du téléphone reçu sans trou avant lui (voir ci-dessus) |

### Codecs audio

Le dernier octet du START donne le codec de l'enregistrement : `0` PCM mono s16le (aussi lorsque l'octet est absent, comme avec les pages antérieures à Opus), `1` Opus. Le relais ne voit pas ce choix, il est chiffré.

- Opus : la page encode avec WebCodecs (`AudioEncoder`, environ 32 kbit/s, trames de 20 ms) au débit du START, qui doit être 8000, 12000, 16000, 24000 ou 48000 Hz. Chaque AUDIO contient une suite de `len(u16 BE) || paquet Opus`, au plus 100 ms et 1200 octets. L'ordinateur décode au fil de l'eau vers le même tampon PCM que pour le PCM brut.
- PCM : utilisé quand le navigateur n'a pas WebCodecs ou refuse cette configuration (`AudioEncoder.isConfigSupported`), ou pour les débits non pris en charge par Opus. Après une erreur de l'encodeur, l'enregistrement en cours est annulé (CANCEL) et les suivants partent en PCM.
- Le téléphone n'envoie END qu'après avoir vidé l'encodeur (`flush`), et un nouvel enregistrement ne commence qu'une fois le précédent entièrement envoyé.
- Ce n'est pas un changement de `PROTOCOL_VERSION` : le relais ignore le contenu des paquets, et seule la page de la version que l'application désigne (`PAGE_VERSION`) envoie l'octet de codec, donc une application ne reçoit jamais un codec qu'elle ne connaît pas.
- Statistiques : le relais devine le codec de chaque salon d'après la taille des paquets (un paquet de 1500 octets ou plus signifie PCM) et journalise une fois par jour le nombre de salons de chaque type, pour savoir un jour si le PCM peut être abandonné (`server/src/codec_stats.rs`). Le téléphone n'annonce pas son codec en clair : si le PCM devenait rare, cela permettrait de repérer ses utilisateurs.

## 6. Messages texte (non chiffrés)

Seuls trois messages circulent en clair, avant qu'une clé existe :

- téléphone -> ordinateur, dans la boîte de l'ordinateur du salon d'accueil :

  ```json
  {"type": "hello", "key": "<clé publique du téléphone>", "to": "<clé publique de l'ordinateur>", "inbox": "<tag>", "proof": "<preuve>", "ek": "<clé ML-KEM du téléphone>"}
  ```

  Les clés sont ici en base64 standard (P-384 : 97 octets, préfixe `0x04`, 132 caractères ; `ek` : 1568 octets, 2092 caractères), longueurs vérifiées avant décodage ; le `hello` fait environ 2,5 Ko (l'ordinateur ignore tout texte de plus de 4096 octets). `to` indique quel QR code le téléphone a scanné. `proof` est la preuve de la section 4 (32 octets, base64url) : l'ordinateur la compare en temps constant et ignore en silence un `hello` dont la preuve est fausse (la clé du QR code est tout de même consommée). Un `hello` sans `ek` valide est ignoré sans consommer la clé.
- ordinateur -> téléphone :

  ```json
  {"type": "stale", "to": "<clé publique du téléphone>"}
  ```

  L'ordinateur n'a pas (ou plus) la clé privée correspondant à `to` : le QR code scanné est périmé. Seul le détenteur du secret de l'ordinateur peut écrire dans une boîte de téléphone, un tiers ne peut donc pas forger ce message.
- ordinateur -> téléphone, juste avant le BOUND (et avant chacun de ses renvois) ou le DENIED :

  ```json
  {"type": "kem", "to": "<clé publique du téléphone>", "ct": "<chiffré ML-KEM>"}
  ```

  `ct` en base64 standard (1568 octets, 2092 caractères, longueur vérifiée avant décodage). Le téléphone en dérive les clés (section 4) puis oublie sa clé privée ML-KEM une fois le BOUND reçu. Il ne recalcule les clés que pour un `ct` différent du précédent. Un `ct` forgé (par le relais) ne fait qu'empêcher le BOUND de s'ouvrir : déni de service, que le relais peut de toute façon obtenir en retenant les messages. REPLACED n'en a pas besoin (le téléphone remplacé a déjà ses clés).

## 7. Déroulement

1. L'ordinateur crée le salon d'accueil (`POST /api/rooms`), génère une paire de clés et affiche le QR code.
2. Le téléphone ouvre le lien, génère ses paires de clés (P-384 et ML-KEM-1024) et son `tag`, envoie `hello` avec sa preuve et sa clé ML-KEM, puis lit sa boîte `/phone/{tag}`. Il invite à confirmer sur l'ordinateur.
3. L'ordinateur reçoit le `hello`, vérifie la preuve et encapsule vers la clé ML-KEM : le téléphone devient **candidat** (60 s pour confirmer). La clé du QR code étant consommée, une nouvelle paire est générée et le QR code change ; un `hello` adressé à l'ancienne clé reçoit `stale`.
4. L'utilisateur confirme sur l'ordinateur (un clic : chaque nouveau téléphone doit être accepté). L'ordinateur ouvre un salon privé et envoie, dans la boîte du téléphone du salon d'accueil, le message `kem` puis un BOUND chiffré qui le désigne (les deux renvoyés toutes les 2 s, 5 fois, au cas où un vieil onglet lisant la même boîte avalerait le premier). En cas de refus ou d'expiration : `kem` puis DENIED.
5. Le téléphone se déplace dans le salon privé, où il écrit dans `/desktop` et lit `/phone/{tag}` avec le secret reçu. L'ordinateur remplace alors le salon d'accueil : la photo d'un ancien QR code n'ouvre plus rien, et quiconque l'a photographié ne peut au plus qu'encombrer le salon d'accueil (8 boîtes de téléphone), jamais le téléphone appairé.
6. Chaque enregistrement : START, AUDIO..., END (ou CANCEL). L'ordinateur acquitte (ACK), répond RECEIVED puis transcrit et colle le texte.
7. Le QR code reste affiché : un nouveau téléphone qui le scanne et que l'utilisateur confirme remplace l'actuel, qui reçoit REPLACED.

## 8. Durées de vie

| Élément | Durée |
| --- | --- |
| Candidat non confirmé | 60 s |
| Appairage (ordinateur) et session enregistrée (téléphone) | 12 h |
| Salon sans polling (relais) | 10 min |
| Salon, quoi qu'il arrive (relais) | 24 h |

Si le relais supprime un salon (redémarrage, limite de 24 h), l'ordinateur ouvre un nouveau salon d'accueil, ou le téléphone doit scanner à nouveau. La session est supprimée côté téléphone à toute erreur définitive (salon fermé, `stale`, DENIED, REPLACED) et au scan d'un nouveau QR code.

## 9. Côté ordinateur : protections

- Au plus 4 enregistrements en attente de transcription ; au-delà, ils sont abandonnés.
- Un enregistrement encore en file après 30 s est abandonné.
- Une transcription prête plus de 20 s après la réception de END n'est pas collée (l'utilisateur est probablement passé à une autre fenêtre) : l'interface signale seulement qu'une transcription a été écartée.
- Un enregistrement est limité à 20 minutes d'audio.

## 10. Modèle de menace

Le relais ne voit que des octets opaques et des identifiants aléatoires ; il garde tout en RAM et ne journalise ni IP ni identifiant de salon. Grâce au secret d'appairage, le chiffrement tient face à l'opérateur du relais et au réseau sans comparaison de code, tant que la page du téléphone est honnête : c'est le même serveur qui sert la page et son code cryptographique, un relais compromis pourrait donc servir une page modifiée.

### Le lien du QR code reste dans l'historique du navigateur

Quand l'appareil photo ouvre le lien, le navigateur enregistre l'URL complète, fragment compris, avant d'exécuter le moindre script de la page : Chromium l'écrit dans son historique (`History`), ses sessions (`Sessions`) et son cache d'icônes (`Favicons`). Le `history.replaceState` de la page (`server/static/app.js`) ne nettoie que la barre d'adresse et l'entrée courante, pas ces copies. Quelqu'un qui lit plus tard l'historique du téléphone (accès physique, sauvegarde, synchronisation du compte du navigateur) y retrouve donc le secret du salon, la clé publique de l'ordinateur et le secret d'appairage.

L'impact reste faible. La clé de l'ordinateur ne sert qu'à une seule poignée de main et le secret d'appairage change avec elle (section 3) : un lien relu après coup ne permet plus de s'appairer. Il ne permet pas non plus de déchiffrer un enregistrement passé, car les clés de session dérivent aussi des secrets ECDH et ML-KEM éphémères (section 4), qui ne quittent jamais la mémoire des deux appareils. Tant que le QR code est encore affiché, le lien vaut le QR code lui-même, avec la même protection : l'utilisateur doit accepter chaque nouveau téléphone sur l'ordinateur (section 7).

### Pas d'appairage durable (choix délibéré)

L'appairage est volontairement éphémère : il n'existe pas d'option « se souvenir de ce téléphone ». Côté ordinateur, les clés de session ne vivent qu'en mémoire vive et ne sont jamais écrites sur le disque. Fermer ou redémarrer Plumed, cliquer sur « Déconnecter », choisir la source Microphone, laisser le relais supprimer le salon (section 8) ou atteindre les 12 h de l'appairage oblige donc à scanner à nouveau le QR code. Côté téléphone, la session enregistrée (section 8) ne sert qu'à survivre à un rechargement de la page et expire avec l'appairage.

Un appairage durable obligerait à garder une clé à long terme sur le disque des deux appareils. Ce serait une exception à la règle de Plumed de ne rien conserver. Ce serait aussi un risque : un téléphone volé et déverrouillé pourrait alors dicter vers le poste des jours plus tard, sans aucun clic sur l'ordinateur. Pour un usage ponctuel (quelques dictées par jour ou par semaine), il faut donc scanner à nouveau le QR code à chaque fois : c'est le prix accepté de cette confidentialité par défaut.

### Vérification de la page servie

Pour limiter ce risque, Plumed embarque à la compilation une copie exacte des fichiers de la page (`protocol/src/page.rs`, la même table que celle que sert le relais). Une seule fois par session, entre 2 et 9 s (au hasard) après l'affichage du QR code, Plumed télécharge chaque fichier de la page comme le ferait un téléphone (nouvelle connexion, User-Agent et en-têtes d'un navigateur mobile, sans secret de salon) et le compare octet par octet à sa copie. À la moindre différence qu'un téléphone exécuterait comme la page, la fenêtre de PhoneMic affiche un avertissement (relais peut-être compromis, ou proxy du réseau de l'ordinateur) et la session continue : un proxy filtrant du réseau de l'ordinateur modifie les pages aussi sûrement qu'un relais, et l'arrêt rendait PhoneMic inutilisable derrière lui alors qu'un téléphone en données mobiles ne le traverse jamais. C'est à l'utilisateur de ne pas s'en servir si son réseau n'explique pas la différence. Une réponse qu'aucun téléphone n'exécuterait (un script renvoyé avec un statut d'erreur ou un type autre que JavaScript, puisque tous les scripts de la page sont des modules ; une feuille de style d'un type autre que `text/css` ; la page HTML d'un type ni HTML, ni XML, ni absent) ne peut pas modifier la page d'un téléphone : elle est seulement journalisée comme non vérifiée. C'est typiquement la page de blocage d'un proxy filtrant du réseau de l'ordinateur, qui ne doit pas passer pour un relais compromis. La vérification n'est jamais périodique : elle coûte au relais un chargement de page par session.

Puisqu'une même version de page désigne toujours les mêmes octets (section 0), une différence ne peut pas venir d'un relais simplement plus récent : un relais qui n'a pas la page de Plumed le dit dans `/api/version`, avant toute vérification. Une page différente sous la même version signale donc un relais peut-être compromis, ou un proxy du réseau de l'ordinateur qui modifie les pages (l'avertissement le dit).

Limites honnêtes : cette vérification décourage une modification de masse de la page (un relais qui la modifierait pour tout le monde serait détecté par chaque Plumed), mais pas une attaque ciblée. Un relais malveillant peut distinguer la requête de Plumed de celle d'un vrai téléphone : empreinte TLS de `reqwest` (ou de WinHTTP sous Windows, derrière un proxy qui demande une identification) différente de celle d'un navigateur, adresse IP de l'ordinateur déjà vue lors de la création du salon, absence des requêtes annexes d'un navigateur. Il pourrait alors servir la page honnête à Plumed et une page modifiée au téléphone.

### Héberger son propre relais

La vraie garantie reste donc la confiance dans le relais. Chacun est libre d'utiliser son propre relais : le code est public, le serveur tient dans un seul binaire (ou une image Docker) sans base de données ni stockage disque, et l'adresse se change dans les réglages de PhoneMic. Il peut tourner sur le serveur d'un établissement, derrière son pare-feu, ou sur une machine aussi sécurisée que nécessaire (serveur durci, hébergement certifié HDS, réseau interne uniquement accessible en VPN). Seule contrainte : le relais doit être joignable en `https://` par le téléphone, car un navigateur n'autorise ni le micro ni WebCrypto hors contexte sécurisé ; Plumed refuse d'ailleurs toute adresse `http://` autre que `localhost`.
