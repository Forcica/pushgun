# Anti-doublon

Une collection réunit souvent les Contents de plusieurs personnes. Chacune vérifie ici que ses fichiers ne sont pas déjà dans un autre Content, et les retire du sien.

## À quoi ça sert
La personne n'a le droit de modifier que son Content. Elle ne connaît pas les autres. L'outil lit la collection, compare, montre les doublons, et les retire de **son** dossier. Il ne touche jamais aux autres Contents.

Générique : n'importe quelle collection du Workshop de Garry's Mod.

## Trois genres de doublons
| Genre | Ce que c'est | Ce qu'on propose |
|---|---|---|
| `identique` | même chemin, même contenu | coché. Le retirer ne change rien en jeu, tant que l'autre Content reste dans la collection |
| `different` | même chemin, contenu différent | décoché. Le jeu n'en charge qu'un des deux. On montre les deux, la personne choisit |
| `copie` | même contenu, autre chemin | décoché, rangé à part, seulement au-dessus de 100 Ko. Un modèle ou un matériau peut chercher le fichier à cet endroit : on le dit |

Un modèle (`.mdl`, `.vvd`, `.phy`, `.vtx`) se traite en entier. S'il n'est identique qu'en partie, il est `different`.

## Règles de sûreté
1. Retirer enlève le fichier du dossier et en garde une copie dans les sauvegardes, comme partout. Rien ne part en ligne sans Publier.
2. Juste avant de retirer, l'outil relit les deux fichiers. Le Content de l'autre est sur le PC : comparaison octet par octet. Sinon : taille et CRC de sa liste, à condition que sa page n'ait pas changé depuis.
3. **Deux personnes peuvent retirer le même fichier, chacune de son côté, et il disparaît du serveur.** Au moment de publier un retrait venu de l'anti-doublon, l'outil redemande la date de l'autre Content. S'il a changé, il vérifie que le fichier y est encore. S'il n'y est plus, ou si on ne peut pas le savoir, il le dit avant d'envoyer.
4. Un Content caché ou illisible n'est jamais compté comme « sans doublon ». On le nomme : « 2 Contents n'ont pas pu être lus. »
5. Le mode lecture cherche et montre, mais ne retire rien.
6. L'outil ne s'abonne à rien.

## Lire la collection
- Le lien accepte une adresse complète ou un numéro. Une collection dans une collection est lue aussi, sans boucle.
- Pour chaque Content, il faut la liste de ses fichiers. Elle est au début du GMA : chemin, taille, CRC.
- **D'abord ce qui est déjà sur le PC** : la personne joue sur le serveur, GMod a donc souvent tout téléchargé. Le résultat arrive en quelques secondes.
- Pour le reste, l'outil annonce le poids et attend un clic : « 3 Contents ne sont pas sur ce PC. 5,2 Go à télécharger. »
- La liste lue est gardée, avec la date de la page. Elle n'est relue que si la page change.
- `addon.json` et les fichiers hors liste ne comptent pas.

## Contrat
```ts
interface CollectionLue { item: string; titre: string; contents: number }
interface Doublon {
  chemin: string; type: TypeAsset; taille: number; groupe: string | null
  genre: 'identique' | 'different' | 'copie'
  enLigne: boolean                       // déjà dans la version en ligne de mon Content
  ailleurs: { item: string; titre: string; chemin: string; taille: number }[]
}
interface Doublons {
  id: Id
  collection: CollectionLue | null       // null : aucune collection donnée pour ce Content
  compares: number                       // Contents comparés, sans le mien
  aTelecharger: { item: string; titre: string; taille: number }[]
  illisibles: { item: string; titre: string | null }[]
  verifieLe: number | null               // unix secondes
  liste: Doublon[]
}
```
- `regler_collection(id, lien | null): Doublons` : garde la collection de ce Content, et compare avec ce qui est sur le PC. Proposer d'abord la dernière collection donnée.
- `doublons(id): Doublons` : immédiat, sans Steam, avec ce qui est connu.
- `chercher_doublons(id, telecharger: boolean)` : une tâche, `sens: 'doublons'`, avec avancement et arrêt.
- `retirer_doublons(id, chemins): Doublons` : règle 2, puis sauvegarde et retrait.
- Erreurs : `collection_introuvable`, `pas_une_collection` (c'est un Content : le dire), `collection_vide`, `doublon_change` (le fichier n'est plus un doublon), et les erreurs communes.
- Le Content n'est pas dans la collection : ce n'est pas une erreur, on compare quand même.
- `Rapport.doublons` compare déjà les Contents du PC entre eux. Une seule logique pour les deux.

## Pendant le travail
Une fois la collection donnée, chaque vérification compare aussi les fichiers changés avec les listes déjà gardées, sans rien télécharger. Dans « Changements », un fichier en double porte un signe, et au-dessus de Publier : « 3 fichiers sont déjà dans un autre Content. Les voir. » Publier reste possible.

## L'écran
- L'anti-doublon est une vue du Content, comme Historique et Détails. Il ne prend aucune place tant qu'on ne l'ouvre pas.
- **Première fois** : une phrase (« Vérifie que tes fichiers ne sont pas déjà dans un autre Content de la collection. »), un champ « Lien de la collection », le bouton principal « Chercher les doublons ».
- **Ensuite, au milieu** : le titre de la collection avec « Changer », puis la liste avec des cases, rangée par genre : « Identiques », « Même nom, contenu différent », « Copies ailleurs ». Chaque ligne dit où : « Textures ».
- **À droite** : les deux versions, celle de l'autre Content à gauche, la sienne à droite, comme partout.
- **En bas** : le bouton principal « Retirer 12 doublons », et le poids gagné. Une phrase : « Tes fichiers sont gardés 30 jours. »
- **Après** : « 12 doublons retirés. Publie pour les retirer aussi du Workshop. » si certains étaient en ligne.
- **Rien trouvé** : « Aucun doublon dans 19 Contents. » Et les illisibles, s'il y en a.
- Comme partout : un seul bouton principal, jamais de rôle qui change sous la souris, mots simples, deux langues.
