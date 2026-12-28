# Sortir une version

GitHub construit, signe et prépare tout. Il reste deux gestes à l'auteur : lancer « Sortie », puis essayer le brouillon et cliquer sur « Publish release ».

## 1. Une seule fois : la clé

Chaque mise à jour est signée. L'outil refuse tout fichier signé avec une autre clé que celle de `src-tauri/tauri.conf.json`. Un autre dépôt qui publie ses propres versions a donc besoin de sa propre clé.

1. `src-tauri/sortie/creer-la-cle.cmd` en fabrique une sous Windows, puis ouvre la page des secrets de GitHub. Ailleurs : `npx @tauri-apps/cli@2.13.1 signer generate -w <fichier>`.
2. La clé privée et son mot de passe vont dans les secrets de GitHub, sous les noms `TAURI_SIGNING_PRIVATE_KEY` et `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. Jamais dans le dépôt.
3. L'adresse du dépôt et la clé publique vont dans `src-tauri/tauri.conf.json` :
   ```json
   "updater": {
     "depot": "https://github.com/Forcica/pushgun",
     "pubkey": "<la clé publique>",
   ```
4. Dans un autre dépôt, changer aussi le nom `Forcica/pushgun` dans `creer-la-cle.cmd` et dans `.github/workflows/sortie.yml`.

Tant que `pubkey` est vide, l'outil ne cherche aucune mise à jour et ne contacte personne.

## 2. À chaque version

Exemple avec la 0.6.0.

1. Le même numéro à trois endroits : `version` dans `src-tauri/tauri.conf.json`, `version` dans `Cargo.toml`, et un titre `## 0.6.0` en haut de `CHANGELOG.md`, avec les nouveautés dessous. L'outil les montre telles quelles, en texte simple. `node src-tauri/sortie/versions.mjs` vérifie.
2. Si une bibliothèque a changé : `node src-tauri/sortie/mentions.mjs`.
3. Envoyer le code, et attendre que « Verifier » soit vert.
4. Sur GitHub : « Actions », « Sortie », « Run workflow », puis le bouton vert « Run workflow ». L'étiquette `v0.6.0` se pose toute seule à la publication.
5. Une demi-heure après, un brouillon attend dans « Releases ». Il contient :

| Fichier | Pour |
|---|---|
| `Pushgun_0.6.0_x64-setup.exe` | Installer |
| `Pushgun_0.6.0_portable.zip` | La version sans installation, et sa mise à jour |
| `latest.json` | Dire aux outils ouverts qu'une version existe. |
| `SHA256SUMS.txt` | Vérifier un téléchargement |

6. Télécharger l'installeur du brouillon, l'essayer, puis « Edit » et « Publish release ». Les outils ouverts la proposent dans la journée, les autres à leur prochaine ouverture.

Des numéros qui ne sont pas égaux arrêtent tout avant de construire. Une clé publique vide aussi : cette version ne pourrait jamais se mettre à jour. Pour retirer une mauvaise version : en publier une autre, avec un numéro plus grand. L'outil ne revient jamais en arrière.

## 3. Ce que fait GitHub

**`verifier.yml`**, à chaque envoi et à chaque demande de fusion. Sous Linux : versions, interface, licences, forme, clippy, tous les essais. Sous Windows : construction, essais des mises à jour avec de vrais programmes lancés, installation, installation par-dessus avec un assistant ouvert, désinstallation, et fabrication d'une clé jetable avec le fichier `.cmd`.

**`sortie.yml`**, au clic sur « Run workflow », seulement depuis `main` et dans le dépôt d'origine. Trois étapes séparées : vérifier les versions ; construire sous Windows, sans aucun secret ; signer et préparer le brouillon, sans rien construire.

- Les secrets n'existent que dans la dernière étape. Une demande de fusion ne lance que `verifier.yml`, qui n'en lit aucun et n'a que le droit de lire le code.
- Chaque action est désignée par son empreinte, pas par son nom de version. Toutes viennent de GitHub :

| Action | Version | Empreinte |
|---|---|---|
| `actions/checkout` | 7.0.1 | `3d3c42e5aac5ba805825da76410c181273ba90b1` |
| `actions/setup-node` | 7.2.0 | `8fccf151e3ba8038c300f83b40c8fd1e94f9c5ce` |
| `actions/cache` | 6.1.0 | `55cc8345863c7cc4c66a329aec7e433d2d1c52a9` |
| `actions/upload-artifact` | 7.0.2 | `cf430e030ddbb5b0abf93d22962f4752f3646cd9` |
| `actions/download-artifact` | 8.0.2 | `9000827ccba6bdab643e8b6fd33ac0654aef8333` |

- `steam_api64.dll` n'est pas dans le dépôt : `src-tauri/build.rs` la prend dans la bibliothèque `steamworks-sys`, et s'arrête si ce n'est pas exactement le fichier attendu. Quand cette bibliothèque change de version, vérifier la nouvelle DLL, puis mettre à jour les quatre constantes de `build.rs`.
- Les chemins de la machine de construction sont remplacés dans le programme, et la construction s'arrête s'il en reste un.
- Les versions de Rust, de l'outil de Tauri et de `cargo-deny` sont fixées aussi. La construction d'une version ne se sert d'aucun cache.

**MSVC, pas GNU.** GitHub construit avec le compilateur de Microsoft (`x86_64-pc-windows-msvc`), celui que Tauri conseille. Construire depuis Linux (`-gnu`) marche encore, pour essayer.

| | MSVC | GNU |
|---|---|---|
| `WebView2Loader.dll` | dans le programme | un fichier de plus à livrer |
| Bibliothèque C | dans le programme | `msvcrt.dll`, l'ancienne de Windows |
| Se construit | sous Windows | aussi depuis Linux |

## 4. Chez l'utilisateur

**L'installeur** pose l'outil dans `%LOCALAPPDATA%\<nom de l'outil>`, pour lui seul, sans droits d'administrateur. En français si Windows est en français, sinon en anglais. Il ne remplace jamais un outil ouvert ou en train de publier : il attend, ou demande de le fermer. Il regarde pour cela les verrous `verrou` et `steam/envoi.verrou` du dossier de données. Par-dessus une version plus ancienne, il la met à jour ; par-dessus une plus récente, il refuse. Un programme encore lancé par un assistant est renommé, pas arrêté.

**La désinstallation** arrête les assistants et laisse les réglages. Une case, vide au départ, propose de les effacer, et une question le confirme. Même alors, les dossiers des Contents et `<nom de l'outil> Backups` ne bougent pas, ni un Content que l'utilisateur aurait rangé dans les données. Les données d'un ancien nom de l'outil non plus : une réinstallation les reprendrait.

**La version portable** se sert des mêmes données que l'installée. Elle est reconnue parce qu'elle n'est pas là où l'installeur a posé l'outil.

**Une mise à jour** : l'outil lit `latest.json` sur GitHub, dix secondes après l'ouverture puis une fois par jour. GitHub voit donc une adresse internet, comme pour n'importe quelle page ; l'outil n'envoie rien d'autre. Le réglage « Chercher les mises à jour à l'ouverture » coupe cette recherche : aucune connexion alors, sauf à un clic. Après un clic, il télécharge, vérifie la signature et le numéro signé, attend que tout soit calme, et ferme son moteur. Puis :

- **installé** : l'installeur le remplace et le rouvre ;
- **portable** : la nouvelle version est posée entière dans `<Outil> <version>\`, à côté, et lancée une fois pour voir si elle s'ouvre sur ce PC. Ensuite seulement, les anciens fichiers y sont rangés et les neufs prennent leur place. L'outil se rouvre, puis efface ce dossier.

**Une coupure pendant l'échange portable** laisse toujours un programme entier. Le programme quitte sa place en premier et la retrouve en dernier, après ses DLL : s'il est là, tout ce qui l'entoure est de la même version. S'il n'y est pas, l'échange a été coupé pendant ces quelques millièmes de seconde, et `<Outil> <version>\` contient la nouvelle version complète : l'ouvrir finit l'échange.

**Un échange refusé par Windows** se défait : les neufs repartent, les anciens reviennent, avec les mêmes nouveaux essais que pour un Content quand un fichier est tenu quelques instants. L'ancien programme ne revient qu'avec ses DLL. Si tout n'est pas revenu, `<Outil> <version>\` reste, avec les anciens fichiers dans `avant\` : l'outil réessaie à chaque ouverture, et n'efface ce dossier qu'une fois tout en place, ou quand une autre version a pris la place du programme.

**Rien n'est rangé pendant un échange.** `Place` porte un verrou, pris de la préparation à la fin de l'échange. `ranger` passe son tour s'il est pris, et aussi pendant un téléchargement ou une installation.

**Les fichiers de la personne.** L'archive contient `fichiers.json` : la taille et le crc de chaque fichier de cette version. Un fichier du dossier n'est remplacé que s'il est exactement celui de la version d'avant, sauf le programme et ses DLL, remplacés dans tous les cas. Un texte qu'elle a modifié reste le sien. L'empreinte est vérifiée à la préparation, puis encore juste avant l'échange, et avant un retour en arrière.

**L'avertissement bleu de Windows** (SmartScreen) au premier lancement est autre chose : il disparaît avec un certificat payant, ou avec le temps. La clé d'ici n'y change rien.

## 5. Où c'est

| Où | Quoi |
|---|---|
| `src-tauri/tauri.conf.json`, `plugins.updater` | L'adresse du dépôt et la clé publique. Le seul endroit. |
| `src-tauri/src/mises_a_jour/` | `mod.rs` : chercher, télécharger, refuser. `bascule.rs` : l'échange de la version portable. `branchement.rs` : le lien avec le moteur, l'assistant et la fenêtre. |
| `src-tauri/src/relais.rs` | La copie que lancent les assistants (`docs/MCP.md`). |
| `Moteur::se_retirer` | Rien n'est en route, et plus rien ne peut commencer. |
| `crates/moteur/src/effacer.rs` | Effacer les réglages. |
| `src-tauri/installeur/crochets.nsh` | Ce que l'installeur fait en plus du modèle de Tauri. |
| `langues/<code>/installeur-<code>.nsh` | Ses phrases. |
| `src-tauri/installeur/cote.bmp` | L'image de côté, 164 × 314, sans transparence. |
| `src-tauri/sortie/` | `construire.sh`, `portable.mjs`, `zip.mjs`, `signer.mjs`, `preparer.mjs`, `versions.mjs`, `mentions.mjs`, `sans-chemin.mjs`, `essayer-l-installeur.ps1`, `creer-la-cle.cmd`. |

Trois arguments du programme, pour l'installeur et la mise à jour, jamais pour une personne : `--verifier-le-depart` s'arrête tout de suite sans erreur ; `--retirer-l-assistant` arrête et retire la copie des assistants ; `--effacer-les-reglages`.

`cargo test -p application` joue un faux GitHub sur ce PC, avec des clés qui naissent et meurent à chaque essai, et coupe l'échange portable à chaque instant.

**Essayer l'installeur sous Wine sans `wine32`** : celui de Tauri est en 32 bits. Dans `<cible>/release/nsis/x64/installer.nsi`, remplacer les deux `x86-unicode` par `amd64-unicode`, puis `makensis -INPUTCHARSET UTF8 installer.nsi`. Mêmes pages, mêmes gestes.
