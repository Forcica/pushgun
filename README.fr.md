# Pushgun

[English](README.md)

Pushgun publie et met à jour des Contents Garry's Mod sur le Workshop de Steam. Un Content est un dossier de modèles, de matériaux, de sons ou de maps.

Il compare ton dossier avec la version en ligne, montre ce qui a changé, et publie quand tu cliques. On peut être plusieurs sur le même Content : si quelqu'un a publié avant toi, Pushgun le montre et tu choisis ce que tu gardes.

Il est gratuit et son code est ouvert.

![La fenêtre principale : la liste des Contents, les fichiers changés, et les deux versions d'une texture](docs/images/main-window.png)

- **Voir avant de publier.** Les fichiers ajoutés, modifiés et supprimés, avec un aperçu des textures et des sons.
- **Les anciens fichiers sont gardés.** Un fichier remplacé ou retiré de ton dossier est gardé à part, 30 jours sauf si tu changes ce réglage.
- **Trouver les doublons.** Donne le lien d'une collection : Pushgun trouve les fichiers qui sont déjà dans un autre Content.
- **Gérer beaucoup de Contents.** Publier et télécharger plusieurs Contents d'un coup.
- **Tu viens de gmpublisher ?** Pushgun retrouve les dossiers que tu y utilises déjà.

| Publier plusieurs Contents | Trouver les doublons |
|---|---|
| ![Une fenêtre liste les Contents à publier et à télécharger](docs/images/publish-several.png) | ![Une liste de fichiers déjà présents dans un autre Content](docs/images/duplicates.png) |

Les images sont en anglais, le logiciel existe aussi en français.

## Installer

Il faut Windows (64 bits), Steam, et un compte Steam qui possède Garry's Mod.

1. Ouvre la [page des versions](https://github.com/Forcica/pushgun/releases). C'est la seule adresse officielle pour télécharger Pushgun.
2. Télécharge le fichier qui finit par `_x64-setup.exe`, et ouvre-le.
   `SHA256SUMS.txt` permet de vérifier le fichier. Celui qui finit par `_portable.zip` s'utilise sans installation.

**Windows affiche un avertissement bleu ?** « Windows a protégé votre ordinateur » apparaît parce que le programme n'a pas de certificat Windows, qui est payant. Si le fichier vient de la page des versions ci-dessus, clique sur « Informations complémentaires », puis « Exécuter quand même ».

Pushgun cherche une nouvelle version sur GitHub quand il s'ouvre, puis une fois par jour, et la propose. Rien ne s'installe sans ton clic. Cette recherche se coupe dans « Réglages ».

**Mettre à jour à la main :** télécharge la nouvelle version et installe-la par-dessus l'ancienne. Tes réglages restent.

**Désinstaller :** passe par « Applications installées » dans les paramètres de Windows. Tes Contents ne sont jamais touchés.

## Premiers pas

1. Ouvre Steam, puis Pushgun.
2. Clique sur « Choisir un dossier » et prends le dossier qui contient tes Contents. Pushgun reconnaît ceux qui sont déjà en ligne.
3. Choisis un Content. Lis la liste des changements, décoche ce que tu veux garder pour toi, écris une courte note, et clique sur « Publier ».

Pour publier un nouveau Content : **+**, puis « Publier un nouveau Content ».

Pour regarder sans aucun risque, appuie sur Windows + R et colle `%LOCALAPPDATA%\Pushgun\Pushgun.exe --demo` : des Contents inventés, un faux Workshop, et rien ne sort de ton PC.

**Steam dit que tu joues à Garry's Mod ?** C'est normal pendant que Pushgun parle au Workshop, et environ une minute après. Attends la fin avant de lancer le jeu.

## Brancher un assistant (MCP)

Un autre programme de ton PC peut se servir de Pushgun pour toi, s'il parle MCP. C'est arrêté tant que tu ne l'actives pas.

1. Dans Pushgun : « Réglages », puis « Assistant (MCP) ». Choisis ce qu'il peut faire : « Regarder », « Demander » (chaque action attend ton clic) ou « Autoriser » (sans ton clic, seulement dans les Contents que tu coches).
2. Clique sur « Copier la configuration », et colle-la dans les réglages MCP de ton assistant.
3. Relance ton assistant. Une bande dans Pushgun montre qu'il est connecté, avec un bouton pour le couper.

Certaines actions demandent toujours ton clic, comme créer un Content ou retirer beaucoup de fichiers. Les outils sont listés dans [docs/MCP.md](docs/MCP.md).

## Ce qui part en ligne

- Sur le Workshop : tes fichiers, ta note, et un court historique des versions, avec le nom Steam et le SteamID de la personne qui a publié.
- Sur Discord : une annonce, seulement si tu donnes l'adresse d'un webhook, ou si la personne qui gère le Content partage la sienne avec les contributeurs. La ligne au-dessus du bouton Publier le dit.
- Avec ce partage : une copie chiffrée de l'adresse du webhook dans la fiche du Content sur le Workshop, une par contributeur. Seul leur Pushgun peut l'ouvrir. La fiche contient aussi leur SteamID et une clé publique.
- Rien d'autre. Il n'y a ni compte Pushgun, ni statistiques d'utilisation.

Pour chercher une nouvelle version, Pushgun lit une page sur GitHub. GitHub voit ton adresse internet, comme pour n'importe quelle page.

Pushgun ne demande jamais ton mot de passe Steam : il passe par Steam, déjà ouvert sur ton PC. Il ne peut pas supprimer une page du Workshop.

## Traduire

Pushgun parle anglais et français. Tous ses textes sont dans [`langues/`](langues). [CONTRIBUTING.md](CONTRIBUTING.md) explique comment corriger une phrase ou ajouter une langue.

## Signaler un problème

[Ouvre un signalement](https://github.com/Forcica/pushgun/issues/new/choose), en français ou en anglais. Pour un problème de sécurité, lis d'abord [SECURITY.md](SECURITY.md).

## Licence

Copyright (C) 2026 Forcica. [GPL-3.0](LICENSE), avec les clauses de [NOTICE.md](NOTICE.md) : garder le nom de l'auteur, dire clairement qu'une version modifiée est modifiée, et lui donner un autre nom et une autre icône.
Les composants dont Pushgun se sert gardent leur propre licence : [THIRD-PARTY-LICENSES.txt](THIRD-PARTY-LICENSES.txt).

Pushgun est un outil indépendant. Il n'est ni fait, ni approuvé, ni soutenu par Valve, Facepunch Studios ou Physgun. Steam et Garry's Mod appartiennent à leurs propriétaires.
