export type Id = string

export interface Steam {
  connecte: boolean
  nom: string | null
  steamId: string | null
  raison: 'ferme' | 'hors_ligne' | 'jeu_absent' | null
}

export type ActionErreur =
  | 'reessayer'
  | 'recuperer'
  | 'ouvrir_steam'
  | 'choisir_dossier'
  | 'ouvrir_page'
  | 'ouvrir_dossier'
  | 'aucune'

export interface Erreur {
  code: string
  valeurs: Record<string, string | number>
  technique: string | null
  chemin: string | null
  action: ActionErreur
}

// ─── Contents ────────────────────────────────────────────────────────────────────────────────────

export type EtatContent =
  | 'inconnu'
  | 'verification'
  | 'a_jour'
  | 'a_publier'
  | 'a_recuperer'
  | 'recuperer_puis_publier'
  | 'conflit'
  | 'a_trancher'
  | 'dossier_vide'
  | 'dossier_absent'
  | 'erreur'
  | 'distant'

export interface Content {
  id: Id
  nom: string
  titreWorkshop: string
  dossier: string | null
  dossierNom: string | null
  image: string | null
  etat: EtatContent
  aPublier: number
  decoches: number
  aRecuperer: number | null
  conflits: number | null
  conseil: Garder | null
  raisonConseil: RaisonConseil | null
  aTelecharger: number | null
  baseVersion: number | null
  versionEnLigne: number | null
  auteur: string | null
  date: number | null
  modifieIci: number | null
  vignettes: string[]
  horsOutil: boolean
  taille: number
  fichiers: number
  peutPublier: boolean
  erreur: Erreur | null
}

// ─── Fichiers ────────────────────────────────────────────────────────────────────────────────────

export type Cote = 'dossier' | 'workshop'
export type Genre = 'ajoute' | 'modifie' | 'supprime'
export type Garder = 'mien' | 'leur'

type RaisonConseil =
  'plus_recents' | 'plus_anciens' | 'seulement_en_ligne' | 'melange' | 'dates_douteuses'

export type TypeAsset =
  'texture' | 'materiau' | 'modele' | 'son' | 'map' | 'particules' | 'police' | 'autre'

export interface Changement {
  chemin: string
  type: TypeAsset
  genre: Genre
  taille: number
  tailleAvant: number | null
  coche: boolean
  conflit: boolean
  conseil: Garder | null
  exclu: boolean
  date: number | null
  empreinte: string
  groupe: string | null
}

export interface Changements {
  id: Id
  dossier: Changement[]
  workshop: Changement[] | null
  noteProposee: string
}

export interface Choix {
  chemin: string
  garder: Garder
}

export interface Apercu {
  genre: 'image' | 'son' | 'texte' | 'modele' | 'aucun'
  url: string | null
  texte: string | null
  largeur: number | null
  hauteur: number | null
  format: string | null
  duree: number | null
  frequence: number | null
  onde: number[] | null
  modele: {
    fichiers: { chemin: string; taille: number }[]
    materiaux: { chemin: string; dans: Id | null }[]
  } | null
}

// ─── Envois ──────────────────────────────────────────────────────────────────────────────────────

export interface DemandeEnvoi {
  id: Id
  chemins: string[] | null
  exclure: string[]
  note: string
  discord: boolean
  retraitsConfirmes: boolean
}

export interface Rapport {
  id: Id
  interdits: { chemin: string; taille: number }[]
  inutiles: { chemin: string; taille: number }[]
  doublons: { chemin: string; autreId: Id; autreNom: string; identique: boolean }[]
  horsListe: string[]
  taille: number
  tailleSansInutiles: number
  limite: number
}

type Phase =
  | 'attente'
  | 'controle'
  | 'verification'
  | 'gma'
  | 'steam'
  | 'telechargement'
  | 'application'
  | 'discord'
  | 'fini'
  | 'bloque'
  | 'echec'
  | 'annule'

export type Sens = 'publier' | 'recuperer' | 'comparer' | 'doublons'

export interface Tache {
  cle: number
  id: Id
  sens: Sens
  prete: boolean
  phase: Phase
  fait: number
  total: number
  annulable: boolean
  version: number | null
  envoyes: number | null
  dureeMs: number | null
  essai: number
  erreur: Erreur | null
}

export interface Version {
  version: number
  auteur: string
  date: number
  note: string
  ajoutes: number
  modifies: number
  supprimes: number
  enLigne: boolean
  base: boolean
  horsOutil: boolean
}

// ─── Dossiers ────────────────────────────────────────────────────────────────────────────────────

export interface LienPropose {
  dossier: string | null
  id: Id | null
  origine: 'gmpublisher' | 'contenu' | 'titre' | 'aucune'
  nom: string
  titreWorkshop: string | null
  image: string | null
  taille: number | null
  fichiers: number | null
  vide: boolean
  ignore: boolean
  majLe: string | null
  aTelecharger: number | null
  types: { type: TypeAsset; nombre: number; taille: number }[]
}

export interface AvancementDossiers {
  fait: number
  total: number
  dossier: string | null
}

// ─── Page Workshop ───────────────────────────────────────────────────────────────────────────────

export type Visibilite = 'moi' | 'amis' | 'non_liste' | 'public'

export interface Creation {
  dossier: string
  titre: string
  visibilite: Exclude<Visibilite, 'amis'>
  image: string | null
  imageDessinee: string | null
  note: string
}

export interface Fiche {
  id: Id
  titre: string
  etiquettes: string[]
  visibilite: Visibilite
  image: string | null
  abonnes: number | null
  creeLe: number
  majLe: number
  taille: number
}

export interface ModificationFiche {
  titre?: string
  etiquettes?: string[]
  visibilite?: Visibilite
  image?: string
}

export interface ImageRecue {
  id: Id
  image: string
}

// ─── Démarrage et réglages ───────────────────────────────────────────────────────────────────────

export interface Demarrage {
  nom: string
  steam: Steam
  premierLancement: boolean
  reglages: Reglages
  version: string
  lecture: boolean
  limite: number
  langueSysteme: string
  reprises: { id: Id; terminee: boolean }[]
}

export interface Reglages {
  dossiers: string[]
  discordActif: boolean
  discordConfigure: boolean
  exclureInutiles: boolean
  joursSauvegarde: number
  langue: string | null
  chercheMaj: boolean
  salons: Salon[]
}

export interface Salon {
  id: string
  nom: string
  contents: Id[] | null
  contributeurs: boolean
}

export interface SalonVoulu {
  id: string | null
  nom: string
  url: string | null
  contents: Id[] | null
  contributeurs: boolean
}

export interface Destination {
  nom: string
  de: string | null
}

// ─── Mises à jour ────────────────────────────────────────────────────────────────────────────────

export interface MiseAJour {
  phase: 'rien' | 'recherche' | 'a_jour' | 'disponible' | 'telechargement' | 'installation'
  portable: boolean
  version: string | null
  notes: string | null
  date: number | null
  fait: number
  total: number | null
  verifieLe: number | null
  faite: string | null
  ratee: Erreur | null
}

// ─── Anti-doublon ────────────────────────────────────────────────────────────────────────────────

export type GenreDeDoublon = 'identique' | 'different' | 'copie'

export interface CollectionLue {
  item: Id
  titre: string
  contents: number
}

export interface Doublon {
  chemin: string
  type: TypeAsset
  taille: number
  groupe: string | null
  genre: GenreDeDoublon
  enLigne: boolean
  ailleurs: { item: Id; titre: string; chemin: string; taille: number }[]
}

export interface Doublons {
  id: Id
  collection: CollectionLue | null
  proposee: CollectionLue | null
  compares: number
  aTelecharger: { item: Id; titre: string; taille: number }[]
  illisibles: { item: Id; titre: string | null }[]
  verifieLe: number | null
  liste: Doublon[]
}

// ─── Assistant ───────────────────────────────────────────────────────────────────────────────────

export type Niveau = 'arrete' | 'regarder' | 'demander' | 'autoriser'

export interface Assistant {
  niveau: Niveau
  contents: Id[]
  connectes: { cle: number; nom: string; version: string | null; depuis: number }[]
  demande: DemandeAssistant | null
  enAttente: number
}

export interface DemandeAssistant {
  cle: number
  assistant: string
  montreeLe: number
  expireLe: number
  id: Id | null
  nom: string
  image: string | null
  toujours:
    | 'creation'
    | 'visibilite'
    | 'retraits'
    | 'choix'
    | 'decoches'
    | 'effacements'
    | 'doublons'
    | null
  action: ActionAssistant
}

interface CompteDeFichiers {
  fichiers: Changement[]
  ajoutes: number
  modifies: number
  supprimes: number
  taille: number
}

export type ActionAssistant =
  | ({
      genre: 'publier'
      note: string
      discord: boolean
      version: number | null
      recoches: string[]
    } & CompteDeFichiers)
  | ({ genre: 'telecharger'; version: number | null; auteur: string | null } & CompteDeFichiers)
  | { genre: 'choisir'; coche: boolean; fichiers: Changement[] }
  | {
      genre: 'resoudre'
      version: number | null
      auteur: string | null
      gardes: Changement[]
      pris: Changement[]
      autres: Changement[]
    }
  | { genre: 'retirer_doublons'; fichiers: Doublon[]; taille: number }
  | { genre: 'modifier_fiche'; avant: Fiche; modification: ModificationFiche }
  | {
      genre: 'creer'
      dossier: string
      visibilite: Visibilite
      note: string
      fichiers: number
      taille: number
    }
