import { nomDuDossier } from '../chemins'
import type { Changement, Content, Fiche, Rapport, Version } from '../types'
import { JOUR, LIMITE, creerVersions, ilYA } from './donnees'

type Panne =
  'delai' | 'place_prise' | 'pas_visible' | 'discord' | 'lien_douteux' | 'croise' | 'inattendu'

export interface FicheDemo {
  c: Content
  dossier: Changement[]
  workshop: Changement[]
  surPlace: boolean
  annonce?: number
  decisions: Set<string>
  note: string
  versions: Version[]
  panne: Panne | null
  rapport: Partial<Rapport>
  page: Fiche
  dates?: 'fiables' | 'douteuses'
  ailleurs?: string | null
}

export function ficheDe(
  c: Content,
  partiel: Partial<FicheDemo> = {},
  noteRecue: string | null = null,
) {
  const f: FicheDemo = {
    c,
    dossier: [],
    workshop: [],
    surPlace: true,
    decisions: new Set(),
    note: '',
    versions: creerVersions(c, noteRecue),
    panne: null,
    rapport: {},
    page: {
      id: c.id,
      titre: c.nom,
      etiquettes: ['Addon', 'ServerContent'],
      visibilite: 'non_liste',
      image: c.image,
      abonnes: c.etat === 'distant' ? 37 : 1284,
      creeLe: ilYA(25 * JOUR),
      majLe: c.date ?? 0,
      taille: c.taille,
    },
    ...partiel,
  }
  return f
}

function conseilDe({ c, dates }: FicheDemo, aChoisir: Changement[]) {
  const rendre = (conseil: Content['conseil'], raisonConseil: Content['raisonConseil']) => ({
    conseil,
    raisonConseil,
  })
  if (c.etat !== 'a_trancher' || !dates || !aChoisir.length) return rendre(null, null)
  if (dates === 'douteuses') return rendre(null, 'dates_douteuses')
  if (aChoisir.every((x) => x.conseil === 'mien')) return rendre('mien', 'plus_recents')
  if (!aChoisir.every((x) => x.conseil === 'leur')) return rendre(null, 'melange')
  const absents = aChoisir.every((x) => x.genre === 'ajoute' || x.genre === 'supprime')
  return rendre('leur', absents ? 'seulement_en_ligne' : 'plus_anciens')
}

export function calculer(f: FicheDemo): Content {
  const { c } = f
  c.dossierNom = c.dossier && nomDuDossier(c.dossier)
  if (c.etat === 'distant') return { ...c }
  const compte = f.dossier.filter(
    (x) => x.coche || (x.genre === 'supprime' && !f.decisions.has(x.chemin)),
  ).length
  c.aPublier = compte
  c.decoches = f.dossier.length - compte
  const nouvelle = c.versionEnLigne !== c.baseVersion || c.horsOutil
  c.aRecuperer = nouvelle ? (f.surPlace ? f.workshop.length : (f.annonce ?? null)) : 0
  c.aTelecharger = f.surPlace ? 0 : c.taille
  const tous = [...f.dossier, ...f.workshop]
  const groupes = (liste: Changement[]) => new Set(liste.map((x) => x.groupe ?? x.chemin)).size
  const aChoisir = tous.filter((x) => x.conflit)
  c.conflits = groupes(aChoisir)
  Object.assign(c, conseilDe(f, aChoisir))
  if (['dossier_absent', 'erreur', 'inconnu', 'a_trancher', 'dossier_vide'].includes(c.etat))
    return { ...c }
  if (!nouvelle) c.etat = compte ? 'a_publier' : 'a_jour'
  else if (c.conflits) c.etat = 'conflit'
  else c.etat = compte ? 'recuperer_puis_publier' : 'a_recuperer'
  return { ...c }
}

export function rapportDe(f: FicheDemo): Rapport {
  return {
    id: f.c.id,
    interdits: [],
    inutiles: [],
    doublons: [],
    horsListe: [],
    taille: f.c.taille,
    tailleSansInutiles: f.c.taille,
    limite: LIMITE,
    ...f.rapport,
  }
}
