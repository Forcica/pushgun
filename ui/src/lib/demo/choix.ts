import type { Changement } from '../types'
import { changement, creerVersions, modele, mot } from './donnees'
import type { FicheDemo } from './fiche'

export function plusieursChoix(f: FicheDemo) {
  const enConflit = (x: Changement) => ({ ...x, conflit: true })
  const commun = [
    changement('materials/rp_harbor/affiche.vtf', 'modifie', 2600),
    changement('materials/rp_harbor/eau.vmt', 'modifie', 1),
    changement('sound/rp_harbor/vagues.wav', 'modifie', 320),
    ...modele('models/rp_harbor/phare', 'modifie', 2400),
  ].map(enConflit)
  const bouee = 'materials/rp_harbor/bouee.vtf'
  f.dossier = [...commun, enConflit(changement(bouee, 'modifie', 500))]
  f.workshop = [
    ...commun.map((x) => ({ ...x, date: null })),
    enConflit(changement(bouee, 'supprime', 500)),
    changement('maps/rp_harbor.bsp', 'modifie', 84_000, { date: null }),
  ]
}

export function premiereComparaison(f: FicheDemo, cas: string) {
  const hier = (heures: number, minutes: number) => {
    const jour = new Date()
    jour.setDate(jour.getDate() - 1)
    return jour.setHours(heures, minutes, 0, 0) / 1000
  }
  const [publiee, apres, avant] = [hier(19, 31), hier(20, 28), hier(9, 12)]
  Object.assign(f.c, { etat: 'a_trancher', baseVersion: null, versionEnLigne: 6, date: publiee })
  f.dates = cas === 'douteuses' ? 'douteuses' : 'fiables'
  f.versions = creerVersions(f.c, null)
  f.dossier = []
  f.workshop = []
  const change = (chemin: string, conseil: 'mien' | 'leur', ko = 340) => {
    const ici = { conflit: true, conseil: cas === 'douteuses' ? null : conseil }
    f.dossier.push(
      changement(chemin, 'modifie', ko, { ...ici, date: conseil === 'mien' ? apres : avant }),
    )
    f.workshop.push(changement(chemin, 'modifie', ko, { ...ici, date: null }))
  }
  const lames = (n: number, conseil: 'mien' | 'leur') => {
    for (let i = 1; i <= n; i++) change(`materials/armes/lame_${i}.vtf`, conseil)
  }
  const seulEnLigne = (nom: string) => {
    const x = changement(`materials/armes/${nom}.vtf`, 'ajoute', 900, {
      conflit: true,
      conseil: 'leur',
      date: null,
    })
    f.workshop.push(x)
    f.dossier.push({ ...x, genre: 'supprime', tailleAvant: x.taille, coche: false })
  }
  const seulIci = () => {
    const x = changement('materials/armes/fourreau.vtf', 'ajoute', 900, {
      conflit: true,
      date: avant,
    })
    f.dossier.push(x)
    f.workshop.push({ ...x, genre: 'supprime', tailleAvant: x.taille })
  }
  const ajouts = (n: number) => {
    for (let i = 1; i <= n; i++)
      f.dossier.push(changement(`materials/armes/garde_${i}.vtf`, 'ajoute', 340, { date: apres }))
  }
  switch (cas) {
    case 'recents':
      lames(20, 'mien')
      return ajouts(3)
    case 'un':
      return change('materials/armes/icone.vtf', 'mien', 1)
    case 'anciens':
      return lames(8, 'leur')
    case 'en-ligne':
      seulEnLigne('pommeau')
      return seulEnLigne('dague')
    case 'melange':
      lames(4, 'mien')
      return change('materials/armes/icone.vtf', 'leur', 1)
    case 'partiel':
      lames(4, 'mien')
      return seulIci()
    case 'douteuses':
      return lames(5, 'mien')
    case 'ajouts':
      ajouts(13)
      Object.assign(f.c, { etat: 'a_publier', baseVersion: 6 })
      f.note = mot('Ajoute 13 gardes.', 'Adds 13 guards.')
  }
}
