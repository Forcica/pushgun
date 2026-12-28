import type { Changement, CollectionLue, GenreDeDoublon, Id } from '../types'
import { changement, modele, mot, parametres } from './donnees'
import type { FicheDemo } from './fiche'
import { piege } from './pieges'

export const COLLECTION: CollectionLue = {
  item: '9200100000',
  titre: mot('Serveur du vieux port', 'Old harbour server'),
  contents: 20,
}
export const AUTRES = {
  textures: { item: '9200100101', titre: 'Textures' },
  caisses: { item: '9200100102', titre: mot('Caisses et tonneaux', 'Crates and barrels') },
  sons: { item: '9200100103', titre: mot('Sons', 'Sounds') },
  outils: { item: '9200100104', titre: mot('Outils de chantier', 'Building tools') },
  map: { item: '9200100105', titre: 'Map rp_harbor' },
  effets: { item: '9200100106', titre: mot('Effets de pluie', 'Rain effects') },
  gares: { item: '9200100107', titre: mot('Gares', 'Stations') },
}
if (parametres.has('invisibles'))
  for (const autre of [COLLECTION, ...Object.values(AUTRES)]) autre.titre = piege(autre.titre)
type Autre = { item: Id; titre: string }

export interface Double {
  fichier: Changement
  genre: GenreDeDoublon
  enLigne: boolean
  ailleurs: Autre[]
  la?: string
  loin?: boolean
}

const double = (fichier: Changement, ailleurs: Autre[], partiel: Partial<Double> = {}): Double => ({
  fichier,
  genre: 'identique',
  enLigne: false,
  ailleurs,
  ...partiel,
})

export function desDoublons(): Double[] {
  const { textures, caisses, sons, outils, map, effets } = AUTRES
  return [
    double(changement('materials/bois/planche.vtf', 'ajoute', 2700), [textures]),
    double(changement('materials/bois/planche.vmt', 'ajoute', 1), [textures]),
    double(changement('materials/metal/acier.vtf', 'ajoute', 2700), [textures, outils]),
    double(changement('materials/metal/acier.vmt', 'ajoute', 1), [textures, outils]),
    double(changement('materials/metal/acier_normal.vtf', 'ajoute', 2700), [textures]),
    ...modele('models/caisses/caisse', 'ajoute', 1900).map((x) => double(x, [caisses])),
    double(changement('materials/cuir/cuir.vtf', 'ajoute', 1400), [textures], { enLigne: true }),
    double(changement('sound/impacts/bois_1.wav', 'ajoute', 180), [sons], { enLigne: true }),
    double(changement('sound/impacts/bois_2.wav', 'ajoute', 160), [sons], { enLigne: true }),
    double(changement('materials/armes/lames.vtf', 'modifie', 2600), [outils], {
      genre: 'different',
    }),
    double(changement('materials/armes/claymore.vmt', 'modifie', 1), [outils], {
      genre: 'different',
    }),
    double(changement('materials/armes/affiche.vtf', 'ajoute', 2600), [map], {
      genre: 'copie',
      la: 'materials/rp_harbor/affiche.vtf',
    }),
    double(changement('sound/armes/parade_2.wav', 'ajoute', 198), [effets], { loin: true }),
  ]
}

export function ajouterDesDoublons(f: FicheDemo, avec: boolean) {
  if (!avec) return
  const connus = new Set(f.dossier.map((x) => x.chemin))
  for (const { fichier, enLigne } of desDoublons())
    if (!enLigne && !connus.has(fichier.chemin)) f.dossier.push({ ...fichier })
}
