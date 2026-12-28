import { SvelteSet } from 'svelte/reactivity'
import type { Application } from '../application.svelte'
import type { Cle } from '../langue.svelte'
import type { Id } from '../types'

export interface Fond {
  texte: Cle
  rang: number
  total: number
  part: number | null
  lente: boolean
  arreter: (() => Promise<unknown>) | null
}

export class Verification {
  enCours = $state(false)
  finies = $state(0)
  private demandeeDUnClic = $state(false)
  private aVerifier = $state(0)
  private verifies = new SvelteSet<Id>()

  constructor(private app: Application) {}

  async lancer({ dUnClic = true } = {}) {
    const { contents, dossiers, moteur } = this.app
    if (dUnClic) this.demandeeDUnClic = true
    if (this.enCours) return
    this.enCours = true
    this.aVerifier = contents.tous.filter((c) => c.dossier !== null).length
    this.verifies.clear()
    try {
      await moteur.verifier(null)
      await contents.relire()
      if (this.app.message?.erreur) this.app.message = null
    } catch (cause) {
      this.app.signaler(cause)
    }
    this.app.appliquer()
    await dossiers.chercher()
    this.enCours = this.demandeeDUnClic = false
    this.finies++
  }
  noter(id: Id) {
    this.verifies.add(id)
  }

  fond = $derived.by((): Fond | null => {
    const { dossiers, envois, taches } = this.app
    const { lot } = taches
    if (lot && lot.total > 1)
      return {
        ...lot,
        texte: `avancement.lot.${lot.sens ?? 'melange'}`,
        lente: false,
        arreter: lot.annulables.length
          ? () => Promise.all(lot.annulables.map((t) => envois.annuler(t)))
          : null,
      }
    if (!this.demandeeDUnClic) return null
    const seule = { rang: 0, total: 0, part: null, lente: true, arreter: null }
    if (dossiers.enLecture) {
      const a = dossiers.enLecture.avancement
      const part = a?.dossier && a.total ? a.fait / a.total : null
      return { ...seule, texte: 'avancement.lot.nouveaux', part }
    }
    const [n, total] = [this.verifies.size, this.aVerifier]
    return n && n < total
      ? { ...seule, texte: 'avancement.lot.dossiers', rang: n + 1, total, part: n / total }
      : { ...seule, texte: 'avancement.comparer' }
  })
}
