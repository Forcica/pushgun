# API du cœur

`crates/coeur` : fichiers, GMA, comparaison, récupération. Ni Steam, ni Tauri. Tout est synchrone : à lancer hors du fil de l'interface.
Les exemples ci-dessous sont compilés par `cargo test -p coeur`.

## Règles d'usage
1. Au démarrage, pour chaque Content : `reprendre(...)`, puis `Sauvegardes::purger`. Avant tout inventaire.
2. Un inventaire avec des `problemes` ne se compare pas : `comparer` et `composer` rendent la première erreur. Un fichier illisible ne passe jamais pour un fichier supprimé.
3. Version publiée hors outil, ou jamais comparée : passer `base = None` à `comparer`. L'état est alors `a_trancher`. Jamais comparée : `Comparaison::dater` sert ensuite des dates pour trancher les ajouts et conseiller le reste.
4. `Suivi::nouveau(&progression, &annule)` : octets faits et total, drapeau d'annulation. `Suivi::muet()` sinon. La progression est appelée depuis d'autres fils : elle doit être brève.
5. `Erreur::est_passagere()` : `fichier_ouvert` ou `dossier_change`, à réessayer après 2 s. Après un `dossier_change` pendant `gma::ecrire`, refaire l'inventaire ; s'il revient, `cache.vider()` d'abord.
6. Le dossier des sauvegardes et le GMA de travail sont hors du dossier du Content. `.recuperation` dans ce dossier appartient au cœur.

## Publier
```rust,no_run
use coeur::{comparer::Options, envoi::{composer, Selection}, etat::{Base, Cochage}, gma::{self, EnTete, Gma}};
use coeur::{parcours::{inventorier, Cache}, version::{EnLigne, Marque, Metadonnees, Publication}, Erreur, Resultat, Suivi};
use std::path::Path;

# fn envoyer_a_steam(_: &Path, _: &str) -> Resultat<u64> { Ok(0) }
fn publier(dossier: &Path, travail: &Path, cochage: &mut Cochage, en_ligne: EnLigne, suivi: Suivi) -> Resultat<()> {
    let (fichier_base, fichier_cache) = (travail.join("base.json"), travail.join("cache.json"));
    let base = Base::lire(&fichier_base)?.ok_or_else(|| Erreur::jamais_compare())?;

    let mut cache = Cache::ouvrir(&fichier_cache, dossier);
    let inventaire = inventorier(dossier, &mut cache, suivi)?;
    cache.enregistrer()?;

    let selection = Selection { chemins: None, cochage, exclure: &[] };
    let composition = composer(&base.fichiers, &inventaire, selection, Options { exclure_inutiles: true })?;
    if composition.est_vide() {
        return Err(Erreur::rien_a_publier());
    }
    composition.verifier_taille("Lampe")?;

    let telecharge = match composition.gma_en_ligne_requis() {
        true => Some(Gma::ouvrir(&travail.join("en_ligne.gma"))?),
        false => None,
    };
    let entrees = composition.entrees(&inventaire, telecharge.as_ref())?;
    let en_tete = EnTete { titre: "Lampe".into(), auteur: "Omar".into(), date: 1_798_300_000, genre: "tool".into() };
    let ecrit = gma::ecrire(&travail.join("envoi/5.gma"), &en_tete, &entrees, suivi)?;

    let metadonnees = Metadonnees::suivantes(en_ligne, Some(&base), Publication {
        steam_id: "76561202255230000", auteur: "Omar", date: 1_798_300_000,
        note: "Nouvelles icônes", comptes: composition.comptes(), fichiers: &ecrit.fichiers,
    });
    let maj_le = envoyer_a_steam(&ecrit.chemin, &metadonnees.ecrire())?;

    Base::nouvelle(metadonnees.version, maj_le, ecrit.fichiers)
        .avec_marque(Some(Marque::de(Some(&metadonnees))))
        .enregistrer(&fichier_base)?;
    composition.retenir(cochage);
    Ok(())
}
```

- Un fichier décoché garde sa version en ligne : il faut alors le GMA téléchargé (`gma_en_ligne_requis`).
- La base est la liste publiée, pas celle du dossier.
- Steam date à la seconde : la marque distingue deux versions de la même date.

## Récupérer
```rust,no_run
use coeur::{comparer::{comparer, Options, Reponse}, etat::Base, gma::Gma, parcours::{inventorier, Cache}};
use coeur::{recuperer::{recuperer, Recuperation}, sauvegardes::Sauvegardes, types::Choix, Resultat, Suivi};
use std::path::Path;

fn recevoir(dossier: &Path, travail: &Path, telecharge: &Path, choix: &[Choix], suivi: Suivi) -> Resultat<()> {
    let fichier_base = travail.join("base.json");
    let base = Base::lire(&fichier_base)?;
    let gma = Gma::ouvrir(telecharge)?;
    let inventaire = inventorier(dossier, &mut Cache::ouvrir(&travail.join("cache.json"), dossier), suivi)?;
    let ancienne = base.as_ref().map(|b| b.fichiers.as_slice());
    let comparaison = comparer(ancienne, &inventaire, Some(gma.fichiers()), Options::default())?;

    let bilan = recuperer(Recuperation {
        id: "123456", nom: "Murs, toits",
        inventaire: &inventaire, comparaison: &comparaison, reponse: Reponse::Choix(choix), gma: &gma,
        version: 14, maj_le: 1_798_300_000, marque: None, version_avant: base.as_ref().map(|b| b.version),
        sauvegardes: &Sauvegardes::dans(&travail.join("sauvegardes")), fichier_base: &fichier_base,
    }, suivi)?;
    println!("{} modifiés, copies dans {:?}", bilan.modifies, bilan.sauvegarde);
    Ok(())
}
```

S'il manque un choix, `recuperer` rend l'erreur `conflit` et n'écrit rien.
`Reponse` :
- `Choix(&[Choix])` : prend ce qui a changé en ligne, garde ce qui a changé ici. Un choix par conflit, valable pour tout le modèle. Un choix `leur` sur un fichier sans conflit le reprend en ligne. Sur un dossier vide, tout est repris sans question.
- `GarderDossier` : la version en ligne devient la base, rien n'est écrit dans le dossier. Les fichiers seulement en ligne deviennent des suppressions décochées.
- `PrendreEnLigne` : prend tout ce qui est en ligne. Un fichier qui n'existe que dans le dossier y reste.

`comparaison.base_evidente()` : les deux côtés sont d'accord, `recuperer` n'écrira que la base. À faire sans demander.

## Signatures
| Module | Contenu |
|---|---|
| `types`, `erreur` | Types du contrat ; `Fichier { chemin, taille, crc }`, `Contenu { taille, crc }` ; `Erreur { code, valeurs, technique, chemin, action }`, `Action`, `CODES` (tous les codes, leurs valeurs, leur bouton) |
| `langue` | `Langue::{choisir, nommee, toutes, code, phrase, simple, nombre, taille}`, `valeurs([...])`, `variables(modele)`. Les phrases sont dans `langues/<code>/moteur.json` |
| `regles` | `classer(chemin) -> Classe` (`Accepte`, `Inutile`, `Ignore`, `Interdit`), `groupe(chemin)`, `cle(chemin)`, `verifier_chemin -> Result<(), Refus>`, `LIMITE` |
| `exclusions` | `Exclusions` : la liste `ignore` d'`addon.json`, lue par `parcourir` et gardee dans `Parcours` et `Inventaire`. `visent(chemin) -> bool`. Un fichier exclu n'est pas dans `suivis`, donc ne part jamais ; `comparer` le montre comme une suppression s'il est en ligne (`Ecart.exclu`), et `planifier` ne l'ecrit jamais |
| `parcours` | `parcourir(dossier) -> Parcours` (sans lire les contenus), `inventorier(dossier, &mut Cache, Suivi) -> Inventaire { suivis, interdits, problemes, exclusions, relus }`, `Cache::{ouvrir, enregistrer, vider, en_memoire}` |
| `comparer` | `comparer(base, &inventaire, en_ligne, Options) -> Comparaison` ; `en_ligne = None` : pas encore téléchargée |
| `Comparaison` | `etat(&cochage)`, `comptes(&cochage) -> Comptes { a_publier, decoches, a_recuperer, conflits }`, `changements(id, &cochage, langue) -> Changements`, `base_evidente()`, `planifier(reponse)` (simulation), `ecarts` |
| `etat` | `Base::{nouvelle, avec_marque, est_la_version, lire, enregistrer}` ; `Cochage::{cocher, choix, oublier}`, à enregistrer tel quel en JSON |
| `envoi` | `composer(base, &inventaire, Selection, Options) -> Composition { pieces, partent, restent }` ; `gma_en_ligne_requis`, `entrees`, `comptes`, `taille`, `verifier_taille`, `est_vide`, `retenir`. Première publication : base `&[]` |
| `doublons` | `chercher(miens, &[autres]) -> Vec<Trouve { fichier, genre, ailleurs }>` : la seule recherche de doublons, pour une collection comme pour le rapport ; `retirer(&Retrait, Suivi)` sort ces fichiers du dossier, avec une sauvegarde de motif `Retrait`. Une coupure se reprend comme une récupération |
| `controle` | `controler(id, &base.fichiers, &inventaire, &composition, &[AutreContent]) -> Rapport` |
| `gma` | `ecrire(destination, &EnTete, &[Entree], Suivi) -> GmaEcrit` ; `Source::{Disque, Gma}` ; `Gma::{ouvrir, fichiers, trouver, lire, extraire, verifier, crc_final_juste, source, est_identique}` |
| `recuperer` | `recuperer(Recuperation, Suivi) -> Bilan` ; `reprendre(dossier, &sauvegardes, fichier_base) -> Reprise::{Rien, Terminee, Annulee}` |
| `sauvegardes` | `Sauvegardes::dans(racine)` ; `liste(id)`, `restaurer(&sauvegarde, &inventaire, chemins, Suivi)`, `purger(jours)` (0 : garde tout) |
| `version` | `Metadonnees::{lire, ecrire, suivantes}`, `hors_outil(metadonnees, maj_le, empreinte_du_gma)`, `Marque`, `numero_en_ligne`, `historique -> Vec<Version>`, `empreinte(&[Fichier])` |
| `note` | `proposer(&[Changement], langue) -> String`, d'après les fichiers cochés |
| `apercu` | `apercevoir(chemin, Lieu::Disque(&chemin_complet) ou Lieu::Gma(&gma)) -> Apercu::{Image { octets, mime, largeur, hauteur, format }, Texture { largeur, hauteur, format } (format non décodé), Texte { texte, complet }, Son { format, duree, frequence, onde }, Modele { version, materiaux }, Aucun}`. Les fichiers sont lus comme s'ils étaient piégés : tailles et positions vérifiées, tests avec des fichiers coupés et abîmés |
| `vignettes` | `candidates(fichiers) -> Vec<Texture>` : les textures à regarder, sans rien lire ; `choisir(textures, lire) -> (prises, ecartees)` ; `Vignette::{lire(chemin, lieu), avis, ressemble, png}` |
| `garde` | `arreter_sur_panique()` au début du programme ; `essayer(decodeur)` laisse passer la panique d'une bibliothèque d'images ou de sons, et elle seule |

## Codes d'erreur
La liste complète, avec les valeurs, est dans `docs/CONTRAT.md`. Une erreur ne contient aucune phrase : `erreur.titre(langue)` et `erreur.detail(langue)` les lisent. `technique` est en anglais. Un code nouveau va dans `CODES`, dans le contrat et dans chaque `moteur.json` ; un test le vérifie.
À savoir :
| Code | Quand |
|---|---|
| `conflit` | il manque un choix ; la tâche finit en `bloque` |
| `annule` | annulation demandée, rien n'a changé |
| `collision_casse`, `lien`, `nom_…` | le dossier contient deux noms égaux, un raccourci, ou un nom refusé |
| `chemin_dangereux` | le GMA en ligne contient un chemin qui sort du dossier ou que Windows réinterprète |
| `suivi_abime`, `outil_ancien` | base illisible (la traiter comme absente), ou écrite par un outil plus récent |
| `reprise_necessaire`, `deja_en_cours` | appeler `reprendre`, ou une autre fenêtre travaille sur ce dossier |
| `retour_incomplet…` | échec, et le retour arrière a échoué aussi ; `reprendre` le refera |
| `reprise_impossible` | journal ou sauvegardes disparus ; comparer, puis récupérer |
| `apercu_impossible` | image abîmée ou format non géré |

## À savoir
- Chemins : minuscules, accents compris (`É` devient `é`), comme Windows les compare.
- `t` des métadonnées : prendre l'heure de Steam. Au-delà de 30 min d'écart avec `majLe`, la version passe pour « hors outil » tant que l'empreinte du GMA téléchargé ne prouve pas le contraire.
- Mesures : `cargo run --release -p coeur --example banc -- <dossier> 15000 2000 [--froid]`. `--froid` vide le cache disque de Linux avant chaque mesure et demande les droits root.

## Pourquoi c'est fait ainsi

### Un verrou (`Verrou`)
Il est rendu, puis le fichier est fermé. Fermer ne suffit pas : Windows rend alors le verrou quand il peut, et sous Linux un programme en train de démarrer le garde un instant. Rouvrir aussitôt pourrait donner `deja_ouvert`.

### Appliquer une version (`application`)
Tout, ou rien, même après une coupure de courant :
1. les nouveaux fichiers se préparent dans `.recuperation/nouveaux`, sur le même disque ;
2. les anciens sont copiés dans les sauvegardes ;
3. le journal est écrit. Avant lui, le dossier n'a pas été touché. Après lui, l'opération sera finie ou annulée ;
4. chaque ancien fichier est écarté dans `.recuperation/anciens`, reconnu, puis le nouveau prend sa place sans rien écraser : un enregistrement de dernière seconde n'est jamais perdu. La base s'écrit à la fin ;
5. le journal est effacé. S'il ne peut pas l'être, il est marqué `finie`, sinon une reprise rejouerait l'opération.

- `gestes` : les suppressions d'abord. Le nouveau contenu du geste `n` est dans `nouveaux/n`.
- Une reprise impossible s'abandonne : chaque fichier du dossier est soit l'ancien, soit le nouveau, et une comparaison suffit.
- Pendant un retour arrière, un fichier changé entre-temps par quelqu'un d'autre reste.

### Lire le dossier (`parcours`)
- Un fichier modifié il y a moins de 3 s peut encore changer sans que sa date bouge (FAT compte par 2 s) : son empreinte n'est pas gardée en cache.
- Une empreinte se recalcule jusqu'à trois fois si le fichier bouge pendant la lecture, puis `dossier_change`.
- Sans date, un fichier passe pour tout juste modifié.

### Écrire sur le disque (`disque`)
- Les chemins sont absolus : Windows accepte alors plus de 260 caractères.
- Sous Windows, un antivirus ou l'indexation tient parfois un fichier quelques instants : renommer et supprimer insistent, un peu plus de 400 ms en tout.
- `placer` se sert d'un lien, puis retire l'ancien nom : rien n'est jamais écrasé. Un disque sans liens (exFAT, certains partages) garde un instant de risque.
- `coupure::point` : les endroits où les essais arrêtent le programme, comme une coupure de courant.

### Archives (`gma`)
- Le crc final n'est pas vérifié à la lecture : des outils répandus l'écrivent faux. `crc_final_juste` sert aux essais.
- De vieux outils écrivaient les accents sur un octet : le texte se lit alors octet par octet.
- L'écriture lit un lot pendant que le précédent s'écrit. Un petit fichier n'est jamais coupé entre deux lots.

### Règles de GMod (`regles`)
- La liste officielle garde l'ordre de Facepunch. `*` traverse les `/`, et un motif `!` annule les accords d'avant : le dernier motif qui correspond décide.
- Chaque motif finit par une extension écrite en clair. Seuls ceux de l'extension du fichier sont essayés, dans le même ordre. Un essai compare cette réponse à celle de la liste entière, sur 500 000 chemins.
- Plus bas que la racine, un point ne cache rien : GMod lit `materials/.atelier/eau.vtf`.
- Le plan et la vignette d'une map vont avec elle, pas ses textures de `materials/maps`.

### Comparer
- `classe` vient du parcours : un chemin du dossier n'est classé qu'une fois.
- Un modèle changé des deux côtés est un conflit entier, même si aucun fichier n'est commun.
- Un fichier exclu n'est jamais écrasé : le dossier a peut-être le sien sous ce nom.

### Versions (`version`, `etat`)
- Steam accepte 5 000 octets de métadonnées, sans doute zéro final compris : l'outil s'arrête à 4 900. Il retire les plus vieilles versions, en garde cinq, puis raccourcit les notes.
- Steam date à la seconde : la `Marque` distingue deux versions de la même date. Son `t` sert à retrouver une version dans l'historique d'une autre ; 0 veut dire « pas noté ».
- Changer le titre d'une page peut changer sa date chez Steam. Celle du GMA, plus ancienne, est alors la bonne.
- Les auteurs des cases (`Auteurs`) s'écrivent à part : un outil plus ancien lit toujours les cases.

### Aperçus et vignettes
- Rien n'est sûr dans un fichier venu d'ailleurs : une texture abîmée rend `None`, jamais une panique.
- L'alpha d'une texture sert souvent à autre chose que la transparence. Il n'est montré que dans `materials/vgui`.
- Une vignette lit l'en-tête de la texture, puis la seule petite taille qui suffit.
- Une texture se reconnaît à son nom : une par famille d'objets, puis par objet, puis le reste. Les reliefs, brillances et masques ne se montrent pas.
