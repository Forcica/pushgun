import { nomDuDossier } from '../chemins'
import type { Id, Reglages, Steam } from '../types'
import { plusieursChoix, premiereComparaison } from './choix'
import { DISTANT, duModele, etatsRares } from './contents'
import {
  AUTRE,
  JOUR,
  MOI,
  NOMS_DES_IMAGES,
  RACINE,
  changement,
  changementsEnormes,
  compter,
  creerContent,
  ilYA,
  mot,
  parametres,
} from './donnees'
import { ajouterDesDoublons } from './doubles'
import { calculer, ficheDe, type FicheDemo } from './fiche'
import { abimer, retourner } from './pieges'

export interface Monde {
  fiches: Map<Id, FicheDemo>
  steam: Steam
  reglages: Reglages
  premier: boolean
  lecture: boolean
  chateau: boolean
  ignores: Set<string>
  brouillons: string[]
  reconnu: boolean
  reprises: { id: Id; terminee: boolean }[]
  racineAbsente: boolean
  discordDe: string | null
  surprise: 'ligne' | 'dossier' | 'muet' | null
  lancer: Id[]
  montrer: boolean
}

function numeroter(fiches: FicheDemo[]) {
  const ici = fiches.filter((f) => f.c.dossier)
  for (const [i, f] of ici.entries()) {
    const numero = ((i * 7) % (ici.length + 6)) + 1
    f.c.titreWorkshop =
      f.c.nom =
      f.page.titre =
        mot(`Contenu du vieux port : ${f.c.nom}`, `Old harbour content: ${f.c.nom}`)
    f.c.dossier = `${RACINE}\\Pack-${numero}-${nomDuDossier(f.c.dossier!).replace(/[ ,]+/g, '-')}`
    if (f.c.date) f.c.date = f.page.majLe = Math.min(f.c.date, ilYA(((i * 5) % 17) * JOUR + 7200))
    f.c.modifieIci = ilYA(((i * 3) % 11) * JOUR + 600)
  }
}

export function preparer(scene: string): Monde {
  const liste = duModele()
  const [armes, map, sons, vehicules] = liste as [FicheDemo, FicheDemo, FicheDemo, FicheDemo]
  const monde: Monde = {
    fiches: new Map(),
    steam: { connecte: true, nom: MOI, steamId: '76561202255230000', raison: null },
    reglages: {
      dossiers: [RACINE],
      discordActif: false,
      discordConfigure: false,
      salons: [],
      exclureInutiles: false,
      joursSauvegarde: 30,
      chercheMaj: scene !== 'maj-a-la-main',
      langue: null,
    },
    premier: false,
    lecture: scene === 'lecture' || scene === 'assistant-lecture' || scene === 'doublons-lecture',
    chateau: false,
    ignores: new Set(),
    brouillons: [],
    reconnu: scene === 'reconnu',
    reprises: [],
    racineAbsente: scene === 'racine',
    discordDe: null,
    surprise: null,
    lancer: [],
    montrer: scene === 'montrer-envois',
  }

  if (scene === 'reconnu') monde.chateau = true
  if (scene === 'etats' || scene === 'nombre-connu') {
    liste.push(...etatsRares())
    monde.chateau = true
  }
  if (scene === 'nombre-connu') {
    const navires = liste.find((f) => f.c.nom === 'Navires')!
    navires.annonce = 3
    calculer(navires)
  }
  const lent = scene.startsWith('lent')
  if (scene === 'vingt-quatre' || lent)
    for (const [i, nom] of [
      'Bancs',
      'Clôtures',
      'Drapeaux',
      'Fontaines',
      'Gradins',
      'Horloges',
      'Kiosques',
      ...(lent ? ['Lanternes', 'Moulins'] : []),
    ].entries())
      liste.push(
        ficheDe(creerContent(nom, NOMS_DES_IMAGES[i % NOMS_DES_IMAGES.length]!, 0.2 + i / 5)),
      )
  if (scene === 'trois-cents')
    for (let i = 1; i <= 283; i++) {
      const nom = `${['Map', 'Pack', 'Карта', 'Modèles', '🚗 Garage', 'Map'][i % 6]} ${i % 40}`
      const vignette = i % 3 ? NOMS_DES_IMAGES[i % NOMS_DES_IMAGES.length]! : null
      liste.push(
        ficheDe(
          creerContent(nom, vignette, 0.05 + (i % 37) / 20, {
            ...DISTANT,
            date: ilYA(i * 3 * JOUR),
          }),
        ),
      )
    }
  if (lent) {
    monde.brouillons = ['Essais', 'Vieux modèles', 'Pack 2023', 'À trier', 'Copie', 'Tests'].map(
      (nom) => `${RACINE}\\${nom}`,
    )
    monde.premier = scene !== 'lent-ouvert'
    monde.chateau = !monde.premier
    if (scene === 'lent-sans-dossier') monde.reglages.dossiers = []
  }
  if (scene === 'enorme') {
    vehicules.dossier = changementsEnormes()
    vehicules.note = mot(
      'Ajoute 8 000 fichiers. Modifie 2 000 fichiers.',
      'Adds 8,000 files. Changes 2,000 files.',
    )
  }
  if (scene.startsWith('choix')) {
    plusieursChoix(map)
    if (scene === 'choix-ligne') monde.surprise = 'ligne'
    if (scene === 'choix-dossier') monde.surprise = 'dossier'
    if (scene === 'choix-muet') monde.surprise = 'muet'
    if (scene === 'choix-rate') map.panne = 'place_prise'
  }
  if (scene === 'trancher') {
    Object.assign(map.c, { etat: 'a_trancher', baseVersion: null })
    plusieursChoix(map)
    map.workshop.pop()
  }
  if (scene.startsWith('dates-')) premiereComparaison(armes, scene.slice(6))
  if (scene === 'echec' || scene === 'montrer-envois') {
    armes.panne = 'delai'
    sons.panne = 'place_prise'
  }
  if (scene === 'suspens') armes.panne = 'pas_visible'
  if (scene === 'croise') armes.panne = 'croise'
  if (scene === 'inattendu') armes.panne = 'inattendu'
  if (scene === 'montrer-envois') monde.lancer = [armes.c.id]
  if (scene === 'discord') {
    armes.panne = 'discord'
    Object.assign(monde.reglages, {
      discordActif: true,
      discordConfigure: true,
      salons: [
        { id: '1', nom: '', contents: null, contributeurs: false },
        { id: '2', nom: 'Cartes', contents: [map.c.id], contributeurs: true },
      ],
    })
  }
  if (scene === 'discord-recu') {
    monde.reglages.discordActif = true
    monde.discordDe = 'Léo'
  }
  if (scene === 'a-verifier') {
    Object.assign(armes.c, { etat: 'inconnu', baseVersion: null })
    armes.surPlace = false
  }
  if (scene === 'lien-douteux') {
    Object.assign(armes.c, { etat: 'inconnu', baseVersion: null })
    armes.panne = 'lien_douteux'
  }
  if (scene === 'textures') {
    armes.dossier = [
      ...['embleme', 'icone', 'bandeau', 'agrandie', 'moyenne'].map((nom) =>
        changement(`materials/essais/${nom}.vtf`, 'modifie', 700),
      ),
      changement('materials/essais/toile.vtf', 'ajoute', 700),
      changement('maps/essais.bsp', 'modifie', 41_000),
      changement('particles/essais.pcf', 'supprime', 90),
    ]
    armes.note = mot('Essaie toutes les textures.', 'Tries every texture.')
  }
  if (scene === 'numerotes') {
    armes.dossier.push(
      changement('materials/armes/ancienne_lame.vtf', 'supprime', 1100, {
        coche: true,
      }),
    )
    for (const [nom, vignette, n] of [
      [mot('Phare', 'Lighthouse'), 'port', 33],
      [mot('Phare, textures communes', 'Lighthouse, shared textures'), 'chaise', 128],
    ] as const)
      liste.push(
        ficheDe(creerContent(nom, vignette, 1.1), {
          dossier: Array.from({ length: n }, (_, i) =>
            changement(`materials/phare/mur_${i + 1}.vtf`, i % 3 ? 'ajoute' : 'modifie', 700 + i),
          ),
        }),
      )
    numeroter(liste)
  }
  if (scene === 'abimes') abimer(liste)
  if (scene === 'reprise') monde.reprises = [{ id: sons.c.id, terminee: true }]
  if (scene === 'sans-steam' || scene === 'premier-sans-steam' || scene === 'lent-sans-steam')
    monde.steam = { connecte: false, nom: null, steamId: null, raison: 'ferme' }
  if (scene.startsWith('premier')) {
    monde.premier = true
    monde.chateau = true
    if (scene !== 'premier-connu') monde.reglages.dossiers = []
  }

  if (scene === 'premier-rien') liste.length = 0
  if (scene.startsWith('doublons')) {
    liste.length = 1
    armes.c.auteur = AUTRE
    ajouterDesDoublons(armes, scene !== 'doublons-aucun')
  }

  if (scene === 'assistant-doublons') ajouterDesDoublons(armes, true)
  if (parametres.has('invisibles')) for (const f of liste) retourner(f)

  for (const f of liste) {
    calculer(f)
    if (f.workshop.length) Object.assign(f.versions[0]!, compter(f.workshop))
    monde.fiches.set(f.c.id, f)
  }
  return monde
}
