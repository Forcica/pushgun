import type { Arret } from '../moteur'
import type {
  Assistant,
  AvancementDossiers,
  Content,
  ImageRecue,
  MiseAJour,
  Steam,
  Tache,
} from '../types'
import { parametres } from './donnees'

export const scene = parametres.get('scene') ?? 'jour'
export const vitesse = Number(parametres.get('vitesse')) || 1
export const lent = scene.startsWith('lent')

export const pause = (ms: number) => new Promise<void>((suite) => setTimeout(suite, ms / vitesse))

export class Canal<T> {
  private suites = new Set<(valeur: T) => void>()
  ecouter = async (suite: (valeur: T) => void): Promise<Arret> => {
    this.suites.add(suite)
    return () => this.suites.delete(suite)
  }
  emettre(valeur: T) {
    for (const suite of this.suites) suite(structuredClone(valeur))
  }
}

export const canaux = {
  steam: new Canal<Steam>(),
  content: new Canal<Content>(),
  image: new Canal<ImageRecue>(),
  tache: new Canal<Tache>(),
  taches: new Canal<Tache[]>(),
  avancement: new Canal<AvancementDossiers>(),
  assistant: new Canal<Assistant>(),
  miseAJour: new Canal<MiseAJour>(),
  montrer: new Canal<null>(),
}
