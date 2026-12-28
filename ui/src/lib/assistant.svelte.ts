import { enErreur } from './erreur'
import type { Moteur } from './moteur'
import type { Assistant, Erreur, Id, Niveau } from './types'

const AUCUN: Assistant = {
  niveau: 'arrete',
  contents: [],
  connectes: [],
  demande: null,
  enAttente: 0,
}

export class LienAssistant {
  etat = $state.raw<Assistant>(AUCUN)
  erreur = $state.raw<Erreur | null>(null)
  private voulus = $state.raw<{ niveau: Niveau; contents: Id[] } | null>(null)
  private enRoute: Promise<void> | null = null
  private fermee = $state<number | null>(null)

  constructor(private moteur: () => Moteur) {}

  occupe = $derived(this.voulus !== null)
  niveau = $derived(this.voulus?.niveau ?? this.etat.niveau)
  contents = $derived(this.voulus?.contents ?? this.etat.contents)
  attend = $derived(this.etat.demande !== null)
  demandes = $derived(this.etat.demande ? 1 + this.etat.enAttente : 0)
  montree = $derived(this.etat.demande?.cle === this.fermee ? null : this.etat.demande)

  recevoir = (etat: Assistant) => {
    this.etat = etat
  }
  private async demander(faire: (moteur: Moteur) => Promise<Assistant>) {
    const avant = this.etat
    const etat = await faire(this.moteur())
    if (this.etat === avant) this.etat = etat
  }
  lire() {
    return this.demander((m) => m.lireAssistant())
  }

  regler(partiel: { niveau?: Niveau; contents?: Id[] }): Promise<void> {
    this.voulus = { niveau: this.niveau, contents: this.contents, ...partiel }
    this.enRoute ??= this.envoyer().finally(() => (this.enRoute = null))
    return this.enRoute
  }
  private async envoyer() {
    this.erreur = null
    try {
      let envoyes
      do {
        envoyes = this.voulus!
        const { niveau, contents } = envoyes
        await this.demander((m) => m.reglerAssistant(niveau, contents))
      } while (this.voulus !== envoyes)
    } catch (cause) {
      this.erreur = enErreur(cause)
    }
    this.voulus = null
  }

  couper() {
    return this.demander((m) => m.couperAssistant())
  }

  fermer(cle: number) {
    this.fermee = cle
  }
  rouvrir() {
    this.fermee = null
  }
  async repondre(cle: number, accord: boolean, image: string | null): Promise<boolean> {
    const compte = await this.moteur().repondreAssistant(cle, accord, image)
    if (!compte) await this.lire()
    return compte
  }
}
