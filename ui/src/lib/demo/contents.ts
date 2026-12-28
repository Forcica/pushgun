import type { Content } from '../types'
import { AUTRE, RECENT, changement, creerContent, ilYA, modele, mot } from './donnees'
import { PANNES } from './erreurs'
import { ficheDe, type FicheDemo } from './fiche'

export const DISTANT = {
  etat: 'distant',
  dossier: null,
  fichiers: 0,
  baseVersion: null,
  modifieIci: null,
  vignettes: [] as string[],
} satisfies Partial<Content>
const RECUE = { versionEnLigne: 4, auteur: AUTRE }

const LAMES = 'materials/armes/lames.vtf'

export function duModele(): FicheDemo[] {
  const affiche = changement('materials/rp_harbor/affiche.vtf', 'modifie', 2600, { conflit: true })
  const recue = { ...RECUE, date: ilYA(RECENT) }
  return [
    ficheDe(creerContent(mot('Armes', 'Weapons'), 'epees', 1.32), {
      note: mot(
        'Ajoute la claymore et ses sons. Refait les lames.',
        'Adds the claymore and its sounds. Reworks the blades.',
      ),
      dossier: [
        changement(LAMES, 'modifie', 2600),
        changement('materials/armes/claymore.vtf', 'ajoute', 5300),
        changement('materials/armes/claymore.vmt', 'modifie', 1),
        ...modele('models/armes/claymore', 'ajoute', 3800),
        changement('sound/armes/parade_1.wav', 'ajoute', 212),
        changement('sound/armes/parade_2.wav', 'ajoute', 198),
      ],
    }),
    ficheDe(
      creerContent('Map rp_harbor', 'port', 2.41, recue),
      {
        note: mot(`Garde l'affiche de jour.`, 'Keeps the daytime poster.'),
        dossier: [affiche],
        workshop: [
          { ...affiche, date: null },
          changement('maps/rp_harbor.bsp', 'modifie', 84_000, { date: null }),
        ],
      },
      mot('Nuit sur le port.', 'Night over the harbour.'),
    ),
    ficheDe(
      creerContent(mot('Sons', 'Sounds'), 'sons', 0.64, recue),
      {
        workshop: ['fine', 'forte', 'lointaine', 'orage', 'tole', 'vitre'].map((nom) =>
          changement(`sound/pluie/${nom}.wav`, 'ajoute', 640),
        ),
      },
      mot('Ajoute 6 sons de pluie.', 'Adds 6 rain sounds.'),
    ),
    ficheDe(creerContent(mot('Véhicules', 'Vehicles'), 'voiture', 1.87), {
      note: mot('Refait la peinture de la berline.', 'Repaints the saloon car.'),
      dossier: [
        changement('materials/vehicules/berline.vtf', 'modifie', 10_500),
        ...modele('models/vehicules/ancien', 'supprime', 5100),
      ],
    }),
    ...(
      [
        [mot('Enseignes', 'Neon signs'), 'neon', 0.31],
        ['Interface', null, 0.09],
        [mot('Map gm_canyon, partie 1', 'Map gm_canyon, part 1'), null, 3.2],
        [mot('Map gm_canyon, partie 2', 'Map gm_canyon, part 2'), null, 2.7],
        [mot('Mobilier', 'Furniture'), 'chaise', 1.1],
        [mot('Nature', 'Nature'), 'foret', 2.02],
        [mot('Outils de chantier', 'Building tools'), null, 0.48],
        [mot('Particules', 'Particles'), 'meteo', 0.07],
        [mot('Personnages', 'Characters'), 'robot', 1.55],
        ['Zombies', null, 0.93],
      ] as [string, string | null, number][]
    ).map(([nom, vignette, go]) => ficheDe(creerContent(nom, vignette, go))),
    ...(
      [
        [mot('Ancienne map', 'Old map'), 1.4],
        [mot('Armes, version 2024', 'Weapons, 2024 version'), 0.8, false],
        [mot('Essai de map', 'Map test'), 2.2],
      ] as [string, number, boolean?][]
    ).map(([nom, go, surPlace = true]) =>
      ficheDe(creerContent(nom, null, go, DISTANT), { surPlace }),
    ),
  ]
}

export function etatsRares(): FicheDemo[] {
  const rare = (nom: string, go: number, partiel: Partial<Content>, suite?: Partial<FicheDemo>) =>
    ficheDe(creerContent(nom, null, go, partiel), suite)
  const lampe = changement('materials/lampes/lampe.vtf', 'modifie', 900)
  return [
    rare('Lampes', 0.42, { etat: 'inconnu', baseVersion: null, aTelecharger: 420e6 }),
    rare('Vieux port', 0.6, { horsOutil: true, auteur: null, versionEnLigne: 4 }),
    rare('Cuisine', 0.5, {
      etat: 'dossier_absent',
      erreur: PANNES.dossierAbsent('cuisine'),
    }),
    rare('Salon', 0, { etat: 'dossier_vide', fichiers: 0 }),
    rare('Radio', 0.2, {
      etat: 'erreur',
      erreur: PANNES.protege('sound/radio/generique.wav'),
    }),
    rare(
      'Gares',
      3.75,
      {},
      {
        dossier: [
          lampe,
          ...modele('models/gares/quai', 'modifie', 2100),
          changement('sound/gares/annonce.wav', 'modifie', 300),
        ],
        note: 'Modifie lampe.vtf, quai.mdl et annonce.wav.',
      },
    ),
    rare('Ponts', 4.12, {}, { dossier: [{ ...lampe }], note: 'Modifie lampe.vtf.' }),
    rare('Statues', 0.3, { peutPublier: false }, { dossier: [{ ...lampe }] }),
    rare(
      'Tentes',
      0.3,
      {},
      {
        dossier: [
          { ...lampe },
          changement('materials/tentes/toile.vtf', 'supprime', 400),
          changement('materials/tentes/corde.vtf', 'supprime', 300, { exclu: true }),
        ],
        note: 'Modifie lampe.vtf.',
        rapport: {
          interdits: [{ chemin: 'models/tentes/mesures.pdf', taille: 412_000 }],
          horsListe: ['lisez-moi.txt', 'models/tentes/tente.blend'],
        },
      },
    ),
    rare(
      'Clefs',
      0.1,
      {},
      {
        dossier: [{ ...lampe, coche: false }],
      },
    ),
    ficheDe(
      creerContent('Navires', 'port_nuit', 0.8, { ...RECUE, date: ilYA(RECENT) }),
      {
        surPlace: false,
        dossier: [{ ...lampe }],
        workshop: [changement('models/navires/voile.vtf', 'ajoute', 900)],
      },
      mot('Ajoute une voile.', 'Adds a sail.'),
    ),
  ]
}
