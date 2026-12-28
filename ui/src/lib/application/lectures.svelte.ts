import { SvelteMap } from 'svelte/reactivity'
import type { Application } from '../application.svelte'
import { Brouillon } from '../brouillon.svelte'
import { ChoixDuContent } from '../choix.svelte'
import { enErreur } from '../erreur'
import { etatConnu } from '../etat'
import { lisible } from '../lisible'
import type { Changements, Erreur, Fiche, Id, Rapport, TypeAsset, Version } from '../types'
import { ParContent } from './par-content.svelte'

export class Lectures {
  constructor(private app: Application) {}

  // ─── Changements ───────────────────────────────────────────────────────────────────────────────

  listes = new SvelteMap<Id, Changements>()
  tour = $state(0)
  choix = new ParContent(() => new ChoixDuContent())
  private coches = new Map<Id, Promise<unknown>>()

  async charger(id: Id): Promise<Changements> {
    let cochees: Promise<unknown> | undefined
    let liste: Changements
    do {
      cochees = this.coches.get(id)
      await cochees
      liste = await this.app.moteur.changements(id)
    } while (this.coches.get(id) !== cochees)
    this.listes.set(id, liste)
    this.tour++
    return liste
  }
  async chargerSiBesoin(id: Id): Promise<Changements> {
    return this.listes.get(id) ?? this.charger(id)
  }
  async relire(id: Id): Promise<boolean> {
    const liste = await this.charger(id)
    const { contents } = this.app
    const c = contents.parId.get(id)
    if (!c || contents.situation(id) !== 'choisir') return true
    return this.choix
      .de(id)
      .relire(liste, `${c.versionEnLigne} ${c.date}`, etatConnu(c) === 'a_trancher')
  }
  relireLesCases(id: Id) {
    if (id === this.app.contents.courant?.id && this.listes.has(id))
      void this.charger(id).catch(() => {})
  }
  typesAChoisir(id: Id): TypeAsset[] {
    return this.choix.de(id).differences.map((d) => d.type)
  }

  // ─── Cases ─────────────────────────────────────────────────────────────────────────────────────

  cocher(id: Id, chemins: string[], coche: boolean) {
    const vises = new Set(chemins)
    for (const x of this.listes.get(id)?.dossier ?? []) if (vises.has(x.chemin)) x.coche = coche
    this.tour++
    this.app.taches.ecarter(id, (t) => t.phase === 'echec')
    const promesse = (this.coches.get(id) ?? Promise.resolve())
      .then(() => this.app.moteur.cocher(id, chemins, coche))
      .catch((cause) => this.app.signaler(cause))
    this.coches.set(id, promesse)
  }
  async casesEnvoyees(ids: Id[]) {
    await Promise.all(ids.map((id) => this.coches.get(id)))
  }

  // ─── Note, contrôle, historique ────────────────────────────────────────────────────────────────

  notes = new SvelteMap<Id, string>()
  rapports = new SvelteMap<Id, Rapport>()
  versions = new SvelteMap<Id, Version[]>()

  async noteDe(id: Id): Promise<string> {
    const ecrite = this.notes.get(id)
    if (ecrite !== undefined) return ecrite.trim()
    return lisible((await this.chargerSiBesoin(id)).noteProposee)
  }
  async relireLesNotesProposees() {
    const ouvert = this.app.contents.courant?.id
    for (const id of [...this.listes.keys()]) if (id !== ouvert) this.listes.delete(id)
    if (ouvert && this.listes.has(ouvert)) await this.charger(ouvert)
  }
  async controler(id: Id) {
    this.rapports.set(id, await this.app.moteur.controler(id, null))
  }
  async lireVersions(id: Id) {
    this.versions.set(id, await this.app.moteur.historique(id).catch(() => []))
  }

  // ─── Page Workshop ─────────────────────────────────────────────────────────────────────────────

  fiches = new SvelteMap<Id, Fiche>()
  etatsDesFiches = new SvelteMap<Id, 'lecture' | Erreur>()
  brouillons = new ParContent((id) => new Brouillon(() => this.fiches.get(id) ?? null))

  async lireFiche(id: Id) {
    this.etatsDesFiches.set(id, 'lecture')
    try {
      this.fiches.set(id, await this.app.moteur.fiche(id))
      this.etatsDesFiches.delete(id)
    } catch (cause) {
      this.etatsDesFiches.set(id, enErreur(cause))
    }
  }
  async enregistrerFiche(id: Id) {
    if (this.app.lecture) return
    await this.brouillons.de(id).enregistrer(async (modification) => {
      this.fiches.set(id, await this.app.moteur.modifierFiche(id, modification))
    })
  }
}
