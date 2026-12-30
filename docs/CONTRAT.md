# Contrat commun

Outil de bureau Windows. Il publie et synchronise des Contents Garry's Mod (packs d'assets sur le Steam Workshop, app 4000), pour une personne seule ou à plusieurs.
« Télécharger » à l'écran, c'est `recuperer` ici.
Principe : comme GitHub Desktop, mais par fichier entier. Deux actions : **Récupérer** (Workshop vers dossier) et **Publier** (dossier vers Workshop).

## Règles de sécurité (plus importantes que tout le reste)
1. Ne jamais publier si la version en ligne n'est pas la base locale.
2. Ne jamais remplacer ni supprimer un fichier local sans en garder une copie dans les sauvegardes.
3. Une panne au milieu d'une récupération ne laisse jamais un dossier à moitié à jour : reprise ou retour arrière au lancement suivant.
4. Un fichier hors GMA (.psd, notes…) n'est jamais publié, jamais supprimé.
5. Une action destructrice demande un clic explicite.
6. Une erreur dit : ce qui s'est passé, sur quel fichier, quoi faire.

## Modules
- `crates/coeur` : Rust pur. Pas de Steam, pas de Tauri.
- `crates/steam` : trait `Atelier`, version réelle (steamworks 0.13) et version simulée.
- `crates/moteur` : réglages, liens, file d'attente, images, Discord. Sans fenêtre.
- `src-tauri` : la fenêtre, les commandes, les événements.
- `ui` : Svelte 5 + Vite + TypeScript. Polices embarquées, aucune ressource en ligne.

Noms du domaine en français, sans accent dans les identifiants. Aucun commentaire, sauf des séparateurs de catégories : `// ─── Titre ───…` jusqu'à la colonne 100.
Aucun code ne vient de gmpublisher.

## Format GMA (version 3)
`GMAD` | u8 3 | u64 0 | u64 date unix | u8 0 | titre\0 | description JSON\0 | auteur\0 | i32 1 |
par fichier : u32 numero (dès 1) | chemin\0 | i64 taille | u32 crc32 | puis u32 0 | contenus à la suite, même ordre | u32 crc32 de tout ce qui précède.
Petit-boutiste. Chemins en minuscules, avec `/`. Description : `{"description":"","type":"map","tags":[]}` ; `type` est l'étiquette du Content (point 5).
Des GMA existants ont un crc final faux : à la lecture, ne pas échouer pour cela. Vérifier les crc par fichier.

## Types partagés (JSON, camelCase)
```ts
type Id = string                       // numéro Workshop, en texte (u64)
type Cote = 'dossier' | 'workshop'
type Genre = 'ajoute' | 'modifie' | 'supprime'

interface Steam { connecte: boolean; nom: string | null; steamId: string | null; raison: 'ferme' | 'hors_ligne' | 'jeu_absent' | null }

interface Content {
  id: Id
  nom: string                          // titre en ligne ; sans titre, nom du dossier
  titreWorkshop: string                // titre en ligne, peut être vide
  dossier: string | null               // chemin entier ; null si etat vaut 'distant'
  image: string | null                 // adresse à mettre dans <img> ; null = pas (encore) d'image (point 24)
  dossierNom: string | null            // le dernier nom de `dossier` ; null sans dossier
  modifieIci: number | null            // unix secondes : le fichier suivi changé en dernier dans le dossier
  vignettes: string[]                  // quatre textures du dossier au plus, pour la commande `vignettes` (point 42)
  etat: 'inconnu' | 'verification' | 'a_jour' | 'a_publier' | 'a_recuperer' | 'recuperer_puis_publier' | 'conflit' | 'a_trancher' | 'dossier_vide' | 'dossier_absent' | 'erreur' | 'distant'   // 'distant' : à ce compte, sans dossier sur ce PC (point 28)
  aPublier: number                     // fichiers changés dans le dossier, sans les décochés
  decoches: number                     // changements que l'utilisateur garde chez lui
  aRecuperer: number | null            // fichiers changés en ligne ; null = plus récent, nombre inconnu
  conflits: number | null              // null = inconnu tant que la version en ligne n'est pas téléchargée ; nombre de différences si a_trancher. Un groupe compte pour 1
  conseil: 'mien' | 'leur' | null      // si a_trancher : le côté à garder pour tous les choix à la fois (point 39)
  raisonConseil: 'plus_recents' | 'plus_anciens' | 'seulement_en_ligne' | 'melange' | 'dates_douteuses' | null
  aTelecharger: number | null          // octets ; 0 si la version en ligne est déjà sur ce PC
  baseVersion: number | null; versionEnLigne: number | null
  auteur: string | null; date: number | null   // dernière version en ligne, unix secondes
  horsOutil: boolean                   // dernière version publiée avec un autre outil
  taille: number; fichiers: number     // du dossier ; 'distant' : taille en ligne, 0 fichier. À comparer à Demarrage.limite
  peutPublier: boolean; erreur: Erreur | null
}

type TypeAsset = 'texture' | 'materiau' | 'modele' | 'son' | 'map' | 'particules' | 'police' | 'autre'

interface Changement { chemin: string; type: TypeAsset; genre: Genre; taille: number; tailleAvant: number | null; coche: boolean; conflit: boolean
  conseil: 'mien' | 'leur' | null      // le côté à garder pour ce choix, d'après les dates (point 39)
  exclu: boolean                       // exclu par la liste ignore d'addon.json : à retirer de la page, peut-être toujours dans le dossier
  date: number | null                  // date du fichier dans le dossier, unix secondes
  empreinte: string                    // change dès que l'un des deux contenus change
  groupe: string | null }              // fichiers d'un même modèle : chemin sans .mdl .vvd .phy .ani .dx90.vtx .dx80.vtx .sw.vtx
interface Changements {
  id: Id
  dossier: Changement[]                // ce que Publier enverrait
  workshop: Changement[] | null        // ce que Récupérer apporterait ; null = pas encore téléchargé
  noteProposee: string
}

interface Rapport {
  id: Id
  interdits: { chemin: string; taille: number }[]        // exclus d'office, signalés
  inutiles: { chemin: string; taille: number }[]         // .dx80.vtx : lus seulement si un joueur force DirectX 8
  doublons: { chemin: string; autreId: Id; autreNom: string; identique: boolean }[]
  horsListe: string[]                                    // en ligne, mais refusés par GMod : la prochaine version les retire
  taille: number; tailleSansInutiles: number; limite: number   // 4 Go
}

interface CollectionLue { item: Id; titre: string; contents: number }   // contents : tous les Contents de la collection, le mien et les illisibles compris
interface Doublon {                    // un de mes fichiers (point 35)
  chemin: string; type: TypeAsset; taille: number; groupe: string | null
  genre: 'identique' | 'different' | 'copie'
  enLigne: boolean                     // déjà dans la version en ligne de mon Content
  ailleurs: { item: Id; titre: string; chemin: string; taille: number }[]   // vide : fichier d'un modèle qui n'existe que chez moi
}
interface Doublons {
  id: Id
  collection: CollectionLue | null     // null : aucune collection donnée pour ce Content
  proposee: CollectionLue | null       // sans collection : la dernière donnée pour un autre Content, à proposer
  compares: number                     // Contents comparés : sans le mien, sans les illisibles ni ceux à télécharger
  aTelecharger: { item: Id; titre: string; taille: number }[]
  illisibles: { item: Id; titre: string | null }[]
  verifieLe: number | null             // unix secondes
  liste: Doublon[]                     // identiques, puis différents, puis copies ; par chemin
}

interface DemandeEnvoi {
  id: Id; chemins: string[] | null; exclure: string[]; note: string; discord: boolean
  retraitsConfirmes: boolean           // false d'habitude (point 36)
}

type Phase = 'attente' | 'controle' | 'verification' | 'gma' | 'steam' | 'telechargement' | 'application' | 'discord' | 'fini' | 'bloque' | 'echec' | 'annule'
interface Tache {
  cle: number; id: Id; sens: 'publier' | 'recuperer' | 'comparer' | 'doublons'; prete: boolean; phase: Phase
  fait: number; total: number          // octets de la phase
  annulable: boolean                   // faux dès que Steam a commencé un envoi
  version: number | null; envoyes: number | null; dureeMs: number | null; essai: number
  erreur: Erreur | null
}

interface Version { version: number; auteur: string; date: number; note: string; ajoutes: number; modifies: number; supprimes: number; enLigne: boolean; base: boolean; horsOutil: boolean }

interface Erreur {                     // aucune phrase : voir « Erreurs » plus bas
  code: string
  valeurs: Record<string, string | number>
  technique: string | null             // en anglais, pour un signalement ; à montrer à part, copiable
  chemin: string | null
  action: 'reessayer' | 'recuperer' | 'ouvrir_steam' | 'choisir_dossier' | 'ouvrir_page' | 'ouvrir_dossier' | 'aucune'
}

interface Reglages {
  dossiers: string[]                   // chemins entiers : dossiers qui contiennent des Contents, ou Contents eux-mêmes (point 25)
  discordActif: boolean; discordConfigure: boolean; exclureInutiles: boolean; joursSauvegarde: number
  langue: string | null                // « en », « fr »… ; null = Demarrage.langueSysteme
  chercheMaj: boolean                  // « Chercher les mises à jour à l'ouverture » ; true par défaut
  salons: Salon[]                      // les webhooks Discord, sans leur adresse ; `ecrire_reglages` ne les change pas
}
interface Salon {
  id: string; nom: string
  contents: Id[] | null                // null = tous ceux qui n'ont pas d'autre webhook
  contributeurs: boolean               // annoncer aussi quand un contributeur publie
}
interface SalonVoulu extends Salon {
  id: string | null                    // null = un nouveau
  url: string | null                   // null = garder l'adresse enregistrée
}
interface Destination {
  nom: string                          // le nom du webhook, ou ''
  de: string | null                    // le gérant, si l'adresse vient de lui
}
interface LienPropose {
  dossier: string | null               // chemin entier ; null = item sans dossier connu
  id: Id | null                        // null = pas en ligne, ou lien incertain : l'utilisateur choisit
  origine: 'gmpublisher' | 'contenu' | 'titre' | 'aucune'
  nom: string; titreWorkshop: string | null; image: string | null
  taille: number | null; fichiers: number | null; vide: boolean; ignore: boolean
  types: { type: TypeAsset; nombre: number; taille: number }[]   // ce que contient le dossier, du plus lourd au plus léger ; un modèle compte pour 1 ; vide sans dossier
  majLe: string | null; aTelecharger: number | null
}
interface AvancementDossiers {         // point 38
  fait: number; total: number          // Contents déjà lus, et à lire ; total: 0 tant qu'ils ne sont pas comptés
  dossier: string | null               // nom du dossier en train d'être lu ; null = tous sont lus
}
interface ImageRecue { id: Id; image: string }
interface Demarrage { nom: string /* de l'outil */; steam: Steam; premierLancement: boolean; reglages: Reglages; version: string; lecture: boolean; limite: number /* octets d'un Content, 4 Go */; langueSysteme: string /* celle de Windows si l'outil l'a, sinon « en » */; reprises: { id: Id; terminee: boolean }[] }
interface Creation { dossier: string /* chemin entier */; titre: string; visibilite: 'moi' | 'non_liste' | 'public'; image: string | null; imageDessinee: string | null /* point 40 */; note: string }

type Visibilite = 'moi' | 'amis' | 'non_liste' | 'public'
interface Fiche {
  id: Id; titre: string; etiquettes: string[]; visibilite: Visibilite
  image: string | null                 // comme Content.image
  abonnes: number | null; creeLe: number; majLe: number   // unix secondes
  taille: number                       // octets, en ligne
}
interface ModificationFiche { titre?: string; etiquettes?: string[]; visibilite?: Visibilite; image?: string /* chemin d'un fichier */ }

interface Apercu {
  genre: 'image' | 'son' | 'texte' | 'modele' | 'aucun'
  url: string | null                   // image ou son ; null pour une texture dont le format n'est pas décodé
  texte: string | null
  largeur: number | null; hauteur: number | null   // du fichier d'origine
  format: string | null                // « DXT5 », « PNG », « JPEG », « WAV », « MP3 », « OGG », « MDL 48 »…
  duree: number | null                 // secondes, avec décimales
  frequence: number | null             // Hz
  onde: number[] | null                // 56 nombres de 0 à 1, le plus fort vaut 1 (point 30)
  modele: { fichiers: { chemin: string; taille: number }[]; materiaux: { chemin: string; dans: Id | null }[] } | null   // point 30
}
```

## Commandes Tauri
`demarrage()` `lire_reglages()` `ecrire_reglages(reglages)` `enregistrer_salon(salon)` `retirer_salon(id)` `tester_salon(id)` `annonce_prevue(id)`
`proposer_liens(dossiers, lien|null)` `demander_images(ids)` `enregistrer_liens(liens)` `retirer_lien(id)` `creer_content(creation)`
`lister_contents()` `verifier(ids|null)` `changements(id)` `controler(id, chemins|null)` `apercu(id, chemin, cote)` `apercu_image(chemin): string` `vignettes(id, cote, chemins): (string|null)[]`
`comparer(ids)` `cocher(id, chemins, coche)` `publier(demandes)` `recuperer(ids)` `resoudre(id, choix: {chemin, garder:'mien'|'leur'}[])`
`regler_collection(id, lien|null): Doublons` `doublons(id): Doublons` `chercher_doublons(id, telecharger)` `retirer_doublons(id, chemins): Doublons` `remettre_doublons(id): Doublons`
`lister_taches()` `annuler_tache(cle)` `renvoyer_annonce(cle)` `historique(id)`
`fiche(id): Fiche` `modifier_fiche(id, modification): Fiche` `proposer_dossier(id, parent|null): string | null` `telecharger_dans(id, dossier)`
`ouvrir_dossier(id)` `ouvrir_page(id)` `ouvrir_historique_steam(id)` `ouvrir_sauvegardes()` `ouvrir_journal()` `ouvrir_aide_discord()` `ouvrir_steam()` `quitter(terminer)`
Une commande en échec renvoie `Erreur`.

## Comportements
1. **Fichier décoché.** Le GMA publié contient, pour lui, la version en ligne (ou rien si c'est un ajout décoché). Son contenu vient du GMA en ligne. S'il n'est pas sur le PC, la tâche le télécharge d'abord (phase `telechargement`). L'écriture du GMA mélange donc deux sources : fichiers du dossier et fichiers d'un autre GMA.
2. **Base après un envoi.** La base prend la liste du GMA publié, pas celle du dossier.
3. **Modèles.** Un groupe se coche, se choisit et entre en conflit en entier, sur la réunion des fichiers changés des deux côtés.
4. **`peutPublier`** : vrai, sauf si Steam a déjà refusé un envoi à ce compte pour cet item.
5. **`creer_content`** : crée l'item, puis fait une première publication, version 1. Son étiquette du Workshop vient d'`addon.json` s'il y en a un, sinon c'est `ServerContent`. Elle se change ensuite avec `modifier_fiche`. Si l'envoi échoue, l'item reste vide et sert à l'essai suivant (point 16).
6. **`proposer_liens(dossiers, null)`** rend une ligne par Content trouvé dans ces dossiers, puis une par item du compte resté sans dossier. Un Content déjà lié y est toujours, avec son dossier s'il existe encore, même rangé ailleurs. `dossiers` est en général `Reglages.dossiers`, ou le dossier que l'utilisateur vient de choisir. `proposer_liens([], lien)` rend la seule page donnée, utile pour le Content d'un ami qu'on aide ; une collection donne `lien_invalide`.

**Erreurs** : des codes et des valeurs, jamais une phrase. Voir la section « Erreurs ».

## Erreurs
Les phrases sont dans `langues/<langue>/moteur.json` : `erreur.<code>.titre` et `erreur.<code>.detail`, au format ICU, avec les `valeurs`.
- **Octets** : `taille`, `surplus`, `manque` et `limite` sont des nombres d'octets. Les mettre en forme (« 4,12 Go ») avant de remplir la phrase. Tous les autres nombres passent tels quels, pour les pluriels.
- `technique` n'est jamais dans une phrase. Il se montre à part, copiable. `inattendu` en a toujours un.
- `chemin` se montre à part aussi, en entier.
- `valeurs.page` n'existe que sur une erreur de `creer_content`. Ce n'est pas une variable mais un cas : montrer aussi la phrase `creation.page_<cas>`. `vide` : la page existe, vide, et servira à l'essai suivant. `aucune` : rien n'a été créé. `inconnue` : on ne sait pas encore si le Content est en ligne.
- `valeurs.envoi` n'existe que sur l'échec d'une mise à jour (tâche `publier`, phase `echec`). C'est un cas, comme `page` : montrer aussi la phrase `envoi.<cas>`. `ancienne` : « La nouvelle version n'est pas partie. L'ancienne est toujours en ligne. » `inconnu` : on ne sait pas encore si la version est partie ; ne jamais écrire le contraire. Absent : la phrase de l'erreur dit déjà tout. `page` et `envoi` ne sont jamais ensemble.
- Un code inconnu de l'interface se montre comme `inattendu`.

| Code | `valeurs` | `action` |
|---|---|---|
| **Fichiers et disque** | | |
| `dossier_absent` | `nom` | choisir_dossier |
| `racine_absente` | `dossier` | choisir_dossier |
| `aucun_dossier` : aucun dossier dans les réglages | | choisir_dossier |
| `pas_de_content` | | choisir_dossier |
| `dossier_commun` : ce dossier n'est pas un Content, il en contient | | choisir_dossier |
| `dossier_occupe` | | choisir_dossier |
| `dossier_vide` | | recuperer |
| `dossier_change` | | reessayer |
| `fichier_ouvert` | | reessayer |
| `fichier_protege` | | ouvrir_dossier |
| `place_prise_dossier` : un dossier porte le nom d'un fichier | | ouvrir_dossier |
| `place_prise_fichier` : l'inverse | | ouvrir_dossier |
| `disque_plein` | `disque` (« D: ») | reessayer |
| `disque_plein_manque` | `disque`, `manque` | reessayer |
| `disque_plein_steam` : dit par Steam, sans le disque | | reessayer |
| `trop_gros` | `nom`, `taille`, `surplus`, `limite` | ouvrir_dossier |
| `nom_trop_long`, `nom_interdit`, `nom_fin_interdite`, `nom_reserve` | | ouvrir_dossier |
| `collision_casse` | `a`, `b` | ouvrir_dossier |
| `lien` : un raccourci dans le dossier | | ouvrir_dossier |
| `addon_json_illisible` : le fichier addon.json parle d'une liste « ignore » qu'on ne peut pas lire | | ouvrir_dossier |
| `fichier_exclu` : reprendre la version en ligne d'un fichier de cette liste | | ouvrir_dossier |
| `apercu_impossible` | | aucune |
| **Télécharger** | | |
| `telechargement_abime` | | reessayer |
| `chemin_dangereux` | | ouvrir_page |
| `versions_sans_arret` | | reessayer |
| `reprise_necessaire`, `reprise_impossible`, `reprise_en_attente` (mode lecture) | | aucune |
| `retour_incomplet`, `retour_incomplet_ouvert`, `retour_incomplet_protege`, `retour_incomplet_plein` | | aucune |
| **Versions et publication** | | |
| `rien_a_publier` | | aucune |
| `jamais_compare` | | aucune |
| `conflit` | `n` | aucune |
| `plus_recent` : pour un envoi, rien n'est parti ; pour un téléchargement, la version a changé au moment d'écrire et le dossier est intact | | recuperer |
| `plus_recent_version` | `version` | recuperer |
| `plus_recent_auteur` | `auteur`, `version` | recuperer |
| `choix_depasses` | | aucune |
| `choix_depasses_auteur` | `auteur`, `version` | aucune |
| `envoi_croise` : l'autre version a gagné | | recuperer |
| `envoi_croise_auteur` | `auteur` | recuperer |
| `envoi_recouvrant` : la nôtre a gagné | | ouvrir_page |
| `envoi_recouvrant_auteur` | `auteur` | ouvrir_page |
| `pas_encore_visible` | `nom` | ouvrir_page |
| `envoi_en_suspens` | | reessayer |
| `envoi_coupe` : l'outil s'est fermé pendant l'envoi, résultat inconnu | `nom` | reessayer |
| `envoi_en_cours` | | reessayer |
| `accord_depasse` : les fichiers ont changé depuis l'accord donné à un assistant | | aucune |
| `deja_en_cours` : ce Content est occupé. Dit aussi quand on publie pendant un téléchargement du même Content, ou l'inverse, si rien d'autre ne démarre | | reessayer |
| `suivi_en_retard` : en ligne, mais pas noté sur ce PC | `nom` | aucune |
| `suivi_abime` | | reessayer |
| **Liens** | | |
| `lien_invalide` | | aucune |
| `lien_deja_pris` : ce Content a déjà un dossier | `nom` (ce dossier) | aucune |
| `dossier_deja_pris` : ce dossier a déjà un Content | `nom` (ce dossier) | aucune |
| `lien_douteux` | `communs`, `total`, `titre`, `nom` | choisir_dossier |
| **Anti-doublon** | | |
| `collection_introuvable` : supprimée ou cachée | | aucune |
| `pas_une_collection` : le lien mène à un Content | | aucune |
| `collection_vide` | | aucune |
| `doublon_change` : le fichier n'est plus un doublon | | aucune |
| `retrait_disparu` : « nom » a changé, n fichiers retirés n'y sont plus, ou y sont différents | `n`, `nom` | aucune |
| `retrait_inconnu` : on ne peut pas savoir si n fichiers retirés sont encore dans « nom » | `n`, `nom` | aucune |
| **Steam** | | |
| `steam_ferme`, `steam_hors_ligne`, `steam_droits`, `steam_jeu_absent`, `steam_ancien`, `steam_compte` | | ouvrir_steam |
| `steam_ferme_envoi` : fermé pendant l'envoi | `nom` | ouvrir_steam |
| `steam_acces` : publier, `steam_acces_lecture` : voir, `steam_acces_fiche` : modifier la fiche | `nom` | ouvrir_page |
| `page_bannie`, `steam_introuvable`, `steam_conditions` | `nom` | ouvrir_page |
| `steam_delai`, `steam_indisponible`, `steam_coupe`, `steam_limite`, `steam_frequence`, `steam_lecture`, `steam_demande_ratee` | | reessayer |
| `steam_delai_envoi` | `essais` | reessayer |
| `steam_delai_incertain`, `steam_indisponible_incertain` : l'envoi a peut-être réussi | `nom` | ouvrir_page |
| `steam_pas_a_jour`, `steam_verrou`, `steam_verrou_jeu` | `nom` | reessayer |
| `steam_refus`, `steam_refus_envoi` | `numero` (code `EResult`) | reessayer |
| `fiche_incertaine` : la fiche a peut-être changé | | reessayer |
| `image_refusee`, `image_refusee_steam` | | aucune |
| **Discord** | | |
| `discord_refus`, `discord_echec`, `discord_essai`, `trop_de_webhooks` | | aucune |
| **L'outil** | | |
| `mode_lecture`, `deja_ouvert`, `outil_ancien`, `outil_ancien_reglages`, `annule` | | aucune |
| `ancien_outil_ouvert`, `ancien_outil_envoie`, `demenagement_rate` | `nom`, `outil` | aucune |
| **Mettre l'outil à jour** | | |
| `maj_introuvable` : pas de réponse de GitHub | | reessayer |
| `maj_coupee` : le téléchargement s'est arrêté avant la fin | | reessayer |
| `maj_refusee` : fausse signature, ou fichier abîmé | | reessayer |
| `maj_ancienne` : un vieil installeur présenté comme nouveau | `version` | aucune |
| `maj_travail` : une publication, un téléchargement ou un autre travail est en route | | reessayer |
| `maj_demande` : la demande d'un assistant attend | | aucune |
| `maj_dossier_protege` : version portable, dans un dossier où Windows interdit d'écrire. La page vient de s'ouvrir | | aucune |
| `maj_en_cours` : toute commande qui écrit, pendant que l'outil se ferme pour se mettre à jour | | aucune |
| `maj_ratee` : l'installeur n'est pas allé au bout | `version` | reessayer |
| `inattendu` | | reessayer |

Un code finit par `_auteur` ou `_version` quand la phrase nomme la personne ou la version. Pour réagir à une famille, comparer le début : `plus_recent`, `envoi_croise`, `steam_acces`.

## Événements
`steam` (Steam), `content` (Content), `image` (ImageRecue), `tache` (Tache), `taches` (Tache[]), `avancement_dossiers` (AvancementDossiers), `mise_a_jour` (MiseAJour, section « Mises à jour »).

## Version en ligne
Métadonnées de l'item Steam (5 000 octets au plus) :
`{"s":1,"v":13,"b":12,"k":"<empreinte>","p":"<steamId>","n":"Omar","t":1798300000,"h":[{"v":13,"n":"Omar","t":…,"m":"note courte","a":4,"c":18,"d":0}]}`
- `k` : empreinte de la liste triée (chemin, taille, crc) du GMA.
- `h` : dernières versions, la plus récente d'abord. On retire les plus vieilles, puis on raccourcit les notes, pour tenir dans 5 000 octets.
- La base locale garde `majLe` (date de mise à jour vue par Steam), `version`, `k` et la liste des fichiers.
- `majLe` en ligne égal à celui de la base : rien de neuf. Différent : plus récent.
- Métadonnées absentes, ou `t` trop loin de `majLe`, ou `k` différent du GMA : version publiée hors outil. On numérote à la suite.
- Après un envoi, relire l'item : `v` et `k` doivent être les nôtres. Sinon, prévenir : quelqu'un a publié en même temps.

## Ordre d'un envoi
contrôle → version en ligne = base ? → GMA dans un dossier de travail propre au Content → version en ligne = base ? (encore) → envoi Steam → relecture → nouvelle base → Discord.
Le GMA du Content suivant se prépare pendant l'envoi du précédent. Un seul envoi Steam à la fois.
Ordre des fichiers dans le GMA : celui du dernier GMA connu, les nouveaux à la fin.

## Fichiers acceptés par GMod
Liste officielle de gmad (garrysmod `AddonWhiteList.h`), source publique de Facepunch : https://github.com/Facepunch/gmad/blob/master/include/AddonWhiteList.h
Exclus par l'utilisateur : la liste `ignore` d'`addon.json`, avec les motifs de gmad (`*`, `?`, sans la casse, sur le chemin entier). Un motif sans `*` ni `?` peut aussi nommer un dossier. Un fichier exclu ne part jamais, n'est jamais remplacé et n'est pas compté. S'il est en ligne, il arrive dans `Changements.dossier` comme toute suppression (`genre: 'supprime'`, décoché), avec `exclu: true`, et jamais dans `workshop` ni en conflit. Une liste illisible bloque le Content : `addon_json_illisible`.
Ignorés sans bruit : à la racine, ce qui commence par un point ; partout, les dossiers d'un logiciel (`.git`, `.svn`, `.vscode`…) ; `addon.json`, `desktop.ini`, `thumbs.db`, `.vmf`, `.psd`, `.blend`, `.txt` à la racine… Plus bas que la racine, un dossier comme `materials/.atelier` se publie : GMod le lit.
Interdits (signalés) : tout autre fichier hors liste.
Limite : 4 Go. Dossiers commençant par `_` : jamais proposés.
7. **Liens sûrs.** `dossier` et `id` sont remplis ensemble seulement si le lien est sûr. Dans l'ordre : le choix déjà fait par l'utilisateur ; le lien exact de gmpublisher ; le contenu ; un titre identique au nom du dossier (sans compter majuscules, espaces, tirets et soulignés), si ce titre et ce dossier sont uniques. Jamais une ressemblance de titre. Le contenu, c'est la liste des fichiers de la version en ligne, lue dans l'index du GMA que Steam a déjà sur ce PC, sans rien télécharger. Il faut 60 % de chemins communs des deux côtés, 5 au moins, et aucun rival. Est un rival, et il n'y a alors aucun lien : un autre item ou un autre dossier qui partage 30 % de ses chemins (jumeaux, vieille copie, deux Contents dans un dossier, Content découpé), ou un item dont on n'a pas les fichiers et dont la taille pourrait tromper. Un titre ou un lien de gmpublisher contredit par le contenu est ignoré. `origine` dit d'où vient le lien ; `'aucune'` avec un `id` : choisi par l'utilisateur.
8. **`LienPropose`, détail des champs.** `majLe` : dernière mise à jour en ligne, en secondes unix, écrites en texte (`"1798304000"`). `fichiers` : nombre de fichiers du dossier local, `null` sans dossier. `aTelecharger` : octets que Steam doit encore télécharger pour comparer, `0` si la version en ligne est déjà dans son cache, `null` si inconnu. L'interface additionne `aTelecharger`, ou `taille` quand il est `null`. `ignore` : l'utilisateur a dit de ne pas suivre ce dossier ; renvoyer la ligne avec `id: null` et `ignore: true` l'ignore, avec `id: null` et `ignore: false` le remet. La liste des dossiers ignorés vient de `proposer_liens(Reglages.dossiers, null)` : les lignes avec `ignore: true`. Une telle ligne peut porter un `id`, si le dossier a été reconnu depuis : il n'est pas lié pour autant. Remettre un dossier ne le lie pas, ne publie rien et ne touche à aucun fichier. Lier un dossier ignoré le remet aussi. `vide` : dossier vide, à remplir. Pour lier : renvoyer la ligne avec son `dossier` et son `id`. Pour créer le dossier d'un item : la renvoyer avec `dossier: null`, il est créé à son nom dans le premier dossier de `Reglages.dossiers` qui n'est pas un Content.
9. **Annonce Discord.** `renvoyer_annonce(cle)` renvoie l'annonce d'une tâche dont l'envoi a réussi et l'annonce a échoué. La tâche garde ses données pour cela. Succès : l'erreur disparaît de la tâche.
10. **Garder mon dossier.** `resoudre` avec `mien` sur un fichier qui existe seulement en ligne : le fichier reste en ligne, sa suppression est décochée, il ne compte pas dans `aPublier`.
11. **L'écran ne protège rien.** Ce qu'il éteint, le moteur le refuse aussi.
12. **Codes ajoutés par l'application**, mêmes champs que les autres. `lien_douteux` : à la première comparaison, moins d'un chemin sur dix est commun ; rien n'a changé, action `choisir_dossier`, à montrer comme « Choisir un autre Content ». `pas_de_content` : aucun Content dans les dossiers donnés. `racine_absente` : un des dossiers de `Reglages.dossiers` a disparu ; `verifier` relit quand même les autres, et les lignes de celui-là gardent leur état. `lien_deja_pris` : l'item est lié à un autre dossier, toujours là, et qui est un Content ; `retirer_lien` d'abord, ou citer les deux dossiers dans la même demande. `envoi_coupe` : l'application et Steam se sont arrêtés pendant un envoi qui n'est pas passé. `deja_en_cours` : une tâche tourne déjà sur ce Content. `deja_ouvert` : une autre fenêtre utilise ces données.
13. **Commande `ouvrir_journal()`** : montre `journal.txt`. **Événement `montrer_envois`** (sans contenu) : l'application finissait les envois fenêtre fermée, un échec ou un conflit attend, la fenêtre revient. L'interface ouvre « Envois ».
14. La logique est dans `crates/moteur`, sans fenêtre ; `src-tauri` la branche. Voir `docs/APPLICATION.md`.
15. **Mode lecture.** L'outil lancé avec `--lecture` : le vrai Steam et les vrais dossiers, sans rien changer. Refusés par le moteur ET par le processus Steam : envoi, création, récupération, résolution d'un conflit, modification d'une fiche, écriture dans un dossier de Content. Permis : lier, vérifier, comparer (téléchargement dans le cache de Steam), aperçus, réglages, historique. Code d'erreur : `mode_lecture`. `Demarrage.lecture` vaut `true` ; l'interface affiche une bande fixe « Mode lecture. Rien n'est publié, rien n'est remplacé. » et désactive Publier et Récupérer. Les données de ce mode sont les données normales : les liens et les comparaisons servent ensuite.
16. **Rien ne se supprime sur le Workshop.** Le programme n'appelle jamais `DeleteItem`. Une création coupée laisse un item vide, visible par son auteur seul : l'outil garde son numéro et le nouvel essai l'utilise.
17. **Sauvegardes à part.** Elles sont dans `%LOCALAPPDATA%\<nom de l'outil> Backups\`, hors du dossier des données. Désinstaller, même avec « effacer les données », ne les touche pas.
18. **Heure.** Les fiches de version et les dates affichées prennent l'heure de Steam (`GetServerRealTime`), jamais celle du PC. Sans réponse de Steam : `majLe` de l'item relu, puis l'heure du PC.
19. **Même seconde.** La base garde aussi `v`, `k` et `p` de la fiche en ligne. `majLe` égal mais fiche différente : version plus récente.
20. **Page en retard.** Après un envoi, la page ne montre ni notre version ni une autre plus récente : la tâche dit « Envoyé. Steam ne le montre pas encore. » (phase `fini`, code `pas_encore_visible`). Un nouvel envoi du même Content pendant ce temps est refusé : phase `echec`, code `envoi_en_suspens`, « Ton envoi précédent n'est pas encore visible » / « Rien n'est reparti. Réessaie dans quelques minutes. », l'envoi reste en suspens et l'outil relit plus tard. « Remplacée » se dit seulement si la version vue part d'une base plus ancienne ou égale à la nôtre ET porte une date plus récente que notre envoi.
21. **Choix d'un conflit.** L'interface garde un choix par `chemin` et `empreinte`. Empreinte différente : le choix est effacé, et l'écran le dit.
22. **Fichiers hors liste en ligne.** `Rapport.horsListe` les nomme. La relecture dit : « 2 fichiers en ligne ne sont pas permis par GMod. Cette version les retire. »
23. **Dossier à la place d'un fichier.** Code `place_prise_dossier` : « Un dossier porte le nom d'un fichier », avec son chemin, action `ouvrir_dossier`. Pas de nouvel essai automatique.
24. **Images.** `image` est l'image de l'item sur le Workshop, gardée sur le PC : une adresse à mettre telle quelle dans `<img>`. Absente, trop lourde (4 Mo) ou en échec : `null`, jamais d'erreur ; montrer autre chose. Celles des Contents liés à un dossier viennent seules : un événement `content`, et un événement `image`. Pour les autres (`distant`, liste d'items à choisir), demander celles qu'on voit avec `demander_images(ids)` : chacune arrive par un événement `image`, tout de suite si elle est déjà là. Seules les adresses données par Steam sont ouvertes, en https, sans redirection.
25. **Où sont les Contents.** Un seul geste suffit, « Ajouter un dossier » : `Reglages.dossiers` accepte un dossier qui contient des Contents comme un Content seul, n'importe où. Est un Content : un dossier avec `addon.json`, ou avec un dossier que GMod lit (`materials`, `models`, `sound`, `maps`, `particles`, `resource`, `lua`, `gamemodes`…). Les dossiers en `_` ou cachés sont laissés de côté. Le dossier `garrysmod` mène à son dossier `addons`. Un dossier vide choisi exprès est un Content à remplir. Pour vérifier un choix avant de le garder : `proposer_liens([chemin], null)`, puis `ecrire_reglages`. Au premier lancement, `Demarrage.reglages.dossiers` contient ce que gmpublisher connaît, ou rien. Lier ou créer un Content ajoute son dossier à la liste s'il n'y est pas. Retirer un dossier de la liste n'arrête pas le suivi de ses Contents : c'est `retirer_lien`.
26. **Dossier pas encore lié.** Une ligne de `proposer_liens` avec un `dossier` et sans `id`. Il n'est pas dans `lister_contents`, qui rend ce qui a une page en ligne. Le mettre en ligne : `creer_content`. Il est déjà en ligne : `enregistrer_liens` avec l'`id` choisi.
27. **Nom de l'outil.** Écrit seulement dans `src-tauri/tauri.conf.json` (`productName`, `mainBinaryName`, `identifier`). Tout en vient : titre de la fenêtre, notifications, dossiers de données et de sauvegardes. L'interface l'affiche avec `Demarrage.nom`. Un test échoue s'il est écrit ailleurs dans le code Rust. Changer `identifier` change le dossier de données.
28. **Pas sur ce PC.** `lister_contents()` rend aussi les Contents du compte sans dossier, avec `etat: 'distant'`, `dossier: null`, `fichiers: 0`, la taille en ligne et l'image. Cette liste est gardée d'un lancement à l'autre et relue par `verifier(null)` : rappeler `lister_contents()` quand `verifier(null)` a fini. `telecharger_dans(id, dossier)` crée le dossier, le lie, et rend la main ; la suite est une tâche `recuperer` ordinaire. Le dossier doit être vide ou absent, sinon `dossier_occupe`. `proposer_dossier(id, parent)` rend un chemin libre au nom du Content, dans `parent` ou dans le premier dossier des réglages ; `null` s'il n'y en a pas. « J'ai déjà son dossier » : prendre la ligne de `proposer_liens([dossier], null)`, y mettre l'`id`, puis `enregistrer_liens`.
29. **Fiche.** `fiche(id)` relit la page, liée ou non. `modifier_fiche` envoie seulement les champs présents, sans toucher aux fichiers ni créer de version, puis rend la fiche relue. Elle répond quand Steam a fini, quelques secondes. Titre : 1 à 128 octets. Étiquettes : la liste entière, qui remplace l'ancienne ; « Addon » est toujours gardée. Genres de GMod, un seul par Content : `ServerContent`, `map`, `Model`, `Weapon`, `Vehicle`, `NPC`, `Effects`, `Gamemode`, `Entity`, `tool`. Styles : `Fun`, `Roleplay`, `Scenic`, `movie`, `Realism`, `Cartoon`, `Water`, `Comic`, `Build`. Garder une étiquette inconnue. Image : JPG, PNG ou GIF, 1 Mo au plus, sinon `image_refusee`. Un envoi est en cours : `deja_en_cours`. Mode lecture : `mode_lecture`.
30. **Aperçus.** Texture : `url: null` si son format n'est pas décodé ; la taille et le format sont là quand même. Fichier abîmé : `apercu_impossible`. Son : `duree`, `frequence` et `onde` valent `null` s'il n'a pas pu être lu ; `url` reste, la fenêtre saura peut-être le jouer. Dans un silence, `onde` ne contient que des 0. Plus de 100 Mo : `genre: 'aucun'`. Modèle : `format` vaut « MDL 48 », ou `null` si le `.mdl` n'a pas pu être lu ; `modele.fichiers` est là dans les deux cas, du plus lourd au plus léger. `modele.materiaux` : les `.vmt` que le modèle demande ; `dans` dit quel Content les a, `null` si aucun Content de ce PC ne les a. Ils viennent alors peut-être du jeu : dire « absent de tes Contents », pas « erreur ». Demander l'aperçu d'un `.vvd`, `.phy` ou `.vtx` donne celui de son modèle. Aucun `.mdl` : `genre: 'aucun'`.
31. **Langues.** `ecrire_reglages` avec `langue` prend effet tout de suite : la note proposée par `changements`, les notifications et les annonces Discord suivent. Une langue inconnue est refusée (`inattendu`). Le moteur lit les mêmes fichiers que l'interface ; une phrase absente s'affiche en anglais.
32. **Image choisie.** `apercu_image(chemin)` rend l'adresse à mettre telle quelle dans `<img>`, comme `Content.image`, pour une image pas encore envoyée. `chemin` : exactement celui que la fenêtre de choix a rendu depuis l'ouverture de l'outil ; tout autre chemin est refusé, même s'il mène à une image. JPG, PNG ou GIF, 1 Mo au plus, les règles de `modifier_fiche`. Tout refus : `image_refusee`. Permise en mode lecture : elle n'écrit rien. Rien à déclarer : la commande voit les choix faits avec `open()`.
33. **Après un lien.** `enregistrer_liens` ne donne jamais `a_jour`, `a_publier`, `a_recuperer`, `recuperer_puis_publier` ni `conflit` : sans comparaison faite avec ce dossier, l'état est `inconnu` (ou `dossier_vide`, `dossier_absent`, `erreur`), quels que soient le titre, le contenu et l'origine du lien. La vérification part ensuite seule : la page est relue, puis, si la version en ligne est déjà sur ce PC, une tâche `comparer` démarre. S'il faut télécharger, rien ne part sans clic : `content` arrive avec `aTelecharger`.
34. **Aide de Discord.** `ouvrir_aide_discord()` ouvre dans le navigateur la page qui explique les webhooks. L'adresse est une constante de l'application, l'interface ne passe rien. Pendant la démonstration, rien ne s'ouvre, comme pour les autres pages.
35. **Anti-doublon.** Le détail est dans `docs/DOUBLONS.md`. `regler_collection(id, lien)` lit la collection et compare avec ce qui est déjà sur ce PC ; `null` l'oublie. Le lien est refusé : rien ne change. `doublons(id)` répond sans Steam, avec les listes gardées et le dossier tel qu'il est : le relire après chaque vérification, retrait et tâche `doublons` finie. Il n'y a pas d'autre événement. `chercher_doublons(id, false)` relit la collection ; `true` télécharge aussi ce qui manque, sans abonnement. La tâche n'occupe pas le Content : on peut publier pendant ce temps. Un modèle compte en entier : chacun de ses fichiers a sa ligne, avec le même `groupe` et le même `genre`, et `retirer_doublons` les prend tous dès que l'un est demandé. Mode lecture : chercher oui, retirer et remettre non (`mode_lecture`).
36. **Retirer un doublon.** `retirer_doublons` retire ce que `doublons(id)`, ou une autre commande qui rend `Doublons`, a montré en dernier. Les deux fichiers sont relus juste avant. L'un des deux a changé, ou le genre n'est plus celui montré : `doublon_change`, et rien n'est retiré ; relire alors `doublons(id)` avant de réessayer. Les fichiers partent dans les sauvegardes ; ceux qui étaient en ligne arrivent cochés dans les changements. Un envoi ou un téléchargement de ce Content est en route : `deja_en_cours`. Au moment d'envoyer, l'outil vérifie que l'autre Content les a toujours. Sinon la tâche `publier` finit en `echec`, rien n'est parti : `retrait_disparu` ou `retrait_inconnu`. Trois sorties : `remettre_doublons(id)` reprend dans les sauvegardes les fichiers de ce refus ; `chercher_doublons(id, true)` va voir ; `publier` avec `retraitsConfirmes: true` les retire quand même. Cela ne vaut que pour cet envoi et les fichiers de ce refus : un autre fichier disparu entre-temps est refusé à son tour. Si l'autre Content change pendant l'envoi, la tâche finit avec le même code, phase `fini` : la version est partie. L'erreur nomme un seul Content ; `remettre_doublons` reprend tous les fichiers de cet envoi qui ne sont plus nulle part, et il faut publier de nouveau.
37. **Aperçu de l'autre Content.** `apercu(item, chemin, 'workshop')` accepte un Content de la collection donnée, même d'une autre personne, avec le chemin de `ailleurs[].chemin`. Pas sur ce PC : `apercu_impossible`. Tout autre numéro est refusé.
38. **Lecture des dossiers.** Un disque lent met une demi-minute à lire 100 000 fichiers. Pendant `proposer_liens` et `enregistrer_liens`, l'événement `avancement_dossiers` arrive au début de chaque dossier. `proposer_liens` en envoie un tout de suite, avec `total: 0` et le nom du dossier choisi : les Contents ne sont pas encore comptés. Le dernier a `dossier: null` et `fait === total` : tout est lu, et la commande finit peut-être d'attendre Steam. Si rien n'a changé depuis une lecture récente, `proposer_liens` les fait défiler en un instant, et `enregistrer_liens` n'en envoie aucun. La commande finie, bien ou mal, l'avancement ne compte plus.
39. **Première comparaison.** Sans base, les dates disent qui a changé quoi, quand elles sont fiables (`docs/PREMIERE-COMPARAISON.md`). Un fichier ajouté depuis la version en ligne n'est plus un choix : `conflit: false`, coché. Que des ajouts : l'état est `a_publier`, sans rien demander. Un fichier modifié reste un choix, avec `Changement.conseil` ; un modèle n'a qu'un conseil. `Content.conseil` n'est rempli que si tous les choix ont le même. `raisonConseil` l'explique : `plus_recents` (`mien`) ; `plus_anciens` et `seulement_en_ligne` (`leur`) ; `melange` : les conseils diffèrent, ou un fichier n'en a pas ; `dates_douteuses` : copie récente, dépôt git, horloge fausse, ou moins de 20 fichiers identiques. Les deux sont `null` quand l'état n'est pas `a_trancher`, ou quand ce Content a déjà été comparé : une version publiée ensuite avec un autre outil, ou en même temps que la nôtre, rend les dates trompeuses. Suivre le conseil : `resoudre(id, …)` avec, pour chaque changement en conflit, son `conseil` comme `garder`. `conflits` compte les choix, un modèle pour 1.
40. **Image par défaut.** Seulement à la création. Quand la personne ne choisit pas d'image, l'écran en dessine une et la montre avant le clic. `imageDessinee` est ce que rend `canvas.toDataURL('image/png')`, tel quel : un vrai PNG, carré, de 128 à 1024 pixels de côté (512 conseillé), 1 Mo au plus. Le moteur la décode avant de créer la page : tout refus est `image_refusee`, et rien n'existe en ligne. `image` passe avant ; les deux à `null` : pas d'image. « Réessayer » après un échec renvoie la même. Un Content qui existe déjà n'en reçoit jamais : ni `publier` ni `modifier_fiche` ne la connaissent. `create_content` d'un assistant attend toujours un clic : la boîte dessine l'image avec `demande.nom`, la montre, et la passe à `repondre_assistant`.
41. **Changement de nom.** `ancien_outil_ouvert`, `ancien_outil_envoie` et `demenagement_rate` n'arrivent qu'avant la fenêtre, dans une boîte de Windows : l'écran ne les voit pas.
42. **Vignettes.** `Content.vignettes` : les textures qui font reconnaître un Content. Elles viennent de dossiers différents si possible. Jamais un relief, un masque, une image unie ou presque invisible, ni deux fois la même image ; une texture grise seulement s'il n'y a rien d'autre. Le choix est gardé : il ne change pas tant que ces fichiers sont là et se ressemblent. La première fois, il se fait après la vérification, sur un fil à part ; un événement `content` l'apporte, et la liste est vide en attendant. Vide aussi sans texture, ou si le dossier a disparu.
    `vignettes(id, cote, chemins)` rend une adresse par chemin, dans l'ordre demandé, à mettre telle quelle dans `<img>` : un carré pris au milieu, 80 pixels de côté au plus, jamais agrandi. `null` : pas une image, illisible, ou absente ; jamais une erreur pour les autres. Trente ou quarante chemins à la fois. La commande répond quand toutes sont lues ; une demande plus récente passe devant les précédentes, qui finissent ensuite. Rien à annuler : ne pas demander ce qui a quitté l'écran suffit. L'adresse change avec le fichier.
43. **`modifieIci`** suit les dates des fichiers que l'outil publierait. Un fichier effacé, ou un `.psd` enregistré, ne la change pas.

## Assistant
Le détail est dans `docs/MCP.md`. Un assistant est un autre programme, sur ce PC, qui se sert de l'outil. L'écran règle ses droits, montre qu'il est là, et demande l'accord de l'utilisateur. Les droits se vérifient dans l'application : l'écran n'a rien à empêcher.

```ts
type Niveau = 'arrete' | 'regarder' | 'demander' | 'autoriser'

interface Assistant {
  niveau: Niveau                       // 'arrete' au départ
  contents: Id[]                       // cochés pour « Autoriser » ; gardés quand le niveau change
  connectes: { cle: number; nom: string; version: string | null; depuis: number }[]   // depuis : unix secondes. Vide : pas de bande
  demande: DemandeAssistant | null     // la boîte à montrer ; null : fermer celle qui est ouverte
  enAttente: number                    // demandes qui attendent derrière elle, 9 au plus
}

interface DemandeAssistant {
  cle: number                          // une autre clé : une autre boîte
  assistant: string                    // le nom que ce programme se donne, 60 caractères au plus
  montreeLe: number; expireLe: number  // unix millisecondes ; 5 minutes entre les deux
  id: Id | null                        // null : créer un Content
  nom: string                          // du Content ; pour une création, le titre demandé
  image: string | null                 // comme Content.image
  toujours: 'creation' | 'visibilite' | 'retraits' | 'choix' | 'decoches' | 'effacements' | 'doublons' | null   // pourquoi ce clic est demandé même avec « Autoriser » ; null : à cause du niveau
  action: ActionAssistant
}

type ActionAssistant =
  | { genre: 'publier'; note: string; discord: boolean        // discord : une annonce partira aussi
      version: number | null                                  // le numéro que prendra cette version
      recoches: string[]                                      // chemins, aussi dans `fichiers`, que l'utilisateur avait décochés lui-même
      fichiers: Changement[]; ajoutes: number; modifies: number; supprimes: number; taille: number }
  | { genre: 'telecharger'; version: number | null; auteur: string | null
      fichiers: Changement[]; ajoutes: number; modifies: number; supprimes: number; taille: number }   // ce qui change dans le dossier
  | { genre: 'choisir'; coche: boolean; fichiers: Changement[] }                    // cocher ou décocher
  | { genre: 'resoudre'; version: number | null; auteur: string | null
      gardes: Changement[]                                    // conflits où le fichier du dossier reste
      pris: Changement[]                                      // la version en ligne remplace celle du dossier
      autres: Changement[] }                                  // changés seulement en ligne : ils arrivent aussi
  | { genre: 'retirer_doublons'; fichiers: Doublon[]; taille: number }              // effacés du dossier, gardés dans les sauvegardes. Un modèle y est en entier
  | { genre: 'modifier_fiche'; avant: Fiche; modification: ModificationFiche }      // un champ à null ne change pas ; `image` l'est toujours
  | { genre: 'creer'; dossier: string; visibilite: Visibilite; note: string; fichiers: number; taille: number }
```

### Commandes
| Commande | |
|---|---|
| `lire_assistant(): Assistant` | au démarrage de l'écran |
| `regler_assistant(niveau, contents): Assistant` | la seule façon de changer les droits. Compte tout de suite. Une demande en attente que le nouveau niveau ne permet plus est refusée |
| `couper_assistant(): Assistant` | « Couper » : le niveau passe à `arrete`, tous les assistants sont déconnectés, leurs demandes sont refusées. Les tâches déjà lancées continuent. Les Contents cochés restent |
| `repondre_assistant(cle, accord, imageDessinee): boolean` | « Refuser » (`false`) ou l'autre bouton (`true`). `imageDessinee` : pour `creer`, l'image que la boîte montre (point 40) ; `null` pour tout le reste, où elle est ignorée. Rend `false` si la réponse n'a pas compté : demande déjà partie, ou accord donné moins d'une seconde après `montreeLe` |
| `configuration_assistant(): string` | le texte à mettre dans le presse-papiers |

### Événement
`assistant` (Assistant) : l'état entier, à chaque changement (assistant connecté ou parti, niveau, demande arrivée, répondue ou expirée). Remplacer ce qu'on avait. Rien d'autre à écouter.

### Comportements
1. **Une boîte à la fois.** `demande` est la seule à montrer. Répondue, expirée ou retirée, la suivante arrive par l'événement, avec sa propre `cle` et ses 5 minutes. Fermer la boîte sans choisir (Échap, clic à côté) : ne rien envoyer, la garder accessible depuis la bande. À la fin du délai, l'application refuse seule.
2. **Pas de clic volé.** Le bouton d'accord est éteint pendant la première seconde (`montreeLe`), et pour chaque nouvelle `cle`. La boîte ne prend pas le clavier : aucun bouton n'a le focus, Entrée ne donne jamais l'accord. L'application refuse aussi un accord trop rapide.
3. **L'accord vaut pour ce qui est montré.** Si les fichiers changent avant l'envoi ou le téléchargement, rien ne part : la tâche finit en `echec` avec le code `accord_depasse`. Rien à faire côté écran.
4. **Après l'accord**, l'action devient une tâche ordinaire, avec les événements `tache` et `content` habituels. `choisir` et `modifier_fiche` n'ont pas de tâche.
5. **`toujours`** : à dire dans la boîte. `retraits` : plus de 20 fichiers retirés, ou plus d'un dixième des fichiers en ligne, en comptant les publications d'avant faites sans clic : cette boîte peut n'en montrer que quelques-uns. `choix` : la version en ligne ou celle du dossier est choisie à la place de l'utilisateur. `visibilite` : la page change de public. `creation` : une nouvelle page. `decoches` : l'assistant a recoché des fichiers que l'utilisateur avait décochés ; les nommer (`recoches`). `effacements` : ce téléchargement efface plus de 20 fichiers du dossier, ou plus d'un dixième, en comptant aussi les téléchargements d'avant faits sans clic. `doublons` : des fichiers quittent le dossier. Une seule raison est donnée ; `recoches` est toujours rempli, même avec `retraits` : toujours les nommer.
6. **Les textes viennent d'ailleurs.** `assistant`, `note`, les titres et les noms de fichiers sont écrits par l'assistant ou par d'autres personnes : du texte simple, jamais du HTML, bien séparé des phrases de l'outil. Ils arrivent tels quels, car un chemin sert de clé. Un nom de fichier peut contenir un signe invisible ou qui retourne le texte (U+00AD, U+061C, U+180E, U+200B, U+200E, U+200F, U+2028 à U+202E, U+2060 à U+206F, U+FEFF, U+E0000 à U+E007F). À l'écran, écrire `<U+202E>` à sa place, comme le moteur le fait pour l'assistant : l'enlever sans le dire ferait se ressembler deux fichiers différents.
7. **`connectes`** : un assistant y est dès sa première demande, et jusqu'à ce que son programme se ferme. Il n'y est jamais quand le niveau est `arrete`. `nom` n'est pas vérifié.
8. **Mode lecture.** `demander` et `autoriser` se choisissent, mais agissent comme `regarder`. Aucune demande n'arrive.
9. **Fenêtre derrière une autre, ou cachée.** L'application envoie elle-même la notification de Windows et fait clignoter l'icône ; cachée, la fenêtre revient sans prendre la main.

10. **Cases.** `cocher` est le choix de l'utilisateur. Le moteur retient à part ce qu'un assistant coche ou décoche : l'écran n'a rien à lui dire. Une case décochée avant cette version compte comme décochée par l'utilisateur.
11. **Doublons retirés par un assistant.** Le `content` habituel arrive : relire `doublons(id)`. Un assistant qui cherche des doublons ne change pas ce que l'écran a montré : `retirer_doublons` compare toujours avec la dernière réponse de `doublons(id)`.

Code d'erreur ajouté : `accord_depasse`, sans valeur, action `aucune`.

## Mises à jour
L'outil cherche une version plus récente sur GitHub, la propose, et l'installe après un clic. `docs/SORTIE.md` dit comment en publier une.

```ts
interface MiseAJour {
  phase: 'rien' | 'recherche' | 'a_jour' | 'disponible' | 'telechargement' | 'installation'
  portable: boolean                    // true : dans un dossier choisi par la personne ; false : posé par l'installeur. Le même bouton pour les deux
  version: string | null               // la nouvelle, « 0.6.0 » ; null s'il n'y en a pas
  notes: string | null                 // les nouveautés, écrites par l'auteur : du texte simple, avec des retours à la ligne
  date: number | null                  // de publication, unix secondes
  fait: number; total: number | null   // octets, pendant 'telechargement' ; total: null = inconnu
  verifieLe: number | null             // dernière recherche réussie, unix secondes
  faite: string | null                 // première ouverture après une mise à jour réussie : sa version. Ne change plus ensuite
  ratee: Erreur | null                 // première ouverture après une mise à jour qui n'est pas allée au bout (`maj_ratee`)
}
```

| Commande | |
|---|---|
| `lire_mise_a_jour(): MiseAJour \| null` | au démarrage de l'écran. `null` : la fonction n'existe pas dans cette version, ne rien montrer du tout, et ne pas appeler les autres |
| `chercher_mise_a_jour(): MiseAJour` | « Chercher une mise à jour ». Échec : `maj_introuvable` |
| `installer_mise_a_jour()` | « Mettre à jour ». Télécharge, vérifie, remplace l'outil, puis le rouvre. La commande ne répond qu'en cas de refus : sinon la fenêtre a disparu |
| `ouvrir_page_mise_a_jour()` | la page de la dernière version, dans le navigateur |

Événement `mise_a_jour` (MiseAJour) : l'état entier, à chaque changement. Remplacer ce qu'on avait.

1. **Quand la fonction n'existe pas** : tant que l'adresse du dépôt ou la clé publique est vide dans `tauri.conf.json`, et pendant la démonstration. Rien ne part alors sur le réseau.
2. **Une recherche part seule** dix secondes après l'ouverture, puis une fois par jour. Sans réponse, rien n'est dit : l'état d'avant revient. Une version plus ancienne ou égale donne `a_jour`. Avec `Reglages.chercheMaj` à `false`, elle ne part plus : aucune connexion tant que la personne ne clique pas sur « Chercher une mise à jour ». Remettre à `true` ne cherche pas tout de suite : l'écran appelle `chercher_mise_a_jour` s'il veut une réponse.
3. **Proposer sans gêner.** `disponible` : une ligne discrète avec la version et les `notes`, jamais une boîte qui s'ouvre seule. Rien ne se télécharge sans `installer_mise_a_jour`.
4. **Un seul clic suffit.** Pas de deuxième question : `installer_mise_a_jour` ferme l'outil dès que tout est prêt, et l'outil revient seul quelques secondes après. Le dire près du bouton.
5. **Jamais pendant un travail.** `maj_travail` ou `maj_demande` peuvent arriver tout de suite, ou à la fin du téléchargement si un travail a commencé entre-temps. L'outil reste ouvert, la phase redevient `disponible`, et le clic suivant ne retélécharge rien. L'écran peut éteindre le bouton tant qu'une tâche est active, mais c'est le moteur qui décide.
6. **Après un refus**, l'erreur vient de la commande, comme partout. `faite` et `ratee` ne servent qu'à la première ouverture qui suit : les dire une fois.
7. **Version portable** : `portable: true`. Tout est pareil, avec le même bouton. L'outil remplace ses propres fichiers dans son dossier, jamais ceux de la personne. Une seule différence : si Windows interdit d'écrire dans ce dossier, la commande ouvre elle-même la page de la nouvelle version et répond `maj_dossier_protege`, dont la phrase dit de remplacer les fichiers à la main.
