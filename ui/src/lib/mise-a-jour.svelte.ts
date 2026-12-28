import { enErreur } from './erreur'
import { garder, lire } from './memoire'
import type { Moteur } from './moteur'
import type { Erreur, MiseAJour } from './types'

export interface Nouveautes {
  version: string
  notes: string
}

export class LienMiseAJour {
  etat = $state.raw<MiseAJour | null>(null)
  private refus = $state.raw<Erreur | null>(null)
  private remise = $state(false)
  private attendu = false

  constructor(private moteur: () => Moteur) {}

  trouvee = $derived(this.etat?.phase === 'a_jour' ? null : (this.etat?.version ?? null))
  avance = $derived(this.etat?.phase === 'telechargement' || this.etat?.phase === 'installation')
  erreur = $derived(
    this.refus ?? (this.etat?.phase === 'a_jour' ? null : (this.etat?.ratee ?? null)),
  )
  attend = $derived(this.erreur?.code === 'maj_travail' || this.erreur?.code === 'maj_demande')

  bande = $derived.by((): 'avance' | 'echec' | 'proposee' | 'faite' | null => {
    if (!this.etat) return null
    if (this.avance) return 'avance'
    if (this.remise) return null
    if (this.erreur && !this.attend) return 'echec'
    if (this.trouvee) return 'proposee'
    return this.etat.faite ? 'faite' : null
  })
  nouveautes = $derived.by((): Nouveautes | null => {
    const { trouvee, etat } = this
    if (trouvee) return etat?.notes?.trim() ? { version: trouvee, notes: etat.notes } : null
    const gardees = lire<Nouveautes | null>('nouveautes', null)
    return gardees?.version === etat?.faite ? gardees : null
  })

  recevoir = (etat: MiseAJour) => {
    this.etat = etat
    if (etat.phase === 'telechargement') this.refus = null
  }
  private async demander(faire: Promise<MiseAJour | null>) {
    const avant = this.etat
    const etat = await faire
    if (this.etat === avant) this.etat = etat
  }
  lire() {
    return this.demander(this.moteur().lireMiseAJour())
  }
  chercher() {
    return this.demander(this.moteur().chercherMiseAJour())
  }

  async installer() {
    this.remise = false
    try {
      if (!this.trouvee) await this.chercher()
      if (this.nouveautes) garder('nouveautes', this.nouveautes)
      if (this.trouvee) await this.moteur().installerMiseAJour()
      else this.refus = null
    } catch (cause) {
      this.refus = enErreur(cause)
    }
  }
  plusTard() {
    this.remise = true
  }

  suivre(travail: boolean, demande: boolean) {
    if (!this.attend) return void (this.attendu = false)
    if (this.erreur?.code === 'maj_travail' ? travail : demande) this.attendu = true
    else if (this.attendu) this.refus = null
  }
}
