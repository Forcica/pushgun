import { SvelteMap, SvelteSet } from 'svelte/reactivity'
import type { Application } from '../application.svelte'
import { enErreur } from '../erreur'
import { enSuspens, estActive, lotDe, partDe } from '../taches'
import type { Fini } from '../textes'
import type { Erreur, Id, Sens, Tache } from '../types'

const annoncee = (id: Id, sens: Sens, rang: number): Tache => ({
  cle: -(performance.now() * 1000 + rang),
  id,
  sens,
  prete: false,
  phase: 'attente',
  fait: 0,
  total: 0,
  annulable: false,
  version: null,
  envoyes: null,
  dureeMs: null,
  essai: 1,
  erreur: null,
})

export class Taches {
  private recues = $state.raw<Tache[]>([])
  private annoncees = $state.raw<Tache[]>([])
  private depassees = new SvelteSet<number>()
  private parts = new SvelteMap<number, number>()
  private finDuLot = $state(0)
  private deLAssistant = new SvelteSet<number>()
  private finies = new SvelteMap<Id, Fini>()
  private emportes = new Map<Id, Pick<Fini, 'fichiers' | 'retires'>>()
  private remplacent = new Set<Id>()
  refus = new SvelteMap<Id, Erreur>()

  constructor(private app: Application) {}

  // ─── Avancement ────────────────────────────────────────────────────────────────────────────────

  private toutes = $derived([...this.recues, ...this.annoncees])
  private parContent = $derived(
    new Map(
      [...new Map(this.toutes.filter((t) => t.sens !== 'doublons').map((t) => [t.id, t]))].filter(
        ([, t]) => !this.depassees.has(t.cle),
      ),
    ),
  )
  private recherches = $derived(
    new Map(this.toutes.filter((t) => t.sens === 'doublons').map((t) => [t.id, t])),
  )
  de(id: Id): Tache | undefined {
    return this.parContent.get(id)
  }
  rechercheDe(id: Id): Tache | undefined {
    return this.recherches.get(id)
  }

  actives = $derived(this.toutes.filter(estActive))
  envois = $derived(this.actives.filter((t) => t.sens === 'publier' || t.sens === 'recuperer'))
  envoiDeLAssistant = $derived(this.actives.some((t) => this.deLAssistant.has(t.cle)))
  lot = $derived(
    lotDe(
      [...this.recues.filter((t) => t.cle > this.finDuLot), ...this.annoncees.filter(estActive)],
      (t) => this.part(t),
    ),
  )
  part(t: Tache): number {
    return this.parts.get(t.cle) ?? 0
  }
  fini(id: Id): Fini | undefined {
    return this.finies.get(id)
  }

  // ─── Nouvelles du moteur ───────────────────────────────────────────────────────────────────────

  commencer(taches: Tache[]) {
    this.recues = taches
    this.finirLeLot()
  }
  recevoir(neuves: Map<number, Tache>) {
    const table = new Map(this.recues.map((t) => [t.cle, t]))
    const terminees: Tache[] = []
    for (const [cle, t] of neuves) {
      const avant = table.get(cle)
      table.set(cle, t)
      if (!avant && this.vientDUnAssistant(t)) this.deLAssistant.add(cle)
      if (estActive(t)) this.parts.set(cle, Math.max(this.parts.get(cle) ?? 0, partDe(t)))
      else if (!avant || estActive(avant)) terminees.push(t)
    }
    this.recues = [...table.values()].sort((a, b) => a.cle - b.cle)
    this.annoncees = this.annoncees.filter(
      (a) => ![...neuves.values()].some((t) => t.id === a.id && t.sens === a.sens),
    )
    for (const t of terminees) this.terminer(t)
    this.finirLeLot()
  }
  private vientDUnAssistant({ id, sens }: Tache): boolean {
    const { assistant, envois } = this.app
    if (sens !== 'publier' || !assistant.etat.connectes.length || envois.creations) return false
    return !this.annoncees.some((a) => a.id === id && a.sens === sens)
  }
  private finirLeLot() {
    if (!this.actives.length) this.finDuLot = this.recues.at(-1)?.cle ?? 0
  }
  private terminer(t: Tache) {
    this.parts.delete(t.cle)
    if (t.sens === 'doublons') return this.app.doublons.finir(t)
    if (t.phase !== 'fini') return
    if (t.sens !== 'comparer' && !enSuspens(t))
      this.finies.set(t.id, {
        sens: t.sens,
        le: Date.now() / 1000,
        ...((t.sens === 'publier' && this.emportes.get(t.id)) || { fichiers: 0, retires: 0 }),
        remplaces: t.sens === 'recuperer' && this.remplacent.has(t.id),
      })
    if (t.sens === 'publier') this.app.envois.oublierLePublie(t.id)
  }

  // ─── En avance sur le moteur ───────────────────────────────────────────────────────────────────

  annoncer(ids: Id[], sens: Sens) {
    const dUneRecherche = (s: Sens) => s === 'doublons'
    this.annoncees = [
      ...this.annoncees.filter(
        (a) => !ids.includes(a.id) || dUneRecherche(a.sens) !== dUneRecherche(sens),
      ),
      ...ids.map((id, rang) => annoncee(id, sens, rang)),
    ]
  }
  taire(id: Id) {
    this.annoncees = this.annoncees.filter((a) => a.id !== id)
  }
  estConnue(id: Id): boolean {
    return this.recues.some((t) => t.id === id)
  }
  async essayer(ids: Id[], sens: Sens, faire: () => Promise<unknown>): Promise<boolean> {
    if (!ids.length) return true
    if (sens !== 'doublons') for (const id of ids) this.refus.delete(id)
    this.annoncer(ids, sens)
    try {
      await faire()
      return true
    } catch (cause) {
      const erreur = enErreur(cause)
      this.annoncees = this.annoncees.map((a) =>
        ids.includes(a.id) && a.sens === sens ? { ...a, phase: 'echec', erreur } : a,
      )
      return false
    }
  }
  noterCeQuiPart(id: Id, fichiers: number, retires: number) {
    this.emportes.set(id, { fichiers, retires })
  }
  noterSiRemplace(id: Id, remplace: boolean) {
    if (remplace) this.remplacent.add(id)
    else this.remplacent.delete(id)
  }

  // ─── Oublier ───────────────────────────────────────────────────────────────────────────────────

  ecarter(id: Id, siElle: (tache: Tache) => boolean = () => true) {
    const tache = this.de(id)
    if (tache && !estActive(tache) && siElle(tache)) this.depassees.add(tache.cle)
  }
  oublierLeSucces(id: Id) {
    this.finies.delete(id)
  }
}
