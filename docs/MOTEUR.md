# Le moteur, dossier par dossier

Le code ne contient aucune explication. Ce qu'il ne peut pas dire seul est ici : pourquoi c'est écrit ainsi, et ce qu'il ne faut pas casser. Ce que fait l'outil est dans `docs/APPLICATION.md`, ses commandes dans `docs/CONTRAT.md`.

Séparateurs : `// ─── Titre ───…` jusqu'à la colonne 100, seulement quand un fichier a plusieurs sujets.

## Les mots

| Mot | Sens |
|---|---|
| Fiche | Un Content suivi : son dossier, sa page, et l'état qu'on en déduit. |
| Base | La dernière version que le dossier et la page ont eue en commun. Tout changement se compte à partir d'elle. |
| Vue | Les fichiers de la dernière version en ligne, quand ce n'est pas la base. |
| Garde | Ce que `etat.json` retient d'une ouverture à l'autre. |
| Suspens | Un envoi dont on attend l'issue, avec de quoi le finir sans l'application qui l'a commencé. |
| Marque | L'empreinte de la fiche de version écrite dans la page. Avec la date, elle dit de quelle version on parle. |
| Établi | Ce qui n'appartient qu'à celui qui travaille sur le dossier. |
| Voie, lot | Une des cinq files d'attente ; les tâches nées d'un même clic. |
| Frein | La demande d'arrêt d'une tâche, comprise par Steam et par le travail sur le disque. |

## `lib.rs`, `commandes.rs`, `taches.rs`, `annonces.rs`, `comparaison.rs`

- Les commandes bloquent : à appeler hors du fil de l'interface.
- `ouvrir` rend la main tout de suite. Les reprises se font derrière, et toute commande qui touche à un dossier les attend (`attendre_depart`).
- Le dossier des sauvegardes est à côté des données, pas dedans : désinstaller ne doit pas l'effacer.
- `Options::lecture` et l'atelier doivent être réglés de la même façon. Le processus Steam refuse de son côté.
- `Fin` : tant qu'il en reste une, `travaille` est vrai et l'outil ne se ferme pas. Une tâche est finie avant que son lot soit raconté.
- `identite` attend le processus Steam, qui vient peut-être de naître : sinon une version partirait sans nom d'auteur.
- `heure` prend celle de Steam. Celle du PC peut être fausse, et les collègues la comparent à la date de la page.
- Le journal peut être joint à un signalement. Les durées y sont notées sans titre ni chemin.

**Ordre des verrous** : `envoi`, puis `Fiche::travail`, puis `Fiche::recherche`, puis `Fiche::etat`. Jamais `recherche` pendant qu'on tient `etat`. La table des demandes reste tenue jusqu'à l'ajout de la tâche : un double clic n'en fait pas deux, et le fil qui la prend y trouve toujours sa demande.

## `fiche/`

- Une seule opération à la fois lit ou change le dossier : elle tient `travail`. `Etabli::tour` augmente à chaque lecture et à chaque changement fait par l'outil ; une lecture faite avant ne vaut plus rien.
- Steam peut remplacer un GMA à tout moment, sous le même nom. `GmaConnu` retient donc sa taille et sa date. Un GMA plus vieux est gardé aussi : la plupart de ses fichiers n'ont pas changé, et il évite souvent un gros téléchargement.
- `retenir_page` : deux lectures de la page se croisent, et la réponse de la plus ancienne ne remplace pas l'autre. Prendre le numéro (`nouvelle_demande`) juste avant de demander.
- `redire` annonce toujours l'état le plus récent de la ligne, une annonce à la fois. Sinon une image qui arrive pendant le choix des vignettes les effacerait à l'écran.
- `suivre_dossier` : le lien montre un autre dossier. Même contenu, il a seulement changé de place. Sinon c'est peut-être une vieille copie : la base est abandonnée et l'utilisateur tranche.
- `verifier_lien` passe avant toute proposition : un lien vers le mauvais item écraserait un autre Content.
- Les dates ne prouvent rien dans un dépôt Git, qui donne la date du jour à chaque fichier qu'il écrit. Ni quand une base existe mais ne sert plus.
- `numero_en_ligne` : un autre outil peut publier plusieurs fois de suite sans toucher à la fiche. Le numéro avance alors d'au moins un.
- `cochage_auteurs.json` s'écrit avant `cochage.json` : coupé entre les deux, l'outil sait encore ce que l'utilisateur a décoché lui-même.
- Un `base.json` abîmé vaut une absence : le Content sera comparé à nouveau.

## `publier/`, `creer.rs`, `reprise.rs`

- `suspens.json` est écrit juste avant de passer la main à Steam. Sa version, sa fiche et sa liste resservent telles quelles si l'envoi reprend : c'est ainsi qu'on le reconnaît en ligne.
- Steam a dit oui : ne jamais dire ensuite que l'envoi a échoué, même si ce PC n'a pas pu le noter.
- La base est la liste envoyée, pas celle du dossier, qui a pu changer pendant l'envoi.
- Un envoi part d'une base. Elle doit être encore en ligne au moment où `engager` lit la page, sous le même verrou.
- Un fichier décoché garde sa version en ligne. Il faut donc un GMA qui le contient tel quel : n'importe quelle version déjà sur le PC convient.
- Avant le dernier essai, les empreintes sont oubliées et tout est relu : un fichier peut changer sans que sa taille ni sa date bougent.
- Une création tient `envoi` du début à la fin : deux créations du même dossier feraient deux pages. Sa tâche ne commence qu'avec le numéro de la page.
- Une création dont l'issue est inconnue se relit avant d'en faire une autre.
- Un dossier de travail se reconnaît à son nom, qui ne sert qu'une fois : l'outil a pu changer de nom depuis, et ses données de place.

## `verifier.rs`, `recevoir.rs`, `accord.rs`

- Trois dossiers se lisent à la fois. Le coeur répartit déjà chaque lecture sur plusieurs fils : au-delà, les disques ralentissent.
- Un dossier de Contents disparu, un disque débranché par exemple, donne une seule erreur, et ses lignes gardent leur état.
- `ecrire_dossier` est la seule fonction qui change un dossier. Tout ou rien, avec une copie des anciens fichiers.
- La page peut changer pendant qu'on tient `travail` : une vérification n'attend que `etat`. La version en ligne (numéro, date, marque, liste) voyage donc avec la comparaison qui s'en est servie (`Comparee`), et la base ne s'écrit qu'avec elle. Relire l'état au moment d'écrire donnerait aux fichiers d'une version le numéro d'une autre, et l'envoi suivant effacerait le travail d'un collègue. Si la version en ligne a changé, rien n'est écrit : `plus_recent` pour un téléchargement, `choix_depasses` pour un choix.
- « Garder les miens » pour un fichier qui n'est qu'en ligne : il devient une suppression décochée.
- `accord.rs` : entre l'accord et l'action, un fichier a pu changer. Le contrôle se fait dossier tenu, juste avant d'écrire. Un choix vaut pour les deux versions montrées. Quand la boîte a dit qu'un fichier avait été décoché par l'utilisateur, l'accord le retient aussi (`RECOCHE`).

## `liens/`, `reconnaitre/`

Un lien vers le mauvais item écraserait le Content de quelqu'un : au moindre doute, aucun lien. Ordre, du plus sûr au moins sûr : le choix de l'utilisateur, l'ancien outil, le contenu, un titre identique au nom du dossier.

| Seuil | Règle |
|---|---|
| 60 % | Part de chemins communs pour reconnaître un Content, sur le plus grand des deux côtés. |
| 30 % | Part qui fait d'un autre un rival, sur le plus petit des deux côtés. Un Content contenu en entier dans un dossier est un rival, même bien plus petit. |
| 5 fichiers | Au-dessous, des noms communs peuvent être un hasard. |
| 10 fichiers | Au-dessous, une absence de noms communs peut en être un aussi. |
| 10 % | Part du dossier à partir de laquelle ce qui reste peut être un autre Content. |

- Un item dont on ne connaît pas les fichiers peut être le vrai, un jumeau, ou celui des fichiers en trop. Sa taille le dit, du simple au double.
- Si la liste du compte est incomplète, rien ne prouve qu'un titre ou un contenu est seul : les liens s'arrêtent au choix de l'utilisateur et à l'ancien outil.
- Un lien ne prouve pas que le dossier est à jour : seule la comparaison le dit. Elle part seule quand la version en ligne est déjà sur le PC.

## `doublons/`

- `Preuve` : l'autre fichier, tel qu'il était au moment du retrait. Vide pour un fichier de modèle que personne d'autre n'avait.
- `prouver` relit les deux fichiers octet par octet si l'autre est sur ce PC. Un modèle doit être en entier chez un même voisin.
- Un seul Content qui l'a encore suffit. Un seul qu'on ne connaît pas suffit à ne pas savoir.
- La confirmation de l'utilisateur ne vaut que pour ce qu'il a vu. « On ne sait pas », puis « disparu », c'est du neuf : il faut lui redemander.
- `doublons_a_montrer` sert à l'assistant. Ce qu'un autre a vu ne compte pas pour un clic de l'utilisateur, d'où `Montres` à part.

## `lectures.rs`, `images.rs`, `vignettes.rs`, `apercus.rs`

- Le témoin de Windows garde le dossier ouvert : l'Explorateur ne peut pas renommer celui qui le contient. D'où 3 minutes, pas plus. Il est posé avant de lire, pour voir un changement pendant la lecture.
- Seules les adresses d'images que Steam a données sont ouvertes, sans suivre de redirection.
- `VERSION_DU_DESSIN` change quand le dessin d'une vignette change : les anciennes ne servent plus.
- Un aperçu de son est une copie : le lecteur ne doit pas bloquer le fichier de l'utilisateur.
- Un raccourci a pu prendre la place d'un fichier : le vrai chemin est vérifié, et ne sort pas du dossier.

## `demenagement/`, `effacer.rs`, `discord.rs`, `secret.rs`

- `demenager` passe avant toute lecture des données. En cas d'erreur, l'outil ne s'ouvre pas : vide, il ferait croire que tout est perdu.
- Un fichier n'est lié (deux noms, un seul fichier) que s'il ne se réécrit jamais sur place.
- Un antivirus lit ce qui vient d'être écrit, et Windows refuse alors de renommer : les gestes insistent quelques secondes.
- L'adresse du webhook est un secret. Aucune erreur ne la répète, et l'erreur de la bibliothèque, qui la contient, n'est pas gardée.

## `src-tauri`

- `--verifier-le-depart`, `--effacer-les-reglages` et `--retirer-l-assistant` ne valent que seuls, et passent avant tout.
- `--features essai` construit une version d'essai : toujours en mode lecture, avec ou sans l'argument.
- Le greffon « une seule application » doit être le premier : une seconde ouverture s'arrête avant de toucher à quoi que ce soit.
- `choisies.rs` : la page ne peut pas demander n'importe quel fichier. Seuls comptent les chemins rendus par la fenêtre de choix de Windows, qu'elle déclare elle-même au protocole `asset`. Un dossier choisi n'ouvre pas les images qu'il contient. Cette fenêtre retire `\\?\` de ce qu'elle rend à la page, pas de ce qu'elle déclare.
- `fenetre.rs` : si l'interface ne dit rien en 6 secondes, la fenêtre se montre quand même. Cachée pendant un envoi et bloquée sans Steam, elle revient au bout de 2 minutes.
- `windows.rs` : Windows n'affiche les notifications que d'un programme connu. Une clé du registre de l'utilisateur suffit sans installation. En cas d'échec, l'outil marche, sans notification.
- Les mises à jour passent par le chiffrement de Windows (`native-tls`), comme les images et Discord : une seule bibliothèque pour tout le programme.
- Une panique arrête le programme, exprès. `panic = "unwind"` ne sert qu'à `coeur::garde`, autour des décodeurs d'images et de sons.
- `sans_fenetre.rs` : une ligne JSON par geste en entrée, une par événement en sortie. Lancée par `--mcp`, elle n'a pas d'entrée et s'arrête seule.

## Le code `unsafe`

| Où | Pourquoi c'est correct |
|---|---|
| `secret.rs` | Chaque texte finit par zéro et vit jusqu'à la fin de l'appel. Ce que `CredReadW` rend n'est lu que si l'appel réussit, puis libéré. `CREDENTIALW` n'a que des pointeurs et des nombres : zéro y est permis partout. |
| `lectures.rs` | Le témoin est un numéro donné par Windows, utilisable depuis n'importe quel fil, et fermé une seule fois. |
| `vignettes.rs` | La priorité ne change que pour ce fil. En cas de refus, il garde la sienne. |
| `windows.rs` | Les textes finissent par zéro. La clé n'est utilisée que si elle a été créée, puis refermée. Pour les langues, le premier appel donne la taille, le second écrit au plus autant. |

## Essais

- `scenarios`, `attaques`, `doublons` et `hasard` se relancent eux-mêmes comme processus Steam : ils ont leur propre `main`. Chaque fichier déclare ses essais avec `tests! { … }` ; `commun/lanceur.rs` les lance. `cargo test -p moteur --test scenarios -- creation` n'en lance qu'une partie.
- `commun/ensemble.rs` : sous Windows, les enfants d'un essai arrêté s'arrêtent avec lui.
- `HASARD_GRAINES=1..9`, `HASARD_PAS`, `HASARD_BAVARD` et `HASARD_DEBIT` règlent les suites au hasard, `DOUBLONS_GRAINES` celles de l'anti-doublon, `MONDES` celles de `reconnaitre`.
- `cargo run --release -p moteur --example banc -- [dossier] [fichiers par Content]` et `--example premier -- preparer|mesurer <dossier>` mesurent. Sous Linux, en administrateur, chaque mesure « à froid » vide d'abord le cache du disque.
