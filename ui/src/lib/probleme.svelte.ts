import { app } from './application.svelte'
import type { Ligne } from './lignes'
import { boutonDErreur, estDe } from './textes'
import type { Erreur } from './types'

export class Probleme {
  constructor(private lire: () => Ligne) {}

  erreur = $derived.by((): Erreur | null => {
    const c = this.lire()
    const refus = app.taches.refus.get(c.id)
    if (refus) return refus
    if (app.contents.situation(c.id) === 'erreur') return c.erreur
    const tache = app.taches.de(c.id)
    if (!tache?.erreur || tache.phase === 'annule') return null
    return estDe('conflit', tache.erreur) ? null : tache.erreur
  })
  retrait = $derived(this.erreur && estDe('retrait', this.erreur) ? this.erreur : null)
  autreBouton = $derived(this.erreur ? boutonDErreur(this.erreur) : null)
  autreBoutonDAbord = $derived.by(() => {
    if (this.autreBouton === null) return false
    const { action } = this.erreur!
    return action === 'choisir_dossier' || (action === 'ouvrir_steam' && !app.steam.connecte)
  })
}
