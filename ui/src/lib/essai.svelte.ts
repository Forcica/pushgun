import { enErreur } from './erreur'
import type { Erreur } from './types'

export class Essai {
  erreur = $state.raw<Erreur | null>(null)

  async faire(action: () => Promise<unknown>): Promise<boolean> {
    this.erreur = null
    try {
      await action()
      return true
    } catch (cause) {
      this.erreur = enErreur(cause)
      return false
    }
  }
}
