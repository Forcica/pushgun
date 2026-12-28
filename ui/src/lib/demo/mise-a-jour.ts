import { version as ICI } from '../../../../src-tauri/tauri.conf.json'
import { garder } from '../memoire'
import type { Moteur } from '../moteur'
import { estActive } from '../taches'
import type { MiseAJour } from '../types'
import { monde, taches } from './atelier'
import { JOUR, mot, parametres, secondes } from './donnees'
import { canaux, pause, scene } from './echanges'
import { PANNES } from './erreurs'

const [majeure, mineure] = ICI.split('.').map(Number) as [number, number]
const NEUVE = `${majeure}.${mineure + 1}.0`
const NOTES = mot(
  "Les textures s'ouvrent deux fois plus vite.\r\nLa recherche trouve aussi les notes de version.\r\n\r\n" +
    'Corrigé :\r\n- Un son très court ne coupe plus le suivant.\r\n- La fenêtre retrouve sa taille.',
  'Textures open twice as fast.\r\nSearch now finds version notes too.\r\n\r\n' +
    'Fixed:\r\n- A very short sound no longer cuts the next one.\r\n- The window keeps its size.',
)
const PIEGE =
  '<img src=x onerror=alert(1)><b>gras</b> \u202Exe.vtf\n<script>alert(1)</script>\n' +
  `${'long'.repeat(60)}\n${'Une ligne de plus.\n'.repeat(80)}`
const POIDS = 38.2e6

export function creerMiseAJour(demande: () => boolean) {
  const cas = /^(?:lent-)?maj(?:-(.+))?$/.exec(scene)?.slice(1)[0]
  const existe = /^(?:lent-)?maj(?:-|$)/.test(scene)
  const etat: MiseAJour = {
    phase: 'rien',
    portable: false,
    version: null,
    notes: null,
    date: null,
    fait: 0,
    total: null,
    verifieLe: null,
    faite: cas === 'faite' ? NEUVE : null,
    ratee: cas === 'ratee' ? PANNES.maj('ratee', { version: NEUVE }) : null,
  }
  let recu = false
  let refus = ['coupee', 'refusee', 'ancienne'].find((code) => code === cas)
  if (cas === 'faite') garder('nouveautes', { version: NEUVE, notes: NOTES })

  const dire = (partiel: Partial<MiseAJour>) => {
    Object.assign(etat, partiel)
    canaux.miseAJour.emettre(etat)
  }
  const calme = () => {
    if (demande()) throw PANNES.maj('demande')
    if (taches.some(estActive)) throw PANNES.maj('travail')
  }

  async function chercher() {
    const { phase } = etat
    if (['recherche', 'telechargement', 'installation'].includes(phase)) return
    dire({ phase: 'recherche' })
    await pause(700)
    if (cas === 'hors-ligne') {
      dire({ phase })
      throw PANNES.maj('introuvable')
    }
    const verifieLe = secondes()
    if (cas === 'a-jour' || cas === 'faite') return dire({ phase: 'a_jour', verifieLe })
    dire({
      phase: 'disponible',
      version: NEUVE,
      notes: cas === 'sans-notes' ? null : cas === 'piege' ? PIEGE : NOTES,
      date: verifieLe - JOUR,
      verifieLe,
    })
  }

  async function installer() {
    calme()
    if (etat.phase !== 'disponible') return
    dire({ phase: 'telechargement', fait: 0, total: null, ratee: null })
    await pause(300)
    for (let i = 1; i <= 60 && !recu; i++) {
      dire({ fait: Math.round((POIDS * i) / 60), total: cas === 'sans-poids' ? null : POIDS })
      await pause(70)
      if (!refus || i < 25) continue
      const code = refus
      refus = undefined
      dire({ phase: 'disponible' })
      throw PANNES.maj(code, code === 'ancienne' ? { version: ICI } : {})
    }
    recu = true
    try {
      calme()
    } catch (cause) {
      dire({ phase: 'disponible' })
      throw cause
    }
    dire({ phase: 'installation' })
    await pause(3000)
    parametres.set('scene', 'maj-faite')
    location.search = `${parametres}`
    await new Promise(() => {})
  }

  if (existe && monde.reglages.chercheMaj) void pause(1500).then(() => chercher().catch(() => {}))
  return {
    version: cas === 'faite' ? NEUVE : ICI,
    commandes: {
      async lireMiseAJour() {
        return existe ? structuredClone(etat) : null
      },
      async chercherMiseAJour() {
        await chercher()
        return structuredClone(etat)
      },
      installerMiseAJour: installer,
      async ouvrirPageMiseAJour() {},
    } satisfies Partial<Moteur>,
  }
}
