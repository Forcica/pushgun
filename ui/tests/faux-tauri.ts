import type { Page } from '@playwright/test'

export interface Fausse {
  commandes: string[]
  recus: Record<string, unknown>[]
  emettre(evenement: string, valeur: unknown): void
}

export function fauxTauri(premier: boolean) {
  const content = (id: string, etat: string, partiel = {}) => ({
    id,
    nom: `Essai ${id}`,
    titreWorkshop: `Essai ${id}`,
    dossier: `D:\\x\\${id}`,
    dossierNom: `Essai ${id}`,
    modifieIci: 1_798_000_000,
    vignettes: ['materials/a.vtf'],
    image: null,
    etat,
    aPublier: 0,
    decoches: 0,
    aRecuperer: 0,
    conflits: 0,
    aTelecharger: 0,
    baseVersion: 4,
    versionEnLigne: 4,
    auteur: 'Léo',
    date: 1_798_000_000,
    horsOutil: false,
    taille: 1e9,
    fichiers: 1,
    peutPublier: true,
    erreur: null,
    ...partiel,
  })
  const contents = [content('1', 'verification'), content('2', 'verification', { aPublier: 1 })]
  const suites = new Map<number, (valeur: unknown) => void>()
  const ecoutes = new Map<string, number>()
  const commandes: string[] = []
  const recus: Record<string, unknown>[] = []
  let dernier = 0
  const double = {
    chemin: 'materials/a.vtf',
    type: 'texture',
    taille: 5000,
    groupe: null,
    genre: 'identique',
    enLigne: false,
    ailleurs: [{ item: '9', titre: 'Textures', chemin: 'materials/a.vtf', taille: 5000 }],
  }
  const doublons = (id: string, liste: unknown[], collection: unknown = null) => ({
    id,
    collection,
    proposee: null,
    compares: collection ? 1 : 0,
    aTelecharger: [],
    illisibles: [],
    verifieLe: collection ? 1_798_000_000 : null,
    liste,
  })
  const COLLECTION = { item: '7', titre: 'Ma collection', contents: 2 }
  const reglages = {
    dossiers: ['D:\\x'],
    discordActif: false,
    discordConfigure: false,
    exclureInutiles: false,
    joursSauvegarde: 30,
    chercheMaj: true,
    langue: null,
    salons: [],
  }
  const reponses: Record<string, unknown> = {
    lire_reglages: reglages,
    demarrage: {
      nom: 'Essai',
      steam: { connecte: true, nom: 'Camille', steamId: '1', raison: null },
      premierLancement: premier,
      reglages,
      version: '0.1.0',
      lecture: false,
      limite: 4e9,
      langueSysteme: 'fr',
      reprises: [],
    },
    lister_contents: contents,
    lister_taches: [],
    lire_assistant: {
      niveau: 'demander',
      contents: [],
      connectes: [],
      demande: null,
      enAttente: 0,
    },
    repondre_assistant: true,
    couper_assistant: {
      niveau: 'arrete',
      contents: [],
      connectes: [],
      demande: null,
      enAttente: 0,
    },
    proposer_liens: premier ? new Promise(() => {}) : [],
    historique: [],
    vignettes: ['data:image/gif;base64,R0lGODlhAQABAAAAACw='],
    changements: {
      id: '2',
      dossier: [
        {
          chemin: 'materials/a.vtf',
          type: 'texture',
          genre: 'ajoute',
          taille: 5000,
          tailleAvant: null,
          coche: true,
          conflit: false,
          exclu: false,
          date: 1_798_000_000,
          empreinte: 'a',
          groupe: null,
        },
      ],
      workshop: [],
      noteProposee: 'Ajoute a.vtf.',
    },
    doublons: doublons('2', []),
    regler_collection: doublons('2', [double], COLLECTION),
    retirer_doublons: doublons('2', [], COLLECTION),
    'plugin:window|is_maximized': false,
  }
  Object.assign(window, {
    commandes,
    recus,
    emettre: (event: string, payload: unknown) =>
      suites.get(ecoutes.get(event)!)!({ event, id: 1, payload }),
    __TAURI_EVENT_PLUGIN_INTERNALS__: { unregisterListener: () => {} },
    __TAURI_INTERNALS__: {
      metadata: { currentWindow: { label: 'main' }, currentWebview: { label: 'main' } },
      transformCallback: (suite: (valeur: unknown) => void) => {
        suites.set(++dernier, suite)
        return dernier
      },
      invoke: async (commande: string, a: { event?: string; handler?: number }) => {
        if (commande === 'plugin:event|listen') {
          ecoutes.set(a.event!, a.handler!)
          return 1
        }
        commandes.push(commande)
        recus.push({ commande, ...a })
        if (commande === 'publier')
          throw {
            code: 'disque_plein_manque',
            valeurs: { disque: 'D:', manque: 120_000_000 },
            technique: null,
            chemin: null,
            action: 'reessayer',
          }
        if (commande === 'apercu')
          throw {
            code: 'code_de_demain',
            valeurs: {},
            technique: 'x',
            chemin: null,
            action: 'aucune',
          }
        return reponses[commande] ?? null
      },
    },
  })
}
export const emettre = (page: Page, evenement: string, valeur: unknown) =>
  page.evaluate(([nom, v]) => (window as unknown as Fausse).emettre(nom as string, v), [
    evenement,
    valeur,
  ] as const)
