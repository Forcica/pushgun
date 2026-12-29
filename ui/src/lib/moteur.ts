import { creerMoteurTauri } from './moteur-tauri'
import type {
  Apercu,
  Assistant,
  AvancementDossiers,
  Changements,
  Choix,
  Content,
  Cote,
  Creation,
  DemandeEnvoi,
  Demarrage,
  Destination,
  Doublons,
  Fiche,
  Id,
  ImageRecue,
  LienPropose,
  MiseAJour,
  ModificationFiche,
  Niveau,
  Rapport,
  Reglages,
  SalonVoulu,
  Steam,
  Tache,
  Version,
} from './types'

export type Arret = () => void

export interface Moteur {
  demarrage(): Promise<Demarrage>
  lireReglages(): Promise<Reglages>
  ecrireReglages(reglages: Reglages): Promise<void>
  enregistrerSalon(salon: SalonVoulu): Promise<void>
  retirerSalon(id: string): Promise<void>
  testerSalon(id: string): Promise<void>
  annoncePrevue(id: Id): Promise<Destination | null>

  proposerLiens(dossiers: string[], lien: string | null): Promise<LienPropose[]>
  demanderImages(ids: Id[]): Promise<void>
  enregistrerLiens(liens: LienPropose[]): Promise<void>
  retirerLien(id: Id): Promise<void>
  creerContent(creation: Creation): Promise<Id>
  proposerDossier(id: Id, parent: string | null): Promise<string | null>
  telechargerDans(id: Id, dossier: string): Promise<void>
  fiche(id: Id): Promise<Fiche>
  modifierFiche(id: Id, modification: ModificationFiche): Promise<Fiche>

  listerContents(): Promise<Content[]>
  verifier(ids: Id[] | null): Promise<void>
  changements(id: Id): Promise<Changements>
  controler(id: Id, chemins: string[] | null): Promise<Rapport>
  apercu(id: Id, chemin: string, cote: Cote): Promise<Apercu>
  vignettes(id: Id, cote: Cote, chemins: string[]): Promise<(string | null)[]>

  apercuImage(chemin: string): Promise<string>
  comparer(ids: Id[]): Promise<void>
  cocher(id: Id, chemins: string[], coche: boolean): Promise<void>
  publier(demandes: DemandeEnvoi[]): Promise<void>
  recuperer(ids: Id[]): Promise<void>
  resoudre(id: Id, choix: Choix[]): Promise<void>

  reglerCollection(id: Id, lien: string | null): Promise<Doublons>
  doublons(id: Id): Promise<Doublons>
  chercherDoublons(id: Id, telecharger: boolean): Promise<void>
  retirerDoublons(id: Id, chemins: string[]): Promise<Doublons>
  remettreDoublons(id: Id): Promise<Doublons>

  lireAssistant(): Promise<Assistant>
  reglerAssistant(niveau: Niveau, contents: Id[]): Promise<Assistant>
  couperAssistant(): Promise<Assistant>
  repondreAssistant(cle: number, accord: boolean, imageDessinee: string | null): Promise<boolean>
  configurationAssistant(): Promise<string>

  lireMiseAJour(): Promise<MiseAJour | null>
  chercherMiseAJour(): Promise<MiseAJour>
  installerMiseAJour(): Promise<void>
  ouvrirPageMiseAJour(): Promise<void>

  listerTaches(): Promise<Tache[]>
  annulerTache(cle: number): Promise<void>
  renvoyerAnnonce(cle: number): Promise<void>
  historique(id: Id): Promise<Version[]>

  ouvrirDossier(id: Id): Promise<void>
  ouvrirPage(id: Id): Promise<void>
  ouvrirHistoriqueSteam(id: Id): Promise<void>
  ouvrirSauvegardes(): Promise<void>
  ouvrirSteam(): Promise<void>
  ouvrirJournal(): Promise<void>
  ouvrirAideDiscord(): Promise<void>
  quitter(terminer: boolean): Promise<void>

  surSteam(suite: (steam: Steam) => void): Promise<Arret>
  surContent(suite: (content: Content) => void): Promise<Arret>
  surTache(suite: (tache: Tache) => void): Promise<Arret>
  surTaches(suite: (taches: Tache[]) => void): Promise<Arret>
  surImage(suite: (recue: ImageRecue) => void): Promise<Arret>
  surAssistant(suite: (etat: Assistant) => void): Promise<Arret>
  surMiseAJour(suite: (etat: MiseAJour) => void): Promise<Arret>
  surAvancementDossiers(suite: (avancement: AvancementDossiers) => void): Promise<Arret>
  surMontrerEnvois(suite: () => void): Promise<Arret>
}

export interface Fenetre {
  deplacer(): Promise<void>
  reduire(): Promise<void>
  basculerTaille(): Promise<void>
  estAgrandie(): Promise<boolean>
  surTaille(suite: () => void): Promise<Arret>
  surFermeture(suite: () => void): Promise<Arret>
  choisirDossier(titre: string, depart: string | null): Promise<string | null>
  choisirImage(titre: string, type: string): Promise<string | null>
  copier(texte: string): Promise<void>
}

export interface Plateforme {
  moteur: Moteur
  fenetre: Fenetre
}

export async function choisirPlateforme(): Promise<Plateforme> {
  if ('__TAURI_INTERNALS__' in window) return creerMoteurTauri()
  if (__DEMO__) return (await import('./demo/moteur-demo')).creerMoteurDemo()
  throw new Error('Tauri is missing')
}
