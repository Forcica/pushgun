import { app } from '../../lib/application.svelte'
import type { Element, EtatDAsset } from '../../lib/assets'
import { etatConnu } from '../../lib/etat'
import type { Ligne } from '../../lib/lignes'
import { t } from '../../lib/textes'

export function pourquoiVide(c: Ligne): string {
  if (c.lien) return t('milieu.dossier_inconnu')
  switch (etatConnu(c)) {
    case 'distant':
      return t('milieu.sans_dossier')
    case 'dossier_vide':
    case 'dossier_absent':
      return t('milieu.dossier_perdu')
    case 'a_jour':
    case 'a_publier':
      return t('milieu.aucun_changement')
    case 'inconnu':
    case 'erreur':
      return t('milieu.apres_verification')
    default:
      return c.horsOutil ? t('milieu.apres_verification') : t('milieu.apres_telechargement')
  }
}

export function etatDe(c: Ligne, e: Element): EtatDAsset {
  if (!e.difference) return e.genre
  return app.lectures.choix.de(c.id).garde(e.cle) ? 'choisi' : 'choix'
}

export function doubleDe(c: Ligne, e: Element): string | null {
  if (c.lien || e.difference || e.genre === 'supprime') return null
  const { signales } = app.doublons.de(c.id)
  const trouves = e.changements.flatMap((x) => signales.get(x.chemin) ?? [])
  const trouve = trouves.find((x) => x.genre === 'different') ?? trouves[0]
  if (!trouve) return null
  return t(trouve.genre === 'identique' ? 'signe.double' : 'signe.meme_nom', {
    nom: trouve.ailleurs[0]!.titre,
  })
}
