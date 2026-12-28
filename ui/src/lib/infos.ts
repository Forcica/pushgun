import { tailleAvant, type Asset } from './assets'
import { nomDuDossier } from './chemins'
import { nombre, taille } from './formats'
import { t } from './langue.svelte'
import { cheminLisible } from './lisible'
import type { Apercu } from './types'

export interface Info {
  valeur: string
  legende: string
  nom?: boolean
}

const dossierDe = (chemin: string) =>
  cheminLisible(chemin.slice(0, Math.max(0, chemin.lastIndexOf('/')))) || t('milieu.racine')

export const infoDuNom = (chemin: string): Info => ({
  valeur: cheminLisible(nomDuDossier(chemin)),
  legende: dossierDe(chemin),
  nom: true,
})

const dimensions = ({ largeur, hauteur }: Apercu) =>
  largeur && hauteur ? t('apercu.dimensions', { largeur, hauteur }) : null

export function infoDuContenu(
  vue: Apercu | null,
  autre: Apercu | null,
  cote: 'en_ligne' | 'ici',
): Info[] {
  if (!vue) return []
  const comparer = (lire: (a: Apercu) => string | null, titre: string): Info[] => {
    const valeur = lire(vue)
    const avant = autre && lire(autre)
    if (!valeur) return []
    return [
      {
        valeur,
        legende: avant && avant !== valeur ? t(`info.${cote}`, { valeur: avant }) : titre,
      },
    ]
  }
  if (vue.genre === 'image') return comparer(dimensions, t('info.dimensions'))
  if (vue.genre === 'son')
    return comparer(
      ({ duree }) => (duree ? t('apercu.duree', { n: nombre(duree, 1) }) : null),
      t('info.duree'),
    )
  if (vue.genre === 'modele')
    return comparer(({ modele }) => modele && nombre(modele.fichiers.length), t('info.fichiers'))
  return []
}

export function infoDeLaTaille(asset: Asset, cote: 'en_ligne' | 'ici'): Info {
  const avant = tailleAvant(asset)
  return {
    valeur: taille(asset.taille),
    legende: avant ? t(`info.${cote}`, { valeur: taille(avant) }) : t('info.taille'),
  }
}
