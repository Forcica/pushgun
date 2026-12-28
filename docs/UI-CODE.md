# Interface : où est chaque chose

Le code n'a pas de commentaires, sauf des séparateurs de catégories. Ce qu'un nom ne peut pas dire est ici.

## Les dossiers de `ui/src`
| Dossier | Ce qu'il contient |
|---|---|
| `haut/`, `gauche/`, `milieu/`, `droite/` | Les quatre zones de la fenêtre |
| `milieu/changements/`, `milieu/doublons/`, `milieu/agir/` | Les deux grandes listes, et le bas de la colonne : un composant par situation |
| `boites/`, `boites/reglages/`, `boites/accord/` | Les boîtes. `accord/` : la demande d'un assistant |
| `composants/` | Ce qui sert dans plusieurs zones |
| `lib/application.svelte.ts` | `app` : le démarrage, les réglages, les boîtes. Le reste est dans `lib/application/`, une classe par sujet : `contents`, `lectures`, `dossiers`, `envois`, `taches`, `verification`, `anti-doublon` |
| `lib/moteur.ts` | Tout ce que l'écran demande au moteur. `moteur-tauri.ts` le vrai, `demo/` le faux |
| `lib/types.ts` | Les types du contrat, les mêmes que ceux du Rust |
| `lib/textes.ts`, `formats.ts` | Les phrases qui dépendent d'un état, puis les nombres, les tailles et les dates |
| `styles/` | `couleurs`, `base`, `controles`, `blocs`, `attente`, dans cet ordre |

`ui/tests` : un fichier par sujet. `base.ts` ouvre la page et refuse toute erreur de la console, `outils.ts` trouve les éléments, `gestes.ts` enchaîne des clics, `vues.ts` nomme chaque écran.

## Les mots du code
| Mot | Ce que c'est |
|---|---|
| `Content` | Ce que le moteur envoie |
| `Ligne` | Un Content dans la colonne de gauche, ou un dossier pas encore reconnu (`lien`) |
| `Asset` | Une ligne de la liste du milieu : un fichier, ou tous les fichiers d'un modèle |
| `Difference` | Un asset changé des deux côtés |
| `Situation` | Ce qui décide du bas de la colonne du milieu |
| `mien`, `leur` | La version du dossier, la version en ligne |

## Pièges
**L'état**
- `Changement.coche` est changé sur place, dans la liste gardée. `app.lectures.tour` prévient l'écran : tout calcul qui lit une case commence par `void app.lectures.tour`.
- `lectures.charger()` recommence si une case a changé pendant la lecture. Sinon, la réponse, plus ancienne, la remettrait.
- `app.relireReglages()` recommence de la même façon si un réglage a changé.
- `ParContent` crée l'état d'un Content à la première demande, dans `$effect.root`. Créé pendant un calcul, un état ne préviendrait pas ce calcul.
- Un événement arrivé pendant une commande est plus récent que sa réponse : `assistant` et `mise-a-jour` gardent l'événement.
- `taches.part()` ne recule jamais. `groupeDe()` ne regarde pas la tâche : une ligne ne bouge pas sous la souris.
- `contents` garde l'état d'avant tant que le moteur dit `verification`.

**Les listes**
- `ListeVirtuelle` ne crée que les lignes visibles. Une hauteur vient de `hauteurDe`, jamais du contenu.
- Les fichiers sont rangés par chemin une seule fois. Changer d'ordre trie cette liste, et deux fichiers égaux gardent l'ordre des chemins.

**Le focus et les clics**
- `focus.ts` rend le focus au voisin d'un élément qui disparaît. Pendant un clic, le focus passe par la page : le rendre tout de suite le volerait au champ visé.
- `Bouton` ignore le second clic d'un double clic. Il montre une attente seul si `onclick` rend une promesse.
- Dans une boîte ou un menu, une bulle doit être dedans : ils sont au-dessus de toute la page.
- La case « tout cocher » suit la liste, pas le clic : d'où `preventDefault()`.

**Les textes**
- Un nom venu de l'utilisateur porte `data-nom`. Les essais refusent tout autre texte écrit en dur.
- `formats.ts` garde ses formateurs `Intl` : en créer un coûte cher.
- En français, « il y a 3 h » s'écrit en style court. En anglais, « 3 hr. ago » se lit mal : style long.
- Les lettres arabes se touchent : l'image dessinée n'y change pas l'écart entre les lettres.
- Un canevas n'attend pas sa police : `imageParDefaut()` la charge avant de dessiner.

**Le dessin**
- `aria-busy` sur un bouton suffit pour montrer la flèche, après 0,15 s.
- Une image de moins plutôt qu'une moitié d'image : dans « À jour », celles qui ne tiennent pas passent à la ligne, cachées.
- Le nom du fichier disparaît le premier sous l'aperçu quand la place manque : il est aussi dans la liste.
