import { nomDuDossier } from '../chemins'
import type { Apercu, Changement, Cote, Id } from '../types'
import { image, NOMS_DES_IMAGES } from './donnees'
import parade from './sons/parade.wav?url'
import pluie from './sons/pluie.wav?url'

const PAIRES: Record<string, [dossier: string, workshop: string]> = {
  lames: ['epees', 'epees_avant'],
  claymore: ['claymore', 'claymore'],
  ancienne_lame: ['epees_avant', 'epees_avant'],
  affiche: ['port', 'port_nuit'],
  berline: ['voiture', 'voiture_avant'],
  planche: ['chaise', 'chaise'],
  acier: ['robot', 'robot'],
  acier_normal: ['meteo', 'meteo'],
}
const AUTRES = Object.values(PAIRES).filter(([a, b]) => a !== b)

type Difficile = [nom: string, largeur: number, hauteur: number]
const DIFFICILES: Record<string, [Difficile, Difficile]> = {
  embleme: [
    ['embleme', 512, 512],
    ['embleme_avant', 512, 512],
  ],
  icone: [
    ['icone', 16, 16],
    ['icone_avant', 16, 16],
  ],
  bandeau: [
    ['bandeau', 2048, 512],
    ['port_nuit', 1024, 1024],
  ],
  agrandie: [
    ['foret', 2048, 2048],
    ['foret', 512, 512],
  ],
  moyenne: [
    ['robot', 256, 256],
    ['robot', 256, 256],
  ],
}

const VIDE: Apercu = {
  genre: 'aucun',
  url: null,
  texte: null,
  largeur: null,
  hauteur: null,
  format: null,
  duree: null,
  frequence: null,
  onde: null,
  modele: null,
}

const vmt = (cote: Cote) =>
  [
    '"VertexLitGeneric"',
    '{',
    '    "$basetexture" "armes/claymore"',
    ...(cote === 'workshop'
      ? ['    "$phongexponent" "5"']
      : ['    "$phongexponent" "18"', '    "$phongboost" "1.4"']),
    '    "$phong" "1"',
    '}',
  ].join('\n')

export function creerApercu(id: Id, x: Changement, cote: Cote, tous: Changement[]): Apercu {
  const nom = nomDuDossier(x.chemin)
  const court = nom.replace(/\..*$/, '')
  const somme = [...court].reduce((n, lettre) => n + lettre.charCodeAt(0), 0)
  switch (x.type) {
    case 'texture': {
      if (NOMS_DES_IMAGES.includes(court))
        return {
          ...VIDE,
          genre: 'image',
          url: image(court),
          largeur: 1024,
          hauteur: 1024,
          format: 'DXT1',
        }
      if (court === 'toile')
        return { ...VIDE, genre: 'image', format: 'RGBA16161616F', largeur: 1024, hauteur: 1024 }
      const difficile = DIFFICILES[court]?.[cote === 'dossier' ? 0 : 1]
      if (difficile) {
        const [nom, largeur, hauteur] = difficile
        return {
          ...VIDE,
          genre: 'image',
          url: image(nom),
          largeur,
          hauteur,
          format: 'DXT5',
        }
      }
      const paire =
        PAIRES[court] ?? (x.genre === 'modifie' ? AUTRES[somme % AUTRES.length] : undefined)
      const seule = NOMS_DES_IMAGES[somme % NOMS_DES_IMAGES.length]!
      return {
        ...VIDE,
        genre: 'image',
        url: image(paire ? paire[cote === 'dossier' ? 0 : 1] : seule),
        largeur: 2048,
        hauteur: 2048,
        format: 'DXT5',
      }
    }
    case 'materiau':
      return { ...VIDE, genre: 'texte', texte: vmt(cote) }
    case 'son': {
      const long = x.chemin.includes('pluie')
      return {
        ...VIDE,
        genre: 'son',
        url: long ? pluie : parade,
        format: 'WAV',
        frequence: 44_100,
        duree: long ? 2.4 : 1.2,
        onde: Array.from({ length: 56 }, (_, i) =>
          Math.abs(Math.sin(i * 1.7 + court.length) * Math.cos(i * 0.23)),
        ),
      }
    }
    case 'modele': {
      const fichiers = tous.filter((y) => y.groupe === x.groupe)
      return {
        ...VIDE,
        genre: 'modele',
        modele: {
          fichiers: fichiers.map(({ chemin, taille, genre }) => ({
            chemin,
            taille: genre === 'modifie' && cote === 'workshop' ? Math.round(taille * 0.92) : taille,
          })),
          materiaux: ['claymore', 'cuir'].map((m) => ({
            chemin: `materials/armes/${m}.vmt`,
            dans: court === 'claymore' || m === 'claymore' ? id : null,
          })),
        },
      }
    }
    default:
      return VIDE
  }
}
