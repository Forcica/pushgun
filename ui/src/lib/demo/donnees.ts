import type { Changement, Content, Genre, Id, LienPropose, TypeAsset, Version } from '../types'

export const parametres = new URLSearchParams(location.search)
const enAnglais = parametres.get('langue') === 'en'
export const mot = (fr: string, en: string) => (enAnglais ? en : fr)

export const MOI = 'Camille'
export const AUTRE = 'Léo'
export const LIMITE = 4_000_000_000
export const RACINE = 'D:\\contents'

const MINUTE = 60
const HEURE = 3600
export const JOUR = 86_400
export const secondes = () => Math.floor(Date.now() / 1000)
export const ilYA = (ecart: number) => secondes() - ecart

const IMAGES = import.meta.glob<string>('./images/*.webp', {
  eager: true,
  query: '?url',
  import: 'default',
})
export const image = (nom: string) => IMAGES[`./images/${nom}.webp`]!
const DIFFICILES = ['embleme', 'embleme_avant', 'icone', 'icone_avant', 'bandeau']
export const NOMS_DES_IMAGES = Object.keys(IMAGES)
  .map((chemin) => chemin.slice(9, -5))
  .filter((nom) => !DIFFICILES.includes(nom))

const pourWindows = (nom: string) => nom.replace(/[<>:"/\\|?*]/g, ' ').trim()
export const dossierDe = (nom: string) => `${RACINE}\\${pourWindows(nom)}`

const texturesDe = (nom: string, sienne: string | null) => {
  const depart = [...nom].reduce((n, lettre) => n + lettre.codePointAt(0)!, 0)
  const autres = [0, 3, 5, 8].map((i) => NOMS_DES_IMAGES[(depart + i) % NOMS_DES_IMAGES.length]!)
  const toutes = [...new Set([...(sienne ? [sienne] : []), ...autres])].slice(0, 4)
  return toutes.map((x) => `materials/apercu/${x}.vtf`)
}
const SANS_TEXTURE = ['Sons', 'Sounds', 'Interface']

let dernierId = 9_200_000_000
const nouvelId = (): Id => String((dernierId += 137))

export function creerContent(
  nom: string,
  vignette: string | null,
  go: number,
  partiel: Partial<Content> = {},
): Content {
  return {
    id: nouvelId(),
    nom,
    titreWorkshop: nom,
    dossier: dossierDe(nom),
    dossierNom: null,
    image: vignette && image(vignette),
    etat: 'a_jour',
    aPublier: 0,
    decoches: 0,
    aRecuperer: 0,
    conflits: 0,
    conseil: null,
    raisonConseil: null,
    aTelecharger: 0,
    baseVersion: 3,
    versionEnLigne: 3,
    auteur: MOI,
    date: ilYA(26 * HEURE),
    modifieIci: ilYA(HEURE),
    vignettes: SANS_TEXTURE.includes(nom) ? [] : texturesDe(nom, vignette),
    horsOutil: false,
    taille: go * 1e9,
    fichiers: Math.round(go * 1400),
    peutPublier: true,
    erreur: null,
    ...partiel,
  }
}

// ─── Changements ─────────────────────────────────────────────────────────────────────────────────

const TYPES: Record<string, TypeAsset> = {
  vtf: 'texture',
  png: 'texture',
  vmt: 'materiau',
  mdl: 'modele',
  vvd: 'modele',
  phy: 'modele',
  vtx: 'modele',
  wav: 'son',
  bsp: 'map',
  pcf: 'particules',
  ttf: 'police',
}

export function changement(
  chemin: string,
  genre: Genre,
  ko: number,
  partiel: Partial<Changement> = {},
): Changement {
  const extension = chemin.slice(chemin.lastIndexOf('.') + 1)
  return {
    chemin,
    type: TYPES[extension] ?? 'autre',
    genre,
    taille: ko * 1000,
    tailleAvant: genre === 'ajoute' ? null : ko * (genre === 'modifie' ? 1040 : 1000),
    coche: genre !== 'supprime',
    conflit: false,
    conseil: null,
    exclu: false,
    date: genre === 'supprime' ? null : ilYA(HEURE),
    empreinte: `${ko}`,
    groupe: null,
    ...partiel,
  }
}

export function modele(chemin: string, genre: Genre, ko: number): Changement[] {
  return [
    ['mdl', 0.12],
    ['vvd', 0.55],
    ['phy', 0.03],
    ['dx90.vtx', 0.3],
  ].map(([fin, part]) =>
    changement(`${chemin}.${fin}`, genre, Math.round(ko * (part as number)), { groupe: chemin }),
  )
}

export function changementsEnormes(): Changement[] {
  const lieux = ['port', 'quai', 'phare', 'marche', 'gare', 'toits', 'jardin', 'metro']
  const choses = ['mur', 'porte', 'lampe', 'banc', 'caisse', 'grille', 'enseigne']
  const liste: Changement[] = []
  for (let i = 0; liste.length < 10_000; i++) {
    const lieu = lieux[i % lieux.length]!
    const nom = `${choses[i % choses.length]}_${String(i).padStart(4, '0')}`
    const genre: Genre = i % 5 === 0 ? 'modifie' : 'ajoute'
    if (i % 4 === 0) liste.push(...modele(`models/${lieu}/${nom}`, genre, 900 + (i % 700)))
    else if (i % 11 === 0) liste.push(changement(`sound/${lieu}/${nom}.wav`, genre, 120 + (i % 90)))
    else {
      liste.push(changement(`materials/${lieu}/${nom}.vtf`, genre, 680 + ((i * 53) % 700)))
      liste.push(changement(`materials/${lieu}/${nom}.vmt`, genre, 1))
    }
  }
  return liste.slice(0, 10_000)
}

// ─── Historique ──────────────────────────────────────────────────────────────────────────────────

export const compter = (changements: Changement[]) => {
  const de = (genre: Genre) => changements.filter((x) => x.genre === genre).length
  return { ajoutes: de('ajoute'), modifies: de('modifie'), supprimes: de('supprime') }
}

export function creerVersions(c: Content, note: string | null): Version[] {
  const lignes: [string, string, number, number, number, number][] = [
    [mot('Corrige les ombres.', 'Fixes the shadows.'), MOI, ilYA(26 * HEURE), 0, 12, 0],
    [mot('Ajoute 3 modèles.', 'Adds 3 models.'), AUTRE, ilYA(15 * JOUR), 12, 0, 0],
    [mot('Première version.', 'First version.'), MOI, ilYA(25 * JOUR), 480, 0, 0],
  ]
  if (note !== null) lignes.unshift([note, AUTRE, c.date ?? 0, 0, 0, 0])
  return lignes.map(([texte, auteur, date, ajoutes, modifies, supprimes], i) => {
    const version = (c.versionEnLigne ?? lignes.length) - i
    return {
      version,
      auteur,
      date,
      note: texte,
      ajoutes,
      modifies,
      supprimes,
      enLigne: i === 0,
      base: version === c.baseVersion,
      horsOutil: false,
    }
  })
}

// ─── Dossiers ────────────────────────────────────────────────────────────────────────────────────

const LIEN: LienPropose = {
  dossier: null,
  id: null,
  origine: 'aucune',
  nom: '',
  titreWorkshop: null,
  image: null,
  taille: null,
  fichiers: null,
  types: [],
  vide: false,
  ignore: false,
  majLe: null,
  aTelecharger: null,
}

export const chateau = (): LienPropose => ({
  ...LIEN,
  dossier: dossierDe(mot('Château', 'Castle')),
  nom: mot('Château', 'Castle'),
  taille: 312e6,
  fichiers: 706,
  types: [
    { type: 'texture', nombre: 240, taille: 214e6 },
    { type: 'modele', nombre: 96, taille: 71e6 },
    { type: 'son', nombre: 82, taille: 27e6 },
  ],
})

export const lienDe = (c: Content, dossier: string | null): LienPropose => ({
  ...LIEN,
  dossier,
  id: c.id,
  origine: dossier ? 'contenu' : 'aucune',
  nom: c.nom,
  titreWorkshop: c.titreWorkshop,
  image: c.image,
  taille: c.taille,
  fichiers: c.fichiers,
  majLe: String(c.date),
  aTelecharger: 0,
})

export const RECENT = 20 * MINUTE
