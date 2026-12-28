import { enErreur } from './erreur'
import type { Erreur, Fiche, ModificationFiche, Visibilite } from './types'

export const GENRES = [
  'ServerContent',
  'map',
  'Model',
  'Weapon',
  'Vehicle',
  'NPC',
  'Effects',
  'Gamemode',
  'Entity',
  'tool',
] as const
export const genreDe = (etiquettes: string[]) =>
  GENRES.find((g) => etiquettes.some((e) => e.toLowerCase() === g.toLowerCase())) ?? ''

export interface Saisie {
  titre?: string
  genre?: string
  visibilite?: Visibilite
  image?: { chemin: string; url: string | null }
}

export class Brouillon {
  saisie = $state.raw<Saisie>({})
  etat = $state.raw<'envoi' | 'fait' | Erreur | null>(null)

  constructor(private lire: () => Fiche | null) {}

  modification = $derived.by((): ModificationFiche => {
    const fiche = this.lire()
    if (!fiche) return {}
    const { titre, genre, visibilite, image } = this.saisie
    const change: ModificationFiche = {}
    if (titre !== undefined && titre.trim() !== fiche.titre) change.titre = titre.trim()
    if (visibilite !== undefined && visibilite !== fiche.visibilite) change.visibilite = visibilite
    const avant = genreDe(fiche.etiquettes)
    if (genre !== undefined && genre !== avant)
      change.etiquettes = [
        ...fiche.etiquettes.filter((e) => e.toLowerCase() !== avant.toLowerCase()),
        genre,
      ]
    if (image) change.image = image.chemin
    return change
  })
  change = $derived(Object.keys(this.modification).length > 0)
  erreur = $derived(this.etat && typeof this.etat === 'object' ? this.etat : null)

  ecrire(partiel: Saisie) {
    this.saisie = { ...this.saisie, ...partiel }
    if (this.etat !== 'envoi') this.etat = null
  }

  async enregistrer(envoyer: (modification: ModificationFiche) => Promise<void>) {
    if (this.etat === 'envoi') return
    const envoyee = this.saisie
    this.etat = 'envoi'
    try {
      await envoyer(this.modification)
      this.saisie = Object.fromEntries(
        Object.entries(this.saisie).filter(([cle, v]) => v !== envoyee[cle as keyof Saisie]),
      )
      this.etat = 'fait'
    } catch (cause) {
      this.etat = enErreur(cause)
    }
  }
}
