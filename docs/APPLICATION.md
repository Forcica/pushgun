# L'application (`src-tauri` et `crates/moteur`)

`crates/moteur` contient toute la logique, sans fenêtre : on peut la tester sans écran. `src-tauri` ne fait que la brancher à la fenêtre et à Windows.

## Fichiers

| `crates/moteur/src` | Rôle |
|---|---|
| `lib.rs` | `Moteur` : ses données, les fils de travail, ce qui est permis. Commencer ici. |
| `commandes.rs`, `comparaison.rs`, `annonces.rs` | Les commandes simples du contrat ; les changements et les cases ; Discord. |
| `taches.rs`, `file.rs` | La vie d'une tâche, de la file à la fin de son lot ; l'ordre de passage et les événements (10 par seconde au plus). |
| `fiche/` | Un Content : `en_ligne.rs` ce que Steam en a dit, `etat.rs` l'état qu'on en déduit. |
| `publier/` | `preparer.rs`, `envoyer.rs`, `conclure.rs`, dans cet ordre ; `suspens.rs`, un envoi dont on attend l'issue. |
| `recevoir.rs` | Récupérer, comparer, résoudre un conflit. |
| `demenagement/` | Reprendre les données de l'outil quand il change de nom. |
| `doublons/` | L'anti-doublon : `recherche.rs`, `listes.rs`, `retirer.rs`, et `deux_personnes.rs` pour deux personnes qui retirent le même fichier. |
| `creer.rs` | Créer un Content, et retrouver une création coupée. |
| `verifier.rs` | Relire les dossiers et demander les versions en ligne. |
| `reprise.rs` | Le démarrage : opérations coupées, comptes rendus de Steam, vieilles sauvegardes. |
| `liens/`, `reconnaitre/`, `noms.rs`, `ancien_outil.rs` | Quel dossier va avec quel item. `reconnaitre/` applique les règles, sans disque ni Steam. |
| `images.rs` | L'image de chaque item, gardée sur le PC. |
| `discord.rs`, `secret.rs` | L'annonce, et les adresses des webhooks dans le gestionnaire d'identifiants. |
| `partage.rs`, `plis.rs` | Le webhook d'un Content, et sa copie chiffrée pour les contributeurs. |
| `distants.rs`, `page.rs` | Les Contents du compte sans dossier ici, et « télécharger dans » ; la page Workshop, lue ou changée. |
| `vignettes.rs` | Les petites images des lignes, et le choix des quatre d'un Content. |
| `apercus.rs`, `reglages.rs`, `stockage.rs`, `journal.rs`, `erreurs.rs` | Ce que dit leur nom. |
| `textes.rs` | Les notifications de Windows. |
| `lectures.rs` | Les dossiers lus il y a peu, et l'avancement d'une lecture. |
| `sortie.rs` | Ce que le moteur dit à la fenêtre. Les tests ont leur propre version. |
| `effacer.rs` | Oublier les réglages, à la demande du désinstalleur. |
| `accord.rs` | Agir exactement comme montré : ce qu'un assistant a fait accepter, et rien d'autre. |

Ce que le code ne peut pas dire seul est dans `docs/MOTEUR.md` : les mots, l'ordre des verrous, les seuils, et pourquoi.

| `crates/mcp/src` | Rôle |
|---|---|
| `assistant.rs` | Les droits, les demandes d'accord, les clients connectés. Commencer ici. |
| `actions.rs`, `gestes.rs` | Les outils qui changent quelque chose : ce que la boîte montre, puis ce qui se fait. |
| `lectures.rs`, `vues.rs`, `soucis.rs` | Les outils qui regardent, et leurs réponses en anglais. |
| `outils.rs` | La liste annoncée aux clients. |
| `suivis.rs` | Ce que devient chaque action, pour `wait_for_tasks`. |
| `canal.rs`, `serveur.rs` | Le canal local, et son bout dans l'application. |
| `traducteur.rs`, `ouverture.rs` | `--mcp`, et l'ouverture de l'application. |

| `src-tauri/src` | Rôle |
|---|---|
| `main.rs` | L'arrêt sur panique, puis `steam::servir()` : le même programme sert de processus Steam. |
| `lancement.rs` | Arguments, ouverture du moteur, message si rien ne peut s'ouvrir. |
| `commandes.rs` | Les commandes, toutes hors du fil de la fenêtre. |
| `assistant.rs` | Les commandes et le canal de l'assistant, `--mcp`. |
| `mises_a_jour/` | Chercher une version plus récente, vérifier sa signature, la mettre en place. |
| `relais.rs` | La copie du programme que lancent les assistants. |
| `sans_fenetre.rs` | `--demo --sans-fenetre` : la démonstration pilotée par des lignes JSON, pour les essais. |
| `fenetre.rs`, `place.rs`, `windows.rs`, `interface.js` | Barre des tâches, notifications, fermeture pendant un envoi ; la place gardée. |

## File d'attente

- Un seul envoi Steam à la fois. Pendant ce temps, deux Contents au plus sont préparés d'avance, si le disque a la place.
- Ordre d'un envoi : celui du contrat. La version en ligne est relue avant la préparation, puis juste avant l'envoi, puis après.
- Un échec n'arrête pas les autres. Steam fermé : la file attend et repart seule.
- Une tâche s'annule tant que Steam n'a pas commencé l'envoi.
- Chaque envoi a son dossier, `envois/<x>/`. Il reste sur le disque tant que son résultat n'est pas sûr. Au lancement suivant, l'application relit l'item : si l'envoi est passé, elle le note ; sinon elle le dit et ne renvoie rien seule.
- Steam met parfois du temps à montrer une version. La tâche finit avec `pas_encore_visible`, l'envoi reste en suspens (15 min au plus), et un nouvel envoi de ce Content est refusé (`envoi_en_suspens`). Une page plus ancienne que notre envoi est ignorée.
- Les fiches de version portent l'heure de Steam. Sans réponse : celle du PC, jamais avant le `majLe` de la version en ligne.
- Quand la file est vide : une notification et une annonce Discord pour tout le lot. Une annonce ratée se renvoie avec `renvoyer_annonce`.

## Croisements

**Une vérification et une comparaison du même Content.** Une vérification lit le dossier, attend Steam, puis donne son avis. Si une comparaison passe entre les deux, cet avis est vieux : il remettait « jamais comparé » par-dessus un état juste. Chaque lecture du dossier rend donc les précédentes périmées (`Etabli::tour`), et une réponse de Steam plus ancienne ne remplace pas une plus récente (`Fiche::retenir_page`). Une comparaison redemandée pendant qu'elle travaille recommence avant de finir. Publier pendant un téléchargement du même Content, ou l'inverse, répond `deja_en_cours`.

**Deux personnes publient au même moment.** Steam ne sait pas réserver une page : le dernier envoi arrivé gagne. L'outil relit la page avant l'envoi, puis toutes les 5 s. Un envoi arrivé entre deux lectures passe inaperçu de celui qui le recouvre, et relire après ne montre que sa propre version. Les fichiers recouverts ne sont plus en ligne, mais ils sont encore dans le dossier de leur auteur. C'est son outil qui le voit, à la vérification suivante : l'historique en ligne ne contient pas sa version (`Marque::est_recouverte_par`). Il ne la prend plus pour base, sinon « Télécharger » retirerait ses fichiers de son dossier, et il lui demande de choisir. Non vu : une version recouverte trop ancienne pour être encore dans l'historique.

## Lire les dossiers

Lister 100 000 fichiers prend une demi-minute sur un disque lent. `lectures.rs` garde donc chaque lecture 3 minutes, et la réutilise si Windows affirme que rien n'a bougé dans le dossier ni en dessous (`FindFirstChangeNotificationW`). Un premier lancement ne lit ainsi le disque qu'une fois, au lieu de cinq. Au moindre changement, le dossier est relu. Un disque réseau ou une clé USB est toujours relu : le premier n'annonce pas tout, la seconde ne pourrait plus être retirée. Publier et télécharger relisent toujours. Pendant ces 3 minutes, l'Explorateur peut refuser de renommer le dossier qui contient les Contents.

`proposer_liens` lit les dossiers pendant que Steam répond. Les images du compte attendent la fin de la lecture, sauf celles des Contents suivis. Le journal donne la durée de chaque étape longue, sans titre ni chemin. `cargo run --release -p moteur --example premier` mesure un premier lancement.

## Anti-doublon

Les règles sont dans `docs/DOUBLONS.md`, la recherche dans `coeur::doublons`. Le moteur compare des listes de fichiers. Chacune vient d'un GMA que Steam a sur ce PC, et ne vaut que pour une version : si la page change, le Content repasse dans « à télécharger ». Un Content caché, banni ou abîmé est nommé à part, jamais compté comme comparé. Rien n'est effacé dans le cache de Steam (`docs/API-STEAM.md`).

**Retirer.** L'utilisateur choisit d'après ce qu'il voit. Le moteur garde donc ce que l'écran a lu en dernier (`Fiche::doublons_montres`), relit les deux côtés, et refuse au moindre écart. Le retrait est noté avec sa preuve (`doublons.json`) avant de toucher au dossier : même coupé au milieu, l'envoi suivant sera vérifié.

**Deux personnes retirent le même fichier.** Avant l'envoi, le moteur relit la collection et la page de chaque Content cité comme preuve. Il ne laisse partir un retrait que si un de ces Contents a encore ce fichier, avec le même contenu, et reste dans la collection. Il relit encore après l'envoi. Steam ne sait pas réserver une page : si les deux partent au même instant, aucune vérification d'avant ne le voit, mais le dernier arrivé le voit après, et `remettre_doublons` répare. Une limite : si Steam montre encore l'ancienne page de l'autre à ce moment, personne n'est prévenu.

La file `Voie::Doublons` est à part : une recherche peut télécharger longtemps sans retenir un envoi ni la fermeture de l'outil.

`cargo test -p moteur --test doublons` ; `DOUBLONS_GRAINES=100..200` joue d'autres suites au hasard, à trois personnes.

## Vignettes

Une texture range ses petites tailles au début du fichier. `coeur::vignettes` lit l'en-tête, puis la seule taille qui suffit : quelques Ko, même pour une texture de 20 Mo. Une texture sans petites tailles, un PNG ou un JPG se lit en entier, 64 Mo au plus.

**Choisir les quatre.** Les noms, les dossiers et les poids donnent un ordre, sans rien lire : `candidates`. Puis `choisir` regarde les images, 24 au plus, et s'arrête à quatre bonnes. Le résultat est dans `etat.json`, avec celles qui ne convenaient pas : rien n'est relu tant que ces fichiers ne changent pas. Une texture qui disparaît est seule remplacée.

**Ne gêner personne.** Trois fils lisent ce que l'écran demande, la dernière demande d'abord. Un autre choisit, en dernière priorité pour Windows, disque compris ; il attend la fin des vérifications. Aucun ne prend le droit de travailler sur un dossier (`Fiche::travail`) : une vérification ou un envoi n'attend jamais une image.

`cargo run --release -p moteur --example banc` mesure tout sur 24 Contents et 100 000 fichiers.

## Processus Steam

Un processus enfant parle à Steam, et GMod est marqué « en cours » tant qu'il vit. Il doit donc toujours finir :

- il s'arrête seul quand son entrée se ferme, ou quand l'application disparaît ;
- si Steam ne rend pas la main en 5 s, il s'arrête de force ;
- sous Windows, il est dans un Job Object fermé avec l'application : même figé, il part avec elle.

**Pas pendant un envoi.** Le temps d'un envoi ou d'une création, l'application lève cette dernière règle. Steam a déjà la version : tuer l'enfant laisserait tout le monde sans savoir si elle est en ligne, et la reprise compte sur son compte rendu. Il finit donc l'envoi (90 min au plus), écrit le compte rendu, puis s'arrête seul.

Reste un cas : l'application tuée dans l'instant où Windows crée l'enfant, avant de le réveiller. Il ne démarre jamais, donc GMod n'est pas marqué. Vu seulement sous Wine, où cet instant est long.

## Se mettre à jour

`docs/SORTIE.md` décrit tout, de la clé à l'installeur. Côté moteur, une seule règle : `Moteur::se_retirer` réussit seulement si rien n'est en route, et plus aucune commande qui écrit ne peut commencer ensuite (`maj_en_cours`). Chaque commande qui écrit tient pour cela ce que rend `exiger_ecriture` jusqu'à sa fin.

L'installeur a sa propre vérification, au cas où l'utilisateur le lance lui-même : il regarde les verrous `verrou` et `steam/envoi.verrou` du dossier de données, et n'arrête jamais l'outil de force.

## Mode lecture

L'outil lancé avec `--lecture` : le vrai Steam et les vrais dossiers, sans rien changer. Trois verrous, chacun suffit : les commandes du moteur, le processus Steam avant tout appel, et le fil qui parle à Steam. Le moteur ne crée pas de dossier, n'efface pas de vieille sauvegarde, et ne finit pas une récupération coupée : la ligne le dit, l'ouverture normale la finira. Les liens et les comparaisons sont gardés pour la suite.

## Créer

Rien ne se supprime sur le Workshop. Le numéro de la page est retenu dès que Steam le donne (`pages_vides.json`, et le compte rendu du processus Steam). Si la première version ne part pas, l'essai suivant pour ce dossier remplit la même page, après avoir vérifié qu'elle est à ce compte et vide. Si tout s'arrête avant que le numéro arrive, l'outil cherche une page vide qui n'existait pas avant. S'il en voit deux, il n'en prend aucune.

## Lien douteux

À la première comparaison, si moins d'un chemin sur dix est commun aux deux côtés (10 fichiers au moins de chaque côté), la tâche s'arrête avec `lien_douteux`. Rien ne change, rien ne peut partir. Lier de nouveau le même item confirme le lien.

Un Content déjà lié ne change pas de dossier en silence : `enregistrer_liens` répond `lien_deja_pris` si son dossier est toujours là, dans un des dossiers des réglages, que c'est un Content (`addon.json`, ou un dossier que GMod lit), et que la demande n'en parle pas. « Choisir son dossier » cite toujours l'ancien : ce choix n'est jamais refusé pour cette raison.

Un dossier qui contient d'autres Contents ne peut pas en devenir un : `enregistrer_liens` répond `dossier_commun`. Si un Content y est déjà lié, parce que le dossier était vide au départ, le téléchargement le range dans son propre sous-dossier.

## Discord

Un webhook sert à des Contents choisis, ou à tous ceux qui n'en ont pas d'autre. Un Content n'a qu'un webhook. Les adresses et la clé privée sont dans le gestionnaire d'identifiants (`{"c": clé, "w": {numéro: adresse}}` ; une ancienne valeur, une adresse seule, devient le webhook 1). Le reste est dans `reglages.json`.

**Contributeurs** (`contributeurs: true`). La fiche écrite dans la page Workshop a une partie `w` : qui gère, une empreinte de l'adresse, et une ligne par personne avec sa clé publique et son pli. Le pli est l'adresse, fermée avec la clé publique de cette personne (`crypto_box`, « sealed box » : X25519, XSalsa20, Poly1305). La fiche est publique ; seule la clé privée, restée sur le PC de la personne, ouvre le pli.

1. Un contributeur publie : il ajoute sa clé publique à la fiche.
2. Une personne qui a l'adresse publie : elle ferme un pli pour chaque clé qui n'en a pas.
3. Le contributeur publie de nouveau : il ouvre son pli et annonce lui-même. Le passage de l'historique porte `e` (annoncé).

Avant l'étape 2, l'outil du gérant annonce à sa place, à la vérification suivante, chaque passage sans `e` (`annonces.json` garde la dernière version vue). Une adresse changée vide la liste des personnes : chacune est reconnue de nouveau à sa publication suivante. Case décochée : les plis partent à la publication suivante. Huit personnes au plus par Content.

Limite connue : un contributeur peut lire l'adresse sur son propre PC. Il faut la changer quand on le retire.

## Reconnaître un dossier

`reconnaitre/` compare des listes de chemins, sans lire le contenu des fichiers. Les seuils sont dans `docs/MOTEUR.md`. Au moindre doute : aucun lien. Un test y invente des comptes au hasard (jumeaux, Contents découpés ou réunis, versions absentes du PC) et échoue au premier lien faux ; `MONDES=1000000` en essaie plus. Reste un cas qu'aucune règle ne voit : une copie modifiée du Content d'un ami, rangée ici, alors que le tien a les mêmes fichiers et que le sien n'est pas dans ta liste. Le lien est proposé, puis la comparaison montre chaque différence avant tout envoi.

## Nom de l'outil

Écrit seulement dans `src-tauri/tauri.conf.json` : `productName`, `mainBinaryName` et `identifier`. Textes, notifications, ressources Windows, installeur, canal de l'assistant, dossier de données et sauvegardes en viennent. Les dossiers de travail posés chez l'utilisateur (`.recuperation`, `.sauvegarde.json`) et la fiche écrite dans les pages Workshop ne contiennent aucun nom : les versions publiées sous un ancien nom se lisent sans rien faire.

**Changer de nom** : écrire le nouveau dans `tauri.conf.json`, et ajouter l'ancien en tête d'`ANCIENS_NOMS`, dans `src-tauri/src/anciens_noms.rs`. Ne jamais retirer un nom de cette liste. Un essai échoue si un nom est écrit ailleurs dans le Rust.

**Ce qui se passe chez l'utilisateur.** À la première ouverture sous le nouveau nom, `demenagement/` reprend les données du dernier nom qui a servi, avant que le moteur s'ouvre :

1. L'ancien outil est encore ouvert, ou son processus Steam finit un envoi : une boîte le dit, et le nouveau ne s'ouvre pas.
2. Les sauvegardes, une par une, sous le nouveau nom. Celles qui y sont déjà ne bougent pas.
3. Les données, dans un dossier à côté. Tout est relu et comparé, puis mis en place d'un seul renommage, avec la marque `demenagement.json`.
4. L'adresse Discord, dans le gestionnaire d'identifiants. Si Windows refuse, l'ouverture suivante réessaie.

Une coupure laisse le nouveau dossier absent ou complet : l'ouverture suivante recommence. La marque présente, plus rien ne se copie. Un nouveau dossier déjà utilisé, sans marque, ne change pas. En cas d'échec, l'outil ne s'ouvre pas : vide, il ferait croire que tout est perdu. Au-delà de 2 secondes, une notification de Windows dit que la fenêtre va s'ouvrir.

Ne sont pas copiés : le dossier du navigateur, les aperçus, les vignettes, les verrous. Les gros fichiers qui ne se réécrivent jamais (sauvegardes, images, envois en attente, GMA) sont liés, pas copiés : un second nom pour le même fichier, sans place en plus. Effacer l'ancien dossier ne touche pas au nouveau.

L'ancien dossier, ses sauvegardes et son adresse Discord restent. L'ancien programme aussi, jusqu'à ce que l'utilisateur le désinstalle : les deux ne s'ouvrent jamais en même temps, car le nouveau tient aussi le verrou de l'ancien.

## Fichiers venus d'ailleurs

Une texture, un son ou un modèle peut être abîmé ou piégé. Notre code vérifie chaque taille et chaque position. Les bibliothèques d'images et de sons paniquent parfois : essayé, l'une le fait sur un WAV ADPCM abîmé. Une panique arrête l'outil, exprès : continuer avec des données à moitié changées serait pire. `coeur::garde` fait la seule exception, autour de ces décodeurs, d'où `panic = "unwind"` dans `Cargo.toml`.

## Langues

Les phrases du moteur sont dans `langues/<code>/moteur.json`, embarquées dans le programme : erreurs, note proposée, notifications, annonces Discord, titres des boîtes. `crates/coeur/src/langue.rs` les lit ; l'interface lit les mêmes fichiers. La langue est celle des réglages, sinon celle de Windows, sinon l'anglais.

Ajouter une langue : son dossier, une ligne dans `FICHIERS`, et sa règle de pluriel et de nombres si elle manque. `crates/moteur/tests/langues.rs` vérifie les clés, les variables, un texte par code, et qu'aucune phrase n'est écrite dans le code. Le journal et le champ `technique` restent en anglais, pour les signalements.

## Données

`%LOCALAPPDATA%\<identifier>\`

| Chemin | Contenu |
|---|---|
| `demenagement.json` | Le dossier d'où viennent ces données, après un changement de nom. |
| `reglages.json`, `liens.json`, `pages_vides.json` | Réglages ; dossier et item de chaque Content ; pages créées, encore sans contenu. |
| `contents/<id>/` | `base.json` (dernière version commune), `en_ligne.json`, `cache.json` (empreintes), `cochage.json`, `etat.json`, `doublons.json` (sa collection, et les doublons retirés pas encore publiés). |
| `listes/` | Les fichiers de chaque Content des collections données : chemin, taille, empreinte. Une liste qu'aucune collection ne cite plus est effacée. |
| `envois/`, `steam/`, `apercus/` | Travail en cours. |
| `vignettes/` | Les petites images des textures, 60 Mo au plus. Elles se refont seules. |
| `images/` | L'image des items, une par item, 200 Mo au plus. |
| `journal.txt`, `journal.ancien.txt` | Ce qui a été fait, 5 Mo au plus en tout. Aucun secret. Commande `ouvrir_journal`. |
| `assistant.json` | Le niveau de l'assistant et les Contents cochés. Illisible : retour à « Arrêté ». |
| `assistant/` | La copie que lancent les assistants, ses DLL, et `application.json` : où est la dernière application ouverte. |
| `mise_a_jour.json` | La version qui est en train d'être posée. Lu puis effacé à l'ouverture suivante, qui dit si c'est fait. |
| `fenetre.json`, `verrou` | Place de la fenêtre ; une seule application par dossier. |

Chaque fichier JSON a un numéro de format et s'écrit d'un coup : une coupure laisse l'ancien ou le nouveau, jamais un mélange. Les adresses Discord ne sont dans aucun de ces fichiers : elles sont dans le gestionnaire d'identifiants, sous `<identifier>/webhook-discord`.

Les copies des fichiers remplacés ou supprimés sont à part, dans `%LOCALAPPDATA%\<nom de l'outil> Backups\`, gardées 30 jours par défaut. Le désinstalleur propose d'effacer les réglages : il ne touche ni à ce dossier, ni à un Content que l'utilisateur aurait rangé dans les données. Pour libérer la place, l'effacer à la main.

## Essayer sans Steam

`--demo [dossier]` : faux Workshop, 13 Contents d'un serveur inventé (modèles, textures, sons, une map en deux parties…), et une collection avec des Contents d'autres personnes (numéro 9500000000, déjà proposée ; « Armes » a des doublons des trois genres), tout dans le dossier donné (sinon le dossier temporaire). Rien ne sort du PC ; l'annonce Discord s'écrit dans `dernier-message-discord.txt`. Avec `--premier`, l'application s'ouvre sur le premier lancement. `--lecture` marche aussi avec la démonstration.

## Construire

Une seule commande construit tout dans `sortie/`, l'installeur et le zip portable :

```
bash src-tauri/sortie/construire.sh
```

Sous Windows, avec Rust (`x86_64-pc-windows-msvc`), Node et Git Bash. Depuis Linux, avec la cible Rust `x86_64-pc-windows-gnu`, mingw-w64 et NSIS :

```
CIBLE=x86_64-pc-windows-gnu bash src-tauri/sortie/construire.sh
```

Construire autrement laisse dans le programme les chemins de la machine, et les commandes de Tauri que personne n'appelle (`removeUnusedCommands`).

`steam_api64.dll` doit être à côté du programme. Construit depuis Linux, il lui faut aussi `WebView2Loader.dll`. L'installeur pose les deux, les textes de licence, et WebView2 s'il manque. Le programme n'a pas de certificat Windows : au premier lancement, un avertissement peut s'afficher. Pour publier une version : `docs/SORTIE.md`.

Tests : `cargo test`. Sous Linux, `LD_LIBRARY_PATH` doit contenir le dossier `redistributable_bin/linux64` de `steamworks-sys`. `crates/moteur/tests/scenarios/` joue le moteur entier avec le vrai processus enfant. `cargo run --release -p moteur --example banc` mesure l'ouverture et la vérification.

## Mesures

- Premier lancement, 29 dossiers, 11 000 sous-dossiers, 100 000 fichiers, cache du disque vidé, sous Wine : 13 s avant, 5,9 s après, et cinq fois moins de lectures de dossiers (126 000 contre 25 000). Du clic à la liste : 6,6 s contre 5,1 s. Sur un disque lent, l'écart suit le nombre de lectures.
- 24 Contents, 81 600 fichiers, sous Wine : ouverture 49 ms, liste immédiate, vérification 0,5 à 0,6 s.
- Récupérer 8 500 fichiers (1 Go) : 1,6 à 2,2 s sous Linux, environ 14 s sous Wine. Chaque fichier est écrit sur le disque avant d'être mis en place. Sans cela : 0,5 s et 12 s. Le gain sous Windows est faible et une coupure de courant pourrait laisser un fichier vide : rien n'a changé.
