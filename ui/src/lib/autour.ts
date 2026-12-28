import { t, type Cle, type Valeurs } from './langue.svelte'

const MARQUE = '\ue000'

export function autour(cle: Cle, nom: string, valeurs: Valeurs): [avant: string, apres: string] {
  const [avant = '', ...apres] = t(cle, { ...valeurs, [nom]: MARQUE }).split(MARQUE)
  return [avant, apres.join('')]
}
