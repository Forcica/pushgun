# Première comparaison

Sans base, l'outil ne sait pas qui a changé quoi. Les dates le disent presque toujours.

## Règle
Pas de base, et des dates fiables (plus bas). `V` = date de la version en ligne.

| Fichier | Date du fichier ici | Résultat |
|---|---|---|
| seulement ici | après `V` | **ajouté**, coché, aucune question |
| seulement ici | avant `V` | choix. Il n'a pas été publié avec `V`, ou quelqu'un l'a retiré |
| des deux côtés, différent | après `V` | choix, avec **« Garder les miens » conseillé** |
| des deux côtés, différent | avant `V` | choix, avec **« Garder ceux en ligne » conseillé** |
| seulement en ligne | | choix, avec « Télécharger » conseillé |

**Un fichier modifié demande toujours un clic.** Il peut venir d'une vieille copie, et remplacer le travail de quelqu'un.

## Dates fiables
Une copie récente (dépôt git, archive, autre PC) donne à tout la date du jour : une vieille version semble alors neuve. Les dates ne comptent que si, parmi les fichiers **identiques** des deux côtés, moins d'un sur vingt est plus récent que `V`, et s'il y en a au moins vingt. Sinon : tout reste un choix, sans conseil. L'horloge du PC en avance sur Steam de plus de 5 minutes : pareil.

## L'écran
- Sous le titre : « Première comparaison. Tes 20 fichiers sont plus récents que la version en ligne. »
- Le bouton principal fait ce qui est conseillé, en un clic : « Garder mes 20 fichiers ». À côté, en gris : « Garder ceux en ligne ». On peut toujours choisir fichier par fichier.
- Que des ajouts : l'écran ordinaire, « Publier 13 fichiers ».
- **Deux dates côte à côte le même jour** : montrer l'heure. « hier, 19:31 » et « hier, 20:28 », pas « hier » deux fois.
- Un fichier qui n'est pas en ligne : pas de grande case vide à gauche avec « Le retirer de mon dossier » en premier. Sa propre image en grand, et « Garder » d'abord.
- Une petite texture agrandie : écrire sa taille, « 16 × 16 ».

## Essais
Que des ajouts ; que des fichiers changés ; une vieille copie sortie de git ou d'une archive ; un collègue qui a publié entre-temps ; l'horloge fausse ; tous les fichiers à la même date.
