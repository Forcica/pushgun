# Couche Steam (`crates/steam`)

L'application utilise `AtelierSepare` : le travail se fait dans un processus enfant, seul à se connecter à Steam. `AtelierSteam` est la même chose sans processus séparé. `AtelierSimule` est un faux Workshop sur disque : seule la bibliothèque de Steam y est remplacée, tout le reste du code est le même. Tous s'utilisent en `Arc<dyn Atelier>`.

## Brancher l'application
```rust
fn main() {
    steam::servir();
    let atelier = AtelierSepare::nouveau(dossier_de_travail)?;
    for rendu in atelier.comptes_rendus() {
        traiter(&rendu);
        rendu.effacer();
    }
}
```
`steam::servir()` est la première ligne : il ne revient pas si le programme est l'enfant. Les comptes rendus sont décrits plus bas.

Avec `--demo` : `demo::creer(…)`, puis `AtelierSepare::demonstration(&demo.dossier_atelier, reglages, simulation)`.

## Processus séparé
- **Pourquoi.** Steam marque GMod « en cours » tant que vit un processus qui s'y est connecté. L'application ne le fait jamais.
- **Vie de l'enfant.** C'est le même programme, lancé avec `--steam` (ou `--steam-demo <dossier>`), sans fenêtre de console. Il démarre au premier appel (environ 0,3 s ici, sans Steam réel) et s'arrête après 60 s sans appel (`ReglagesSepares.repos`). `dormir()` l'arrête tout de suite : à appeler après une vérification automatique. Une vérification toutes les minutes laisserait GMod « en cours » en permanence.
- **`etat()` ne le réveille pas.** Quand il dort, l'état vient du registre (`Software\Valve\Steam\ActiveProcess` : `pid`, `ActiveUser`) et du processus `steam.exe`. Steam fermé : les appels échouent sans lancer d'enfant.
- **Ce que cette déduction ne voit pas** : Steam en mode hors ligne ou sans Internet, un compte sans GMod, un Steam figé ou lancé avec d'autres droits. Elle dit alors « connecté », et le premier appel donne la vraie réponse, gardée 30 s. Le nom affiché est celui de la dernière connexion ; après un changement de compte, il manque jusqu'au premier appel.
- **Fin de l'enfant.** Il s'arrête seul si son entrée se ferme ou si l'application disparaît (il surveille son processus). Il finit d'abord un envoi que Steam a déjà. Si Steam ne rend pas la main en 5 s, il s'arrête de force. Sous Windows, un Job Object le tient aussi : voir `docs/APPLICATION.md`.
- **Enfant qui plante ou se fige** (60 s sans signe de vie : il est arrêté) : `steam_indisponible`, avec `incertain` si un envoi était en cours. L'appel suivant lance un enfant neuf, et les fonctions `…_avec_reprises` s'en chargent.
- **Application morte.** L'enfant le voit à la fin de son entrée. Un envoi que Steam a déjà va au bout, sinon rien ne part. `comptes_rendus()` le retrouve au lancement suivant : `EnCours` (attendre : tout nouvel envoi donne `steam_verrou`), `Fini` (même résultat que `publier`), ou `Perdu` (l'enfant est mort aussi : relancer `publier_avec_reprises` avec la même demande et la base d'origine). Le dossier de travail de l'envoi doit exister jusque-là.
- **Messages** : un objet JSON par ligne, numéroté. Plusieurs appels à la fois. Le texte que la bibliothèque de Steam écrirait sur la sortie est ignoré.

## Appels
Bloquants, à faire depuis un fil de travail. Seuls `etat` et `derniere_erreur` sont immédiats.

| Appel | Rend |
|---|---|
| `etat()` | `EtatSteam`, même JSON que `Steam` du contrat, avec `raison`. À relire chaque seconde. |
| `heure()` | L'heure des serveurs de Steam (`GetServerRealTime`), ou `None`. |
| `details(ids)` / `detail(id)` | Une fiche par id, même ordre, par lots de 50 : titre, propriétaire, `maj_le`, taille, visibilité, métadonnées, banni, étiquettes, abonnés, `nature`, adresse de l'image. Jamais tirée du cache de Steam. |
| `mes_items()` | Toutes les pages, métadonnées comprises. |
| `nature(id)` | `content`, `collection`, `autre`, `introuvable`. |
| `avec_enfants(ids)` | Comme `details`, avec `enfants` : les numéros que contient chaque collection. |
| `collection(id)` | `Collection { page, items }` : ses items et ceux des collections qu'elle contient, chacun une fois, 5 000 au plus. `items` est vide si la page n'est pas une collection. |
| `lire_lien(texte)` | Numéro d'un lien `http(s)`, `steam://`, ou d'un numéro seul. Sinon `lien_invalide`. |
| `telecharge_deja(id)` / `presence(&details)` | Présent ou non, chemin, octets à télécharger (un maximum). La seconde évite une demande par item. |
| `telecharger(id, suivi, annulation)` | Chemin du `.gma`, dans le cache de Steam : à lire tout de suite, jamais à modifier. |
| `publier(&Envoi, suivi)` | Un seul essai, non annulable. |
| `creer(&Creation, suivi)` | Crée l'item (étiquettes `Addon` et `Creation.genre`) et envoie la version 1. Le suivi donne le numéro dès que l'item existe (phase `cree`, dans `fait`). |
| `modifier(&Modification)` | Change la page seule : titre, étiquettes, visibilité, image. Un champ absent ne bouge pas. Rend la page relue. Sans réponse : `incertain`, la même demande peut repartir. |
| `droit(id)` | `proprietaire`, `contributeur`, `inconnu`. Ne modifie rien. |
| `adresses(id)` | Page et notes de version, en `steam://` et en `https`. |

À utiliser dans l'application : `publier_avec_reprises`, `creer_avec_reprises`, `telecharger_avec_reprises` (avec `Politique` et un suivi `Etape` : avancement, attente, pause, vérification). `erreur.phrase()` donne le code du contrat : il dépend de `code`, de `cas`, de ce qui était en cours et du doute. La logique s'appuie sur `code`, jamais sur la phrase. `publication.avertissement()` donne `steam_conditions` ou `envoi_croise`.

## Garanties
- **Publier.** `Envoi.maj_le_attendue` et `metadonnees_attendues` sont comparés à la page juste avant l'envoi. Steam date à la seconde : deux versions peuvent porter la même date, pas la même fiche. Différent : `plus_recent`, rien ne part, et `erreur.en_ligne` contient la fiche en ligne.
- **Pendant l'envoi**, l'item est relu toutes les 5 s. Si quelqu'un publie, `recouverte` contient sa version, que la nôtre vient de recouvrir : relire l'item à la fin ne suffit pas à le voir. Il reste une fenêtre de quelques secondes, que Steam ne permet pas de fermer.
- **Après l'envoi**, relecture pendant 20 s au plus : `confirmee` (avec `maj_le` pour la base), `remplacee` (la page montre une version plus récente que `envoye_le`, l'heure de Steam quand il a accepté l'envoi), ou `non_visible` : la page est en retard, relire plus tard, ne pas noter de base.
- **Réponse perdue.** Erreur avec `incertain`. Avant de renvoyer, l'item est relu : nos métadonnées y sont, c'est réussi ; la date n'a pas bougé, on renvoie ; elle a bougé, `plus_recent`. Les métadonnées doivent donc être propres à chaque envoi (`v`, `t`). Garder le dossier de travail tant que `incertain` est vrai.
- **Créer.** Rien ne se supprime en ligne. Après un échec, l'item reste, vide, et `erreur.item_vide` donne son numéro : le remettre dans `Creation.item` pour que l'essai suivant le remplisse. Il n'est utilisé que s'il est à ce compte et sans contenu ; sinon il n'est pas touché et un item neuf est créé. `creer_avec_reprises` le fait entre ses propres essais. Si le numéro s'est perdu, `retrouver_creation` cherche une page vide absente de la liste d'avant ; s'il y en a deux, elle n'en prend aucune. Le compte rendu garde le numéro (`CompteRendu.item`) dès qu'il est connu.
- **Mode lecture.** `ReglagesSepares.lecture` : l'enfant refuse `publier`, `creer` et `modifier` avec `mode_lecture`, avant même d'attendre Steam. Le fil de Steam refuse aussi, si on l'appelle sans passer par là.
- **Télécharger.** La date installée doit être au moins celle en ligne. Steam livre parfois l'ancienne : 3 demandes, puis `steam_indisponible`. Annuler arrête l'attente ; Steam continue de son côté. L'ancien format compressé est décompressé dans le dossier de travail.
- **Connexion.** Un fil dédié. Steam peut démarrer après l'outil, se fermer et revenir. Un appel fait sans Steam échoue tout de suite.
- **Jamais de blocage** : 15 s par ordre, 30 s par lecture, 3 min sans progrès pour un téléchargement, 10 min sans progrès pour un envoi, et 90 min au plus en tout (`Delais`).
- Une réponse inconnue de Steam ne fait pas paniquer l'outil.

## Codes d'erreur
« Essais » : total, premier compris.

| Code | `EResult` | Essais |
|---|---|---|
| `steam_ferme`, `steam_jeu_absent` | aucun | 3, en attendant Steam (30 min au plus) |
| `steam_hors_ligne` | 3, 6, 21, 34 à 36, 48 à 50 | 3, en attendant Steam (30 min au plus) |
| `steam_acces` | 15, 24 | 1 |
| `steam_delai` | 16, ou aucune réponse | 3 |
| `steam_indisponible` | 10, 20, 22, 32, 37, 38, 44, 55, 76, 80, 131 | 3 |
| `steam_limite` | 25, 95 | 1 |
| `steam_verrou` | 33 pendant un envoi | 3 |
| `steam_verrou_jeu` | 33 pendant un téléchargement : le jeu ouvert tient le `.gma`, Steam ne peut pas le remplacer (« File locked » dans son journal) | 3 |
| `steam_frequence` | 84, 87, 96, 108 | 1 |
| `steam_introuvable` | 9, 42, 86 | 1 |
| `steam_compte` | 17, 26, 43, 45, 69, 73, 82, 83, 105, 112, 114, 116, 118, 123 | 1 |
| `steam_conditions` | aucun, c'est un drapeau du résultat | 1 |
| `steam_lecture` | 53, ou 9 si l'item existe toujours | 2 |
| `steam_refus` | 2 et tous les autres, avec le numéro. La raison est lue dans `logs/workshop_log.txt` de Steam ; « Access Denied » devient `steam_acces` | 2 |

Aussi : `disque_plein` (54), `fichier_ouvert`, `fichier_protege`, `trop_gros`, `telechargement_abime`, `plus_recent`, `envoi_croise`, `lien_invalide`, `inattendu`. `image_refusee` (JPG, PNG ou GIF de moins de 1 Mo) et `annule`. Le code montré à l'utilisateur est plus précis : voir `phrase()` et le contrat.

Correspondances vérifiées dans `steamclientpublic.h`. Trois nuances : 17 y désigne un bannissement VAC ; 26, un accès révoqué (cadeaux) ; 25 couvre aussi une image de plus de 1 Mo.

## Questions étudiées
**GMod apparaît-il « en cours » ?** Presque sûrement quand un processus est connecté, et sans doute jusqu'à sa fin : Steam ne voit un jeu arrêté que lorsque son dernier processus a quitté ([FAQ Steamworks.NET](https://steamworks.github.io/faq)). Un développeur signale que cela empêche de lancer le jeu depuis Steam ([forum Unreal](https://forums.unrealengine.com/t/steam-now-playing-activating-in-editor/2654175)). D'où le processus séparé. Le temps des envois et 60 s après, GMod reste donc « en cours ».

**Variables d'environnement.** `SteamAppId`, `SteamGameId` et `SteamOverlayGameId` sont retirées juste après chaque connexion : un programme lancé par l'outil n'en hérite pas.

**GMod ouvert en même temps.** Aucune source officielle ne l'interdit ni ne le garantit. Les fins de téléchargement vont à tous les programmes de l'app 4000 : l'outil vérifie donc toujours la date. Risque non vérifié : Steam pourrait échouer à remplacer un `.gma` que le jeu a ouvert.

**Contributeur : peut-il publier ?** Oui, constaté pour GMod : un contributeur accepté publie avec cet outil. Un compte qui n'est pas contributeur reçoit le résultat 2, pas 15, et seul le journal de Steam dit « Access Denied ». Témoignage de juillet 2020 pour GMod : oui, avec l'outil officiel ([groupe Crowbar](https://steamcommunity.com/groups/CrowbarTool/discussions/1/2573194192023244832/)). D'autres jeux ne le permettent pas. L'API n'a aucune question « ai-je le droit ? » (`isteamugc.h`). Depuis fin 2020, la liste des items d'un compte contient ceux où il est contributeur ([forum Klei](https://forums.kleientertainment.com/forums/topic/124769-uploader-fail-steam-api-change/)), parfois sans détails s'ils sont cachés. C'est ce que lit `droit()`. Sur `inconnu`, prévenir sans bloquer, puis retenir un refus 15. Un envoi des seules métadonnées trancherait en quelques secondes, mais c'est une vraie écriture, qui pourrait changer la date de l'item : non fait. La doc de Valve ne décrit 15 que pour un compte sans le jeu.

**Deux envois à la fois.** Rien trouvé dans la documentation ni les en-têtes. L'outil l'interdit (`steam_verrou`), même si un envoi sans réponse tourne encore dans Steam.

**Lire une collection.** `SetReturnChildren`, puis `m_unNumChildren` et `GetQueryUGCChildren` (`isteamugc.h`). Pour un Content, les mêmes champs donnent ses dépendances, pas un contenu : ils ne sont pas lus. Si Steam annonce des enfants et ne les donne pas, c'est une erreur, jamais une liste vide. Un enfant caché ou retiré revient dans `items` avec `trouve: false`.

**Que garde Steam d'un Content téléchargé sans abonnement ?** Le GMA, dans `steamapps/workshop/content/4000/<id>`, comme un abonnement. L'en-tête du SDK dit seulement qu'il reste dans le cache « un certain temps » ; la documentation ne donne pas de durée. Des joueurs voient ces fichiers rester après avoir quitté le jeu. `MarkDownloadedItemAsUnused` existe dans le SDK et demande à Steam de ne plus le garder, mais rien ne dit quand il efface, ni ce que cela fait à un GMA dont GMod ou un serveur se sert. Effacer le dossier à la main laisserait `appworkshop_4000.acf` faux. **L'outil n'efface donc rien** : il annonce le poids avant de télécharger.

## Écart avec le contrat
`steamworks` 0.13 est utilisé par ses fonctions brutes (`raw-bindings`), pas par `Client` : `Client` panique sur un résultat inconnu ou un `SetItem…` refusé, et tronque les tailles à 32 bits.

## Faux Workshop
`AtelierSimule::ouvrir(dossier, compte, Reglages, Delais)`, puis `pour(autre_compte)`. `programmer(Panne)` place un effet à une étape : résultat au choix, coupure, travail figé ou perdu, réponse perdue, Steam fermé, publication d'un autre. Réglable : débit, délai de lecture, lectures et livraisons en retard.
`demo::creer(dossier, date, reglages, delais, fiche)` : 13 Contents d'un serveur inventé, dans tous les états, dont deux jamais publiés, un sans dossier et un rangé à part, et une collection (`demo::COLLECTION`) avec quatre Contents d'autres personnes : sur ce PC, à télécharger, caché, retiré. `ajouter_collection` en crée d'autres, `ItemSimule.enfants` les remplit. `demo::creer_avec` fait la même chose avec d'autres Contents : les bancs d'essai ont les leurs. `donner_image` change l'image d'un item, `installer` met sa version dans le cache de Steam. `fiche` écrit les métadonnées avec le code de `coeur`. Le dossier doit être vide ou contenir une ancienne démonstration.

## Pourquoi c'est fait ainsi

- **Fonctions brutes.** `SteamAPI_InitFlat` et `GetItemUpdateProgress` sont redéclarées avec un entier en retour : lire dans une énumération Rust une valeur que Steam ajouterait un jour serait un comportement indéfini. Pour la même raison, une structure de Steam se lit champ par champ, sans jamais être vue en entier.
- **Un item illisible** arrête la lecture de sa page : le sauter le ferait passer pour supprimé. Une collection dont la liste manque aussi.
- **Un ordre qui dépasse son délai** n'est plus jamais exécuté, sauf s'il avait commencé : l'erreur est alors `incertain`.
- **Une page neuve** n'est pas surveillée pendant son premier envoi, un changement de page non plus : personne ne peut y être recouvert.
- **Sortie du processus enfant.** Sous Windows, il s'arrête sans passer par la fin normale : une DLL pourrait y rester bloquée, et GMod serait marqué « en cours » pour rien.
- **Une ligne vide avant chaque message** isole le JSON d'un texte que la bibliothèque de Steam aurait écrit sans finir sa ligne.
- **Le veilleur compte des battements**, pas du temps : une mise en veille du PC n'est pas une panne.
- **Compte rendu d'abord, verrou ensuite** : un enfant écrit son résultat, puis rend le verrou. `comptes_rendus` les lit dans cet ordre.
- **`PROTOCOLE`** augmente à chaque changement de forme des messages : l'outil peut être mis à jour sur le disque pendant qu'une ancienne version tourne.
- **Le SteamID d'un compte** est 76561197960265728 plus son numéro, que Steam écrit dans le registre.
- **`k_cchTagListMax`** borne la liste entière des étiquettes, virgules et zéro final compris.
- **Un chemin `\\?\D:\…`** est remis sous la forme `D:\…` : rien ne dit que Steam comprend la première.

## Vérifié, et pas vérifié
Vérifié : une centaine de tests sur le faux Workshop, sous Linux et en programme Windows sous Wine, dont 17 avec un vrai processus enfant (tué, figé, orphelin ; le cas figé sous Linux seulement). Le pilote réel a aussi tourné, sous les deux et à travers l'enfant, contre une bibliothèque factice bâtie sur les en-têtes du SDK ; la lecture du registre, contre un faux `steam.exe`.

Les essais automatiques se passent de Steam : ils ne prouvent rien sur les points suivants. Le diagnostic (lecture seule) répond aux points 1 à 5 :
1. la liste contient-elle les items dont on est contributeur (à lancer aussi par un autre membre) ;
2. la date installée et la taille du `.gma` sont-elles égales à celles en ligne ;
3. GMod « en cours » pendant le travail, puis libéré quand l'enfant s'arrête ;
4. la reconnexion quand Steam se ferme et revient ;
5. les étiquettes que Steam garde pour un nouvel item ;
6. un envoi et une création réels ;
7. une modification de la page seule change-t-elle `maj_le` ? Le moteur accepte les deux cas (la base suit la nouvelle date), et le faux Workshop sait jouer les deux (`page_change_la_date`) ;
8. une fiche d'exactement 5 000 octets : le SDK compte sans doute le zéro final. Viser 4 900 octets dans `coeur` ;
9. la distinction entre `jeu_absent` et `hors_ligne`, déduite du compte actif dans le registre de Steam ;
10. ce que Steam fait d'un envoi quand l'enfant est tué : il l'abandonne ou le termine. L'outil relit l'item dans les deux cas ;
11. une vraie collection : Steam donne-t-il les collections qu'elle contient et ses items cachés, avec leur numéro ? Le diagnostic le montre si on lui donne le lien d'une collection ;
12. le téléchargement sans abonnement d'un Content d'une autre personne, et combien de temps Steam le garde.

Construire le diagnostic : `cargo build -p steam --release --example diagnostic --target x86_64-pc-windows-gnu`, avec `steam_api64.dll` à côté. `diagnostic.exe [--show-names] [lien ou numéro]` écrit `steam-report.txt`, en anglais. Par défaut, le rapport cache le nom d'utilisateur Windows, les comptes Steam, les titres et les numéros de page (`Masque`) ; `--show-names` les laisse.
