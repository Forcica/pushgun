import type { Application } from '../application.svelte'
import { RechercheDeDoublons } from '../recherche.svelte'
import { estDe } from '../textes'
import type { Id, Tache } from '../types'
import { ParContent } from './par-content.svelte'

export class AntiDoublon {
  private recherches = new ParContent((id) => new RechercheDeDoublons(id, () => this.app.moteur))

  constructor(private app: Application) {}

  de(id: Id): RechercheDeDoublons {
    return this.recherches.de(id)
  }

  // ─── Chercher ──────────────────────────────────────────────────────────────────────────────────

  async chercher(id: Id, telecharger: boolean) {
    this.de(id).erreur = null
    await this.app.taches.essayer([id], 'doublons', () =>
      this.app.moteur.chercherDoublons(id, telecharger),
    )
  }
  finir({ id, phase }: Tache) {
    const recherche = this.de(id)
    void recherche.lire()
    if (phase !== 'fini') return
    recherche.fait = null
    this.permettreDePublier(id)
  }
  private permettreDePublier(id: Id) {
    this.app.taches.ecarter(id, (t) => t.erreur !== null && estDe('retrait', t.erreur))
  }

  // ─── Retirer et remettre ───────────────────────────────────────────────────────────────────────

  async retirer(id: Id) {
    if (this.app.lecture) return
    await this.de(id).retirer()
    await this.relireLesChangements(id)
  }
  async remettre(id: Id) {
    if (this.app.lecture) return
    const recherche = this.de(id)
    const dejaPublie = this.app.taches.de(id)?.phase === 'fini'
    if (await recherche.remettre()) {
      recherche.aRepublier = dejaPublie
      this.permettreDePublier(id)
    } else if (recherche.erreur) this.app.taches.refus.set(id, recherche.erreur)
    await this.relireLesChangements(id)
  }
  oublierLeRetrait(id: Id) {
    Object.assign(this.de(id), { fait: null, aRepublier: false })
  }
  private async relireLesChangements(id: Id) {
    const { lectures } = this.app
    this.app.appliquer()
    if (lectures.listes.has(id)) await lectures.charger(id).catch(() => {})
  }
}
