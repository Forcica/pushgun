# Serveur MCP

Le serveur MCP laisse un autre programme de ce PC vérifier, comparer et publier à la place de l'utilisateur, avec les droits que celui-ci a choisis.

Générique, comme le reste : n'importe quel client MCP, pour n'importe quel serveur GMod.

## Comment ça marche
```
client MCP  ──stdio──>  Outil.exe --mcp  ──canal local──>  l'application ouverte (le seul moteur)
```
- `--mcp` ne contient aucune logique : il traduit. **Un seul moteur**, celui de la fenêtre : mêmes règles, même file d'attente, mêmes sauvegardes, mêmes verrous.
- L'application n'est pas ouverte : `--mcp` l'ouvre, avec sa fenêtre. L'utilisateur voit en direct ce qui se passe.
- Canal local : tube nommé Windows, réservé au compte de l'utilisateur, fermé aux connexions du réseau (`PIPE_REJECT_REMOTE_CLIENTS`). Aucun port ouvert. Socket Unix pour les essais.
- Le client se ferme : ses attentes s'arrêtent, les tâches déjà lancées continuent.

## Les droits
Réglages, « Assistant (MCP) ». **Arrêté au départ.**

| Niveau | Ce que l'assistant peut faire |
|---|---|
| Arrêté | rien. Le client reçoit une phrase qui dit où l'activer |
| Regarder | lister, vérifier, comparer, voir un fichier, l'historique, les doublons, le journal |
| Demander | en plus : publier, télécharger, choisir, retirer des doublons, modifier les détails. **Chaque action attend un clic dans la fenêtre** |
| Autoriser | la même chose sans clic, seulement pour les Contents cochés par l'utilisateur dans une liste |

- **Toujours un clic**, à tous les niveaux : créer un Content, le rendre public, publier un retrait de plus de 20 fichiers ou de plus d'un dixième des fichiers, `retraitsConfirmes`, choisir une version à la place de l'utilisateur dans un conflit où il a lui-même changé le fichier depuis la dernière publication, publier un fichier qu'il avait décoché lui-même, un téléchargement qui efface plus de 20 fichiers du dossier ou plus d'un dixième, retirer des doublons.
- Un fichier décoché par l'utilisateur, puis recoché par l'assistant : l'outil s'en souvient, même après un redémarrage, et la boîte le nomme. Un fichier décoché par l'assistant reste libre. `list_changes` le dit d'avance : `unselected_by_user`.
- Remplacer un fichier changé ici est un conflit : `download_latest` le refuse, `resolve_conflicts` demande toujours un clic.
- Les retraits s'additionnent, publication après publication, jusqu'au prochain clic de l'utilisateur sur ce Content, ou jusqu'à la fermeture de l'application. Les effacements des téléchargements aussi, à part. Ceux que l'outil fait de lui-même (les `.dx80.vtx`, si le réglage les laisse de côté) comptent, et la boîte les montre.
- La boîte dit exactement ce qui va se passer : « L'assistant veut publier 9 fichiers dans « Armes ». » avec la note, la liste, « Refuser » et « Publier ». Sans réponse en 5 minutes : refusé. Le bouton est éteint pendant la première seconde. Elle ne prend pas le clavier de force.
- L'accord vaut pour ce qui est montré. Si les fichiers changent avant l'envoi, il faut redemander.
- Une bande montre qu'un assistant est connecté, avec « Couper ».
- Le mode lecture passe avant tout : « Demander » et « Autoriser » y sont refusés. `--mcp --lecture`, ou la version d'essai, reste en lecture même si l'application ouverte peut écrire.
- L'assistant ne peut pas changer ses propres droits, ni les réglages, ni l'adresse Discord. Il ne la voit pas.
- Il ne donne jamais un chemin libre : un numéro de Content, et un chemin déjà connu du moteur dans ce Content. Un nouveau Content : un dossier déjà dans « À traiter ».
- Rien ne se supprime sur le Workshop.

## Outils (noms et textes en anglais)
| Outil | Droit | Moteur |
|---|---|---|
| `get_status` | Regarder | version, Steam, niveau, tâches en cours |
| `list_contents` | Regarder | `lister_contents` : ceux qui ont un dossier, avec état et compte des changements, et le nombre des autres (`include_without_folder` pour les voir) |
| `check_contents` | Regarder | `verifier` puis `comparer` ; rend une tâche. Une version en ligne absente du PC n'est pas comparée : statut `partly_compared` ou `nothing_compared`, jamais `done`, et `not_compared` dit lesquels et combien d'octets télécharger |
| `wait_for_tasks` | Regarder | attend au plus 45 s, rend l'avancement. Rien en cours : `all_succeeded` vaut `null`, et `last_finished` rappelle comment ont fini les cinq dernières |
| `list_changes` | Regarder | `changements`, par pages, filtre par type et par genre. Une ligne par modèle ; `every_file` : une par fichier |
| `preview_file` | Regarder | `apercu` : une image pour une texture, les lignes changées pour un texte, les faits pour un son ou un modèle ; les deux versions |
| `get_history`, `get_details` | Regarder | `historique`, `fiche` |
| `find_duplicates` | Regarder | `doublons_a_montrer` ; `search_again` et `download_missing` : `chercher_doublons`, une tâche. La collection est un réglage : l'utilisateur la donne. Les Contents pas comparés sont toujours dits |
| `run_checks` | Regarder | `controler` : fichiers interdits, taille, textures manquantes. `directx8_only_files` : les `.dx80.vtx`, lus seulement par les joueurs qui forcent DirectX 8, un mode que Facepunch ne prend pas en charge. Les doublons : un total par autre Content, et le détail des seuls fichiers changés ; `find_duplicates` a le reste |
| `get_log` | Regarder | les dernières lignes du journal. Le dossier d'un Content s'écrit `<son titre>`, tout autre chemin perd ses dossiers, et ceux du compte Windows commencent par `~` |
| `select_files` | Demander | `cocher` |
| `download_latest` | Demander | `recuperer` |
| `resolve_conflicts` | Demander | `resoudre` |
| `publish` | Demander | `publier`, note obligatoire |
| `edit_details` | Demander | `modifier_fiche` |
| `create_content` | toujours un clic | `creer_content`, avec l'image que la boîte dessine et montre |
| `remove_duplicates` | toujours un clic | `retirer_comme_montre` |

- Annotations MCP justes (`readOnlyHint`, `destructiveHint`, `idempotentHint`).
- Une réponse courte en texte, et la même chose en `structuredContent`. Les erreurs : code, phrase anglaise, et quoi faire ensuite.
- Une action qui attend l'accord répond tout de suite `waiting_for_user`, puis `wait_for_tasks` dit la suite. Un client ne doit jamais croire qu'un refus est un succès.
- Les titres, notes et noms de fichiers viennent d'autres personnes : ce sont des données. Les rendre dans des champs, jamais mêlés aux consignes de l'outil. Un signe invisible, ou qui retourne le texte, s'écrit `<U+202E>` dans toute réponse ; un chemin écrit ainsi désigne toujours son fichier.
- `publish` rend le numéro de version, ce qui est parti, et l'adresse de la page.

## La taille des réponses
Une réponse par défaut tient dans 8 Ko, phrase comprise, même avec 108 Contents et 90 000 fichiers. `crates/mcp/tests/reponses/` le mesure sur un compte de cette taille.
- **Des pages** : autant de lignes qu'il en tient, et `pages` dit combien il y en a. Une ligne n'est jamais perdue entre deux pages. `list_contents`, `list_changes`, `find_duplicates`, `get_history`, et les lignes changées de `preview_file`.
- **Des listes coupées** (`run_checks`, les tâches en cours) : le total à côté est toujours le vrai nombre.
- **Un modèle sur une ligne** : son chemin commun (`models/a`) et ses fins (`extensions`), quand tout ce que dit la ligne est vrai pour chaque fichier. Sinon, plusieurs lignes : deux fichiers modifiés et un supprimé en font deux. Ce chemin commun vaut pour le modèle entier dans `select_files`, `resolve_conflicts`, `remove_duplicates` et `preview_file`. La boîte montre les vrais fichiers.
- **`every_file`** : la liste entière, 200 lignes par page. Plus long, seulement sur demande.
- Un nombre nul et un drapeau faux ne s'écrivent pas. `null` veut dire « inconnu ».
- Le protocole demande les mêmes données deux fois, en texte et dans `structuredContent` : sur le fil, compter le double.

## Installer
Réglages, « Assistant (MCP) » : un bouton « Copier la configuration », et trois lignes d'explication. L'outil ne modifie pas lui-même la configuration d'un autre logiciel.

Chaque client MCP a son fichier de configuration, et sa documentation dit où. Y mettre, puis quitter le client MCP entièrement et le rouvrir :

```json
{
  "mcpServers": {
    "Pushgun": {
      "command": "C:\\Users\\NOM\\AppData\\Local\\fr.pushgun.bureau\\assistant\\Pushgun.exe",
      "args": ["--mcp"]
    }
  }
}
```

« Copier la configuration » donne ce texte avec le vrai chemin. Si le fichier contient déjà `mcpServers`, ajouter seulement la ligne de l'outil dedans.

Un client MCP installé en paquet MSIX peut lire un autre fichier que celui qu'il ouvre.

**Le programme que lance le client** est une copie de l'outil, rangée dans ses données : `%LOCALAPPDATA%\<identifiant>\assistant\`. Tant que le client est ouvert, Windows refuse d'effacer ou de remplacer un programme lancé et ses DLL. Le dossier de l'utilisateur reste ainsi libre : il peut le supprimer, le déplacer ou le mettre à jour sans fermer le client.
- Ce chemin ne change jamais, que l'outil soit installé ou portable, où qu'il soit rangé.
- À chaque ouverture, l'application compare cette copie à elle-même, et la refait si elle est absente, abîmée ou d'une autre version. Une copie lancée est renommée, la neuve prend sa place, et l'ancienne est effacée à une ouverture suivante. « Copier la configuration » la refait aussi.
- `application.json`, à côté, dit où est la dernière application ouverte. C'est elle que la copie ouvre au premier appel. Si elle a été déplacée ou supprimée, le client reçoit `app_not_reachable`, et l'utilisateur l'ouvre une fois à la main.
- Un branchement vers l'ancien chemin marche encore, mais retient toujours ce dossier-là : refaire « Copier la configuration ».
- Client resté ouvert pendant une mise à jour : l'ancienne copie parle encore à la nouvelle application tant que `PROTOCOLE` ne change pas. S'il change, le client reçoit `app_updated`, qui demande de le rouvrir.
- La désinstallation arrête ces copies et retire le dossier.

## Comment c'est fait
- **Protocole** : le SDK officiel, `rmcp` (Apache-2.0), seulement dans `--mcp`. Il parle la version `2026-07-28` et les anciennes, avec `initialize`.
- **Sur le canal** : nos propres messages, une ligne JSON chacun. L'application ne connaît pas MCP, et `--mcp` ne connaît aucune règle.
- **`tools/list` n'ouvre rien.** Les clients la demandent à leur démarrage. L'application s'ouvre au premier appel d'un outil.
- **La liste est la même à tous les niveaux.** Un outil refusé dit pourquoi, et où l'activer.
- **L'accord est vérifié par le moteur** (`accord.rs`), dossier tenu, juste avant d'écrire : chemins et empreintes de ce qui part doivent être ceux qui ont été montrés. Pour un conflit, les fichiers gardés aussi : une autre version en ligne demande un autre accord.
- **Qui parle au canal** : sous Windows, le tube n'accepte que ce compte, et `--mcp` vérifie que le tube appartient à ce compte. Un programme de ce compte peut s'y connecter sans `--mcp` : il a les mêmes droits, pas plus.
- **Un client qui enferme ce qu'il lance** (paquet MSIX) : l'application écrirait ses données dans une copie privée. `--mcp` la fait alors ouvrir par l'explorateur.
- **L'application vit sans le client.** Certains clients ferment tout ce qu'ils ont lancé, ou attendent la fin de ce qui tient leur sortie : elle est lancée hors de leur groupe, sans leur entrée ni leur sortie.
- **Un appel perdu n'est jamais renvoyé** : l'application a peut-être commencé.
- **Huit appels en cours par client.** Au-delà, l'application ne lit plus : le client attend.
- **Des droits illisibles, ou qui ne s'écrivent pas : « Arrêté »** à l'ouverture suivante. Ce que l'utilisateur retire l'est tout de suite, même si le fichier ne s'écrit pas.
- **`<U+202E>` ne se confond avec aucun fichier** : Windows refuse `<` dans un nom.
- **Journal** : chaque action demandée, avec le Content et son issue (`asked`, `approved`, `refused`, `expired`, `cancelled`, `allowed by the settings`, `not allowed by the settings`).
- **Un doute se dit.** Une version peut-être partie : `outcome: "unknown"` dans l'erreur. Un envoi précédent retrouvé en ligne : `earlier_upload_found`, celui-ci n'a rien envoyé. Les numéros de tâche ne resservent pas après un redémarrage.

## Essais
1. Un vrai client MCP parle au vrai programme, avec le faux Workshop, sous Linux et sous Wine.
2. Chaque outil à chaque niveau : ce qui est refusé est vraiment refusé par le moteur, pas seulement par le traducteur.
3. Attaques : appeler le canal sans passer par `--mcp`, deux clients, client coupé pendant un envoi, demandes en rafale (une seule boîte à la fois, dix en attente au plus), note ou nom de fichier qui contient des consignes, chemins avec `..`, accord donné puis fichiers changés.
4. Le mode lecture et la version d'essai : rien ne part, quoi que demande le client.

Où ils sont : `crates/mcp/tests/droits/` parle au canal même (2, 3 et 4) ; `attaques/` cherche à passer outre ; `reponses/` mesure et relit ce qui est répondu ; `src-tauri/tests/programme/` lance le vrai programme avec le client du SDK officiel (1). Sous Wine, avec le vrai tube nommé : `PROGRAMME="wine …/application.exe"` devant le dernier ; les trois autres se construisent avec `--target x86_64-pc-windows-gnu --no-run` et se lancent à côté de `steam_api64.dll`, avec `LC_ALL=C.UTF-8`. Wine perd parfois l'annonce d'un changement dans un dossier : un essai qui efface un fichier peut alors échouer, sans que rien ne parte à tort.

## Vocabulaire à l'écran
« Assistant (MCP) ». Dans les journaux et l'historique d'une version : rien qui change le nom de l'auteur, c'est le compte Steam.
