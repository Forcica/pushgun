# Plusieurs langues

Ce document passe avant `CONTRAT.md` pour tout ce qui touche aux textes.

## Langues
- `en` et `fr`. L'anglais est la langue de secours : une phrase absente ailleurs s'affiche en anglais.
- Une langue qui se lit de droite à gauche demandera une autre mise en page. Utiliser `margin-inline`, `padding-inline`, `inset-inline`, `text-align: start`, jamais `left` ou `right` pour la mise en page.
- Au premier lancement : la langue de Windows si elle existe, sinon l'anglais. Choix dans Réglages, « Langue », chaque langue écrite dans sa propre langue. Le changement est immédiat, sans relancer.

## Où sont les textes
```
langues/
  en/interface.json   en/moteur.json   en/installeur-en.nsh
  fr/interface.json   fr/moteur.json   fr/installeur-fr.nsh
  …
```
- `interface.json` : les textes de l'écran. Écrit par l'interface.
- `moteur.json` : les erreurs, les consignes, les phrases que le moteur écrit lui-même (message Discord, notifications Windows, titres des fenêtres de choix de dossier, note proposée). Écrit par le moteur, embarqué par `include_str!`.
- `installeur-<code>.nsh` : les phrases de l'installeur, au format NSIS. Le code est dans le nom du fichier : Tauri les copie tous au même endroit. Une nouvelle langue s'ajoute aussi dans `src-tauri/tauri.windows.conf.json`. Une langue absente s'affiche en anglais.
- L'interface lit les deux premiers. Aucune phrase destinée à l'utilisateur ailleurs, ni dans `ui/src`, ni dans `crates`, ni dans `src-tauri`.
- Des clés courtes qui disent où est la phrase : `milieu.publier`, `erreur.disque_plein.titre`. Un traducteur doit comprendre la clé seule.

## Forme d'une phrase
- Une clé = une phrase entière. **Ne jamais coller deux morceaux de phrase** : l'ordre des mots change d'une langue à l'autre.
- Variables nommées : `{nom}`, `{n}`.
- Pluriels au format ICU : `{n, plural, one {# file} other {# files}}`. Le russe, le polonais et l'ukrainien ont trois ou quatre formes : aucun `n < 2` dans le code. S'appuyer sur `Intl.PluralRules`.
- Genre et article : aucune phrase ne dépend du genre d'un mot passé en variable. Une phrase par cas (`texture`, `son`, …).
- Nombres, tailles, dates, « il y a 3 h », énumérations : `Intl.NumberFormat`, `DateTimeFormat`, `RelativeTimeFormat`, `ListFormat`, avec la langue choisie. Les unités d'octets sont traduites (`Go`, `GB`, `ГБ`).
- Les espaces insécables sont dans les fichiers français, pas posées par le code.
- Une bibliothèque légère est permise (`intl-messageformat` par exemple) si sa licence est MIT, BSD, ISC ou Apache-2.0.

## Le moteur ne fait plus de phrases
```ts
interface Erreur { code: string; valeurs: Record<string, string | number>; technique: string | null; chemin: string | null; action: … }
```
- `titre` et `detail` disparaissent de `Erreur`. L'interface les trouve avec le code : `erreur.<code>.titre`, `erreur.<code>.detail`.
- Un code qui a plusieurs phrases selon le cas devient plusieurs codes. Même règle pour les consignes.
- Le journal, le rapport de diagnostic et les messages techniques sont en anglais, dans toutes les langues : on doit pouvoir les lire dans un signalement GitHub.
- Rien dans la logique ne dépend d'un texte traduit.

## Vocabulaire
| Français | Anglais | À savoir |
|---|---|---|
| Content | content pack | un pack d'assets publié sur le Workshop. Jamais « addon » |
| Publier | Publish | |
| Télécharger | Download | prendre la version en ligne dans son dossier |
| Choisir | Choose | |
| en ligne | online | sur le Workshop |
| Fiche | Details | titre, image, étiquettes, visibilité |

Workshop, Steam, Garry's Mod et les noms de fichiers ne se traduisent pas. En français, on tutoie. En allemand, `du`. En espagnol, `tú`. En russe et en ukrainien, `вы` / `ви`.

## L'écran
- Le russe et l'allemand sont 30 à 40 % plus longs que l'anglais. Un bouton s'élargit ou passe sur deux lignes. Il n'est jamais coupé.
- Polices de Windows, dans cet ordre : « Segoe UI Variable Text », « Segoe UI », « Microsoft YaHei UI », « Yu Gothic UI », « Malgun Gothic ». L'attribut `lang` de la page suit la langue choisie.

## Essais
1. Toutes les langues ont les mêmes clés et les mêmes variables que l'anglais. Aucune clé inutilisée.
2. Chaque code d'erreur et chaque consigne du moteur a sa phrase.
3. Recherche automatique d'une phrase écrite en dur dans `ui/src`, `crates` et `src-tauri`.
4. Une fausse langue d'essai, 40 % plus longue, sur tous les écrans : rien de coupé, rien qui se chevauche, à 1000 × 640.
5. Les pluriels russes et polonais avec 1, 2, 5, 21 et 22.

## Ajouter ou corriger une langue
`CONTRIBUTING.md` dit comment faire.
