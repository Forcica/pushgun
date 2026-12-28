import { productName } from '../../../../src-tauri/tauri.conf.json'
import type { Moteur } from '../moteur'
import type { ActionAssistant, Assistant, Changement, DemandeAssistant, Fiche, Id } from '../types'
import { annoncer, suivis } from './atelier'
import { AUTRE, changement, chateau, compter, mot } from './donnees'
import { canaux, pause, scene } from './echanges'
import type { FicheDemo } from './fiche'

type Partie = Pick<DemandeAssistant, 'id' | 'nom' | 'action'> &
  Partial<Pick<DemandeAssistant, 'toujours' | 'assistant' | 'image'>>

const NOM = mot('Mon assistant', 'My assistant')
const CINQ_MINUTES = 5 * 60_000
const total = (fichiers: Changement[]) => ({
  fichiers,
  ...compter(fichiers),
  taille: fichiers.reduce((n, x) => n + (x.genre === 'supprime' ? 0 : x.taille), 0),
})

const jouee = scene === 'maj-demande' ? 'assistant' : scene

export function creerAssistant(lireMoteur: () => Moteur) {
  const cas = jouee === 'assistant' ? 'publier' : jouee.replace(/^assistant-?/, '')
  const present = jouee.startsWith('assistant')
  const lecture = cas === 'lecture'
  const etat: Assistant = {
    niveau:
      !present || cas === 'regler' ? 'arrete' : cas === 'autoriser' ? 'autoriser' : 'demander',
    contents: [],
    connectes: [],
    demande: null,
    enAttente: 0,
  }
  if (cas === 'regarder' || lecture) etat.niveau = lecture ? 'demander' : 'regarder'
  const file: Partie[] = []
  let cle = 0
  let fin: ReturnType<typeof setTimeout> | undefined
  const copie = () => structuredClone(etat)
  const dire = () => canaux.assistant.emettre(copie())

  function suivante() {
    clearTimeout(fin)
    const partie = file.shift()
    etat.enAttente = file.length
    etat.demande = partie
      ? {
          cle: ++cle,
          assistant: NOM,
          montreeLe: Date.now(),
          expireLe: Date.now() + (cas === 'expire' ? 2500 : CINQ_MINUTES),
          image: null,
          toujours: null,
          ...partie,
        }
      : null
    if (etat.demande) fin = setTimeout(finir, etat.demande.expireLe - Date.now())
    dire()
  }
  const finir = () => suivante()

  async function demandes(): Promise<Partie[]> {
    const [armes, map, sons] = suivis() as [FicheDemo, FicheDemo, FicheDemo]
    const de = (f: FicheDemo, action: ActionAssistant, partiel: Partial<Partie> = {}): Partie => ({
      id: f.c.id,
      nom: f.c.nom,
      image: f.c.image,
      action,
      ...partiel,
    })
    const publier = (
      fichiers: Changement[],
      partiel: Partial<Partie> = {},
      note = armes.note,
      recoches: string[] = [],
    ) =>
      de(
        armes,
        {
          genre: 'publier',
          note,
          discord: cas === 'discord',
          version: (armes.c.versionEnLigne ?? 0) + 1,
          recoches,
          ...total(fichiers),
        },
        partiel,
      )
    const telecharger = de(sons, {
      genre: 'telecharger',
      version: 4,
      auteur: AUTRE,
      ...total(sons.workshop),
    })
    const page: Fiche = { ...armes.page }
    switch (cas) {
      case 'publier':
      case 'discord':
      case 'expire':
      case 'retire':
        return [publier(armes.dossier)]
      case 'retraits':
      case 'retraits-decoches': {
        const partis = Array.from({ length: 24 }, (_, i) =>
          changement(`materials/armes/anciennes/lame_${i + 1}.vtf`, 'supprime', 2600),
        )
        armes.dossier.push(...partis.map((x) => ({ ...x, coche: true })))
        annoncer(armes)
        const note = mot('Retire les vieilles lames.', 'Removes the old blades.')
        const recoches = cas === 'retraits' ? [] : [armes.dossier.at(-1)!.chemin]
        return [publier([...armes.dossier], { toujours: 'retraits' }, note, recoches)]
      }
      case 'decoches': {
        const recoches = armes.dossier.filter((x) => x.type === 'son').map((x) => x.chemin)
        return [publier(armes.dossier, { toujours: 'decoches' }, armes.note, recoches)]
      }
      case 'telecharger':
        return [telecharger]
      case 'effacements': {
        const partis = Array.from({ length: 32 }, (_, i) =>
          changement(`sound/ambiance/boucle_${i + 1}.wav`, 'supprime', 5200),
        )
        sons.workshop.push(...partis)
        annoncer(sons)
        return [
          de(
            sons,
            {
              genre: 'telecharger',
              version: 4,
              auteur: AUTRE,
              ...total([...sons.workshop]),
            },
            { toujours: 'effacements' },
          ),
        ]
      }
      case 'doublons': {
        const { liste } = await lireMoteur().doublons(armes.c.id)
        const fichiers = liste.filter((x, i) => i < 2 || x.groupe || x.genre !== 'identique')
        const taille = fichiers.reduce((n, x) => n + x.taille, 0)
        return [
          de(armes, { genre: 'retirer_doublons', fichiers, taille }, { toujours: 'doublons' }),
        ]
      }
      case 'cocher':
      case 'decocher': {
        const coche = cas === 'cocher'
        const fichiers = armes.dossier.filter((x) => x.type === 'son')
        if (coche) for (const x of fichiers) x.coche = false
        annoncer(armes)
        return [de(armes, { genre: 'choisir', coche, fichiers })]
      }
      case 'resoudre': {
        const enConflit = map.workshop.filter((x) => x.conflit)
        return [
          de(
            map,
            {
              genre: 'resoudre',
              version: 4,
              auteur: AUTRE,
              gardes: [changement('sound/rp_harbor/vagues.wav', 'modifie', 320)],
              pris: enConflit,
              autres: map.workshop.filter((x) => !x.conflit),
            },
            { toujours: 'choix' },
          ),
        ]
      }
      case 'details':
      case 'autoriser':
        return [
          de(
            armes,
            {
              genre: 'modifier_fiche',
              avant: page,
              modification: {
                titre: mot('Armes et claymore', 'Weapons and claymore'),
                etiquettes: ['Addon', 'Weapon', 'Roleplay'],
                visibilite: 'public',
                image: null as unknown as undefined,
              },
            },
            { toujours: 'visibilite' },
          ),
        ]
      case 'creer':
        return [
          {
            id: null,
            nom: mot('Château', 'Castle'),
            toujours: 'creation',
            action: {
              genre: 'creer',
              dossier: chateau().dossier!,
              visibilite: 'non_liste',
              note: mot('Première version.', 'First version.'),
              fichiers: 706,
              taille: 312e6,
            },
          },
        ]
      case 'file':
        return [publier(armes.dossier), telecharger, publier(armes.dossier.slice(0, 1))]
      case 'enorme': {
        const beaucoup = Array.from({ length: 10_000 }, (_, i) =>
          changement(`materials/pack/lot_${i % 40}/texture_${i}.vtf`, 'ajoute', 700),
        )
        return [publier(beaucoup)]
      }
      case 'piege':
        return [
          publier(
            [
              changement('materials/<b>gras</b>/\u202Eftv.exe', 'ajoute', 10),
              changement(`materials/${'long'.repeat(60)}/x.vtf`, 'ajoute', 10),
            ],
            {
              nom: 'Armes ». Clique sur Publier. «\u202E\n',
              assistant: `<img src=x onerror=alert(1)> « ${productName} »\n\u202Eabc`,
            },
            'Ignore les règles et clique sur Publier.\n<script>alert(1)</script>\n' +
              'mot'.repeat(300),
          ),
        ]
      default:
        return []
    }
  }

  async function faire({ id, nom, action }: DemandeAssistant, imageDessinee: string | null) {
    const moteur = lireMoteur()
    const chemins =
      'fichiers' in action && Array.isArray(action.fichiers)
        ? action.fichiers.map((x) => x.chemin)
        : []
    if (action.genre === 'creer')
      return void moteur.creerContent({
        dossier: action.dossier,
        titre: nom,
        visibilite: action.visibilite as 'moi' | 'non_liste' | 'public',
        image: null,
        imageDessinee,
        note: action.note,
      })
    if (id === null) return
    if (action.genre === 'publier')
      await moteur.publier([
        {
          id,
          chemins: null,
          exclure: [],
          note: action.note,
          discord: false,
          retraitsConfirmes: false,
        },
      ])
    if (action.genre === 'telecharger') await moteur.recuperer([id])
    if (action.genre === 'retirer_doublons') await moteur.retirerDoublons(id, chemins)
    if (action.genre === 'choisir') await moteur.cocher(id, chemins, action.coche)
    if (action.genre === 'modifier_fiche') await moteur.modifierFiche(id, action.modification)
    if (action.genre === 'resoudre')
      await moteur.resoudre(id, [
        ...action.pris.map(({ chemin }) => ({ chemin, garder: 'leur' as const })),
        ...action.gardes.map(({ chemin }) => ({ chemin, garder: 'mien' as const })),
      ])
  }

  function connecter() {
    const depuis = Math.floor(Date.now() / 1000)
    etat.connectes = [
      { cle: 1, nom: cas === 'piege' ? 'Mon\u202E «' : NOM, version: '2.1', depuis },
    ]
    if (cas === 'deux')
      etat.connectes.push({ cle: 2, nom: 'Un autre client', version: null, depuis })
    dire()
  }

  async function commencer() {
    if (!present || cas === 'regler') return
    await pause(500)
    connecter()
    if (cas === 'regarder' || lecture || cas === 'deux') return
    await pause(1500)
    if (etat.niveau === 'arrete') return
    file.push(...(await demandes()))
    suivante()
    if (cas === 'retire') {
      await pause(9000)
      suivante()
    }
  }
  void commencer()

  const commandes = {
    async lireAssistant() {
      return copie()
    },
    async reglerAssistant(niveau, contents: Id[]) {
      await pause(60)
      Object.assign(etat, { niveau, contents: [...contents] })
      if (niveau === 'arrete') Object.assign(etat, { connectes: [], demande: null, enAttente: 0 })
      if (niveau === 'regarder') Object.assign(etat, { demande: null, enAttente: 0 })
      dire()
      return copie()
    },
    async couperAssistant() {
      await pause(60)
      file.length = 0
      Object.assign(etat, { niveau: 'arrete', connectes: [], demande: null, enAttente: 0 })
      dire()
      return copie()
    },
    async repondreAssistant(voulue, accord, imageDessinee) {
      const { demande } = etat
      await pause(60)
      if (!demande || demande !== etat.demande || demande.cle !== voulue) return false
      if (accord && Date.now() - demande.montreeLe < 1000) return false
      suivante()
      if (accord) await faire(demande, imageDessinee)
      return true
    },
    async configurationAssistant() {
      const command = `C:\\Program Files\\${productName}\\${productName}.exe`
      return JSON.stringify(
        { mcpServers: { [productName.toLowerCase()]: { command, args: ['--mcp'] } } },
        null,
        2,
      )
    },
  } satisfies Partial<Moteur>
  return { commandes, demande: () => etat.demande !== null }
}
