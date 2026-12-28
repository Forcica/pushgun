import type { NomDIcone } from '../composants/Icone.svelte'
import { app } from '../lib/application.svelte'
import type { Ligne } from '../lib/lignes'
import { compteDesChoix, nombre, pourcent, t } from '../lib/textes'

export interface Signe {
  texte?: string
  icone?: NomDIcone
  bulle: string
  teinte?: 'jaune' | 'rouge'
}

function bulleDesChoix(c: Ligne): string {
  const { differences, restants } = app.lectures.choix.de(c.id)
  if (c.conseil && app.lectures.choix.de(c.id).intact) return t('signe.a_choisir')
  if (differences.length) return compteDesChoix(differences.length, restants.length)
  return c.conflits && !c.conseil ? compteDesChoix(c.conflits) : t('signe.a_choisir')
}
export function signeDe(c: Ligne): Signe | null {
  const tache = app.taches.de(c.id)
  switch (app.contents.situation(c.id)) {
    case 'encours':
      return tache?.phase === 'attente' && app.taches.part(tache) === 0
        ? { icone: 'attente', bulle: t('signe.attend') }
        : { texte: pourcent(app.taches.part(tache!)), bulle: '' }
    case 'publier':
      return {
        texte: nombre(c.aPublier),
        icone: 'haut',
        bulle: t('signe.a_publier', { n: c.aPublier }),
      }
    case 'telecharger':
      return c.aRecuperer
        ? {
            texte: nombre(c.aRecuperer),
            icone: 'bas',
            bulle: t('signe.a_telecharger', { n: c.aRecuperer }),
          }
        : { icone: 'bas', bulle: t('signe.nouvelle_version') }
    case 'choisir':
      return { icone: 'alerte', teinte: 'jaune', bulle: bulleDesChoix(c) }
    case 'nouveau':
      return { icone: 'question', bulle: t('signe.inconnu') }
    case 'echec':
    case 'dossier':
    case 'erreur':
      return { icone: 'echec', teinte: 'rouge', bulle: t('signe.probleme') }
    case 'inconnu':
      return { icone: 'relire', bulle: t('signe.pas_verifie') }
    case 'suspens':
      return { icone: 'attente', bulle: t('signe.envoye') }
    default:
      return null
  }
}

export function etatLu(c: Ligne): string {
  const signe = signeDe(c)
  if (signe) return signe.bulle || signe.texte!
  return t(app.contents.situation(c.id) === 'distant' ? 'signe.pas_sur_ce_pc' : 'signe.a_jour')
}
