import type { Id, Tache } from '../types'
import { canaux, pause, scene, vitesse } from './echanges'
import { PANNES } from './erreurs'
import { calculer, type FicheDemo } from './fiche'
import { preparer } from './scenes'

export const monde = preparer(scene)
export const suivis = () => [...monde.fiches.values()]

export const fiche = (id: Id): FicheDemo => {
  const f = monde.fiches.get(id)
  if (!f) throw PANNES.inattendu(`unknown id ${id}`)
  return f
}
export const annoncer = (f: FicheDemo) => canaux.content.emettre(calculer(f))
export const exigerEcriture = () => {
  if (monde.lecture) throw PANNES.lecture()
}
export const exigerSteam = () => {
  if (!monde.steam.connecte) throw PANNES.ferme()
}

// ─── Tâches ──────────────────────────────────────────────────────────────────────────────────────

export const taches: Tache[] = []
let derniereCle = 0

export function maj(tache: Tache, partiel: Partial<Tache>) {
  Object.assign(tache, partiel)
  canaux.tache.emettre(tache)
}
export function lancer(ids: Id[], sens: Tache['sens']): Tache[] {
  const nouvelles = ids.map((id) => creerTache(id, sens))
  canaux.taches.emettre(taches)
  return nouvelles
}
function creerTache(id: Id, sens: Tache['sens']): Tache {
  const tache: Tache = {
    cle: ++derniereCle,
    id,
    sens,
    prete: false,
    phase: 'attente',
    fait: 0,
    total: 0,
    annulable: true,
    version: null,
    envoyes: null,
    dureeMs: null,
    essai: 1,
    erreur: null,
  }
  taches.push(tache)
  return tache
}
export const annulee = (tache: Tache) => tache.phase === 'annule'

export async function avancer(
  tache: Tache,
  total: number,
  duree: number,
  jusque = 1,
): Promise<boolean> {
  const pas = Math.max(4, Math.round(duree / vitesse / 90))
  for (let i = 1; i <= pas; i++) {
    if (annulee(tache)) return false
    maj(tache, { total, fait: Math.round((total * jusque * i) / pas) })
    await pause(duree / pas)
  }
  return !annulee(tache)
}
