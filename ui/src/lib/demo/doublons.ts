import type { Moteur } from '../moteur'
import type {
  Apercu,
  CollectionLue,
  Cote,
  DemandeEnvoi,
  Doublon,
  Doublons,
  Erreur,
  Id,
  Tache,
} from '../types'
import { creerApercu } from './apercus'
import {
  annoncer,
  annulee,
  avancer,
  exigerEcriture,
  exigerSteam,
  fiche,
  lancer,
  maj,
} from './atelier'
import { changement, mot, parametres, secondes } from './donnees'
import { AUTRES, COLLECTION, desDoublons, type Double } from './doubles'
import { pause, scene } from './echanges'
import { PANNES } from './erreurs'
import { cheminPiege, pieger } from './pieges'

type Commandes = Pick<
  Moteur,
  'reglerCollection' | 'doublons' | 'chercherDoublons' | 'retirerDoublons' | 'remettreDoublons'
>

function creerAntiDoublon() {
  const cas = scene.replace(/^doublons-?/, '')
  const pourLAssistant = scene === 'assistant-doublons'
  const avecDoublons = pourLAssistant || (scene.startsWith('doublons') && cas !== 'aucun')
  const connue = pourLAssistant || cas === 'connus'
  let liste = avecDoublons ? desDoublons() : []
  if (parametres.has('invisibles'))
    for (const d of liste) {
      pieger(d.fichier)
      if (d.la) d.la = cheminPiege(d.la)
    }
  let retires: Double[] = []
  const collections = new Map<Id, CollectionLue>()
  let derniere: CollectionLue | null = null
  let verifieLe: number | null = null
  let aTelecharger = {
    telecharger: [
      { ...AUTRES.effets, taille: 2.1e9 },
      { ...AUTRES.gares, taille: 1.9e9 },
      { item: '9200100108', titre: mot('Véhicules', 'Vehicles'), taille: 1.2e9 },
    ],
    loin: [
      { ...AUTRES.textures, taille: 3.1e9 },
      { ...AUTRES.effets, taille: 2.1e9 },
    ],
  }[cas]
  const illisibles =
    cas === 'illisibles'
      ? [
          { item: '9200100109', titre: mot('Anciens décors', 'Old scenery') },
          { item: '9200100110', titre: null },
        ]
      : []
  let refusFait = false
  let change = cas === 'change'

  if (connue) verifieLe = secondes() - 120
  const collectionDe = (id: Id) => collections.get(id) ?? (connue ? COLLECTION : null)

  function enListe(id: Id): Doublon[] {
    const { dossier } = fiche(id)
    const partis = new Set(dossier.filter((x) => x.genre === 'supprime').map((x) => x.chemin))
    const loin = Boolean(aTelecharger?.length)
    if (cas === 'loin' && loin) return []
    return liste
      .filter((d) => !partis.has(d.fichier.chemin) && !(d.loin && (loin || !aTelecharger)))
      .map(({ fichier, genre, enLigne, ailleurs, la }) => ({
        chemin: fichier.chemin,
        type: fichier.type,
        taille: fichier.taille,
        groupe: fichier.groupe,
        genre,
        enLigne,
        ailleurs: ailleurs.map((autre) => ({
          ...autre,
          chemin: la ?? fichier.chemin,
          taille: genre === 'different' ? Math.round(fichier.taille * 1.3) : fichier.taille,
        })),
      }))
  }
  function doublons(id: Id): Doublons {
    const collection = collectionDe(id)
    const absents = collection ? (aTelecharger ?? []) : []
    const lus = collection ? illisibles : []
    return structuredClone({
      id,
      collection,
      proposee: collection ? null : derniere,
      compares:
        !collection || (cas === 'loin' && absents.length)
          ? 0
          : collection.contents - 1 - absents.length - lus.length,
      aTelecharger: absents,
      illisibles: lus,
      verifieLe: collection ? verifieLe : null,
      liste: collection ? enListe(id) : [],
    })
  }

  async function chercher(tache: Tache, telecharger: boolean) {
    maj(tache, { phase: 'verification' })
    await pause(400)
    if (annulee(tache)) return
    maj(tache, { phase: 'controle' })
    await pause(400)
    if (annulee(tache)) return
    if (telecharger && aTelecharger?.length) {
      maj(tache, { phase: 'telechargement', fait: 0, total: 0 })
      const poids = aTelecharger.reduce((n, x) => n + x.taille, 0)
      if (!(await avancer(tache, poids, 2600))) return
      aTelecharger = []
    }
    verifieLe = secondes()
    maj(tache, { phase: 'fini' })
  }

  const commandes: Commandes = {
    async reglerCollection(id, lien) {
      if (lien === null) {
        collections.delete(id)
        return doublons(id)
      }
      exigerSteam()
      await pause(900)
      const numero = /(\d+)\D*$/.exec(lien)?.[1]
      if (!numero || numero.endsWith('404')) throw PANNES.collection('introuvable')
      if (numero.endsWith('500')) throw PANNES.collection('vide')
      if (numero.endsWith('200')) throw PANNES.pasUneCollection()
      derniere = COLLECTION
      collections.set(id, COLLECTION)
      verifieLe = secondes()
      return doublons(id)
    },
    async doublons(id) {
      await pause(20)
      return doublons(id)
    },
    async chercherDoublons(id, telecharger) {
      exigerSteam()
      void chercher(lancer([id], 'doublons')[0]!, telecharger)
    },
    async retirerDoublons(id, chemins) {
      exigerEcriture()
      await pause(500)
      const vises = new Set(chemins)
      const groupes = new Set(
        liste.filter((d) => vises.has(d.fichier.chemin)).map((d) => d.fichier.groupe),
      )
      const part = ({ fichier }: Double) =>
        vises.has(fichier.chemin) || (fichier.groupe !== null && groupes.has(fichier.groupe))
      if (change) {
        change = false
        const [premier] = liste
        liste = liste.slice(1)
        throw PANNES.doublonChange(premier!.fichier.chemin)
      }
      const partis = liste.filter(part)
      liste = liste.filter((d) => !part(d))
      retires.push(...partis)
      const f = fiche(id)
      const retraits = new Set(partis.map((d) => d.fichier.chemin))
      f.dossier = [
        ...f.dossier.filter((x) => !retraits.has(x.chemin)),
        ...partis
          .filter((d) => d.enLigne || d.fichier.genre === 'modifie')
          .map(({ fichier }) => ({
            ...changement(fichier.chemin, 'supprime', fichier.taille / 1000),
            groupe: fichier.groupe,
            coche: true,
          })),
      ]
      annoncer(f)
      return doublons(id)
    },
    async remettreDoublons(id) {
      exigerEcriture()
      await pause(400)
      const f = fiche(id)
      const rendus = new Set(retires.map((d) => d.fichier.chemin))
      f.dossier = [
        ...f.dossier.filter((x) => !rendus.has(x.chemin)),
        ...retires.filter((d) => !d.enLigne || refusApresEnvoi).map((d) => ({ ...d.fichier })),
      ]
      retires = []
      annoncer(f)
      return doublons(id)
    },
  }
  let refusApresEnvoi = false

  return {
    commandes,

    apercu(id: Id, chemin: string, cote: Cote): Apercu | null {
      if (!avecDoublons) return null
      const tous = liste.map((d) => d.fichier)
      if (cote === 'dossier') {
        const d = liste.find((y) => y.fichier.chemin === chemin)
        return d ? creerApercu(id, d.fichier, 'dossier', tous) : null
      }
      const d = liste.find(
        (y) => (y.la ?? y.fichier.chemin) === chemin && y.ailleurs.some((z) => z.item === id),
      )
      if (!d) return null
      if (cas === 'connus') throw PANNES.apercu()
      return creerApercu(id, d.fichier, d.genre === 'different' ? 'workshop' : 'dossier', tous)
    },

    controler({ retraitsConfirmes }: DemandeEnvoi): Erreur | null {
      if (!retires.length || refusFait || retraitsConfirmes) return null
      if (cas === 'disparu') {
        refusFait = true
        return PANNES.retrait('disparu', 3, AUTRES.textures.titre)
      }
      if (cas === 'inconnu') {
        refusFait = true
        return PANNES.retrait('inconnu', 2, AUTRES.sons.titre)
      }
      return null
    },
    apresEnvoi(_id: Id): Erreur | null {
      if (cas === 'pendant' && retires.length) {
        refusApresEnvoi = true
        return PANNES.retrait('disparu', 1, AUTRES.textures.titre)
      }
      retires = []
      return null
    },
  }
}

export const antiDoublon = creerAntiDoublon()
