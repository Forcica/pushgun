import type { CasDeChoix } from './assets'
import { nomCourt } from './chemins'
import { etatConnu, type Groupe, type Situation } from './etat'
import { dateRelative, dateSure, enGo, quand, taille } from './formats'
import { langue, t, type Cle } from './langue.svelte'
import type { Ligne } from './lignes'
import { lisible } from './lisible'
import { litEnLigne } from './taches'
import type { Changement, Erreur, Sens, Tache, TypeAsset, Version } from './types'

export * from './formats'
export { t }

export interface Fini {
  sens: Sens
  le: number
  fichiers: number
  retires: number
  remplaces: boolean
}

export interface Lecteur {
  moi: string | null
  maintenant: number
}

type AvecAuteur = { auteur: string | null; horsOutil: boolean }

export const autrui = ({ auteur, horsOutil }: AvecAuteur, moi: string | null) =>
  horsOutil || !auteur || auteur === moi ? null : auteur

const estDeMoi = ({ auteur, horsOutil }: AvecAuteur, moi: string | null) =>
  !horsOutil && auteur !== null && auteur === moi

// ─── Erreurs ─────────────────────────────────────────────────────────────────────────────────────

export const estDe = (famille: string, { code }: Pick<Erreur, 'code'>) =>
  code === famille || code.startsWith(`${famille}_`)

const OCTETS = ['taille', 'surplus', 'manque', 'limite']

export interface ErreurDite {
  titre: string
  detail: string
  enLigne: string | null
}

export function phrasesDErreur(e: Erreur): ErreurDite {
  const { page, envoi, ...reste } = e.valeurs
  const valeurs = Object.fromEntries(
    Object.entries(reste).map(([nom, valeur]) => [
      nom,
      OCTETS.includes(nom) && typeof valeur === 'number' ? taille(valeur) : valeur,
    ]),
  )
  const dite = (code: string) => {
    const titre = langue.dire(`erreur.${code}.titre`, valeurs)
    const detail = langue.dire(`erreur.${code}.detail`, valeurs)
    return titre === null || detail === null ? null : { titre, detail }
  }
  let phrases: { titre: string; detail: string } | null = null
  try {
    phrases = dite(e.code)
  } catch {}
  return {
    ...(phrases ?? dite('inattendu')!),
    enLigne:
      page !== undefined
        ? langue.dire(`creation.page_${page}`)
        : envoi !== undefined
          ? langue.dire(`envoi.${envoi}`)
          : null,
  }
}

export function boutonDErreur(e: Erreur): string | null {
  if (estDe('lien_douteux', e)) return t('agir.erreur_lien')
  switch (e.action) {
    case 'ouvrir_steam':
      return t('bande.ouvrir_steam')
    case 'choisir_dossier':
      return t('agir.choisir_dossier')
    case 'ouvrir_page':
      return t('agir.erreur_page')
    case 'ouvrir_dossier':
      return t('agir.erreur_dossier')
    default:
      return null
  }
}

// ─── Contents ────────────────────────────────────────────────────────────────────────────────────

export function sousLeNom(c: Ligne, groupe: Groupe, { moi, maintenant }: Lecteur): string {
  if (groupe === 'regler') {
    if (c.etat === 'nouveau') return t('signe.inconnu')
    return t(etatConnu(c) === 'inconnu' || c.horsOutil ? 'signe.pas_verifie' : 'signe.probleme')
  }
  const auteur = groupe === 'telecharger' || groupe === 'choisir' ? autrui(c, moi) : null
  if (c.debut) return auteur ? t('gauche.debut_par', { debut: c.debut, auteur }) : c.debut
  if (dateSure(c.date, maintenant) === null) return enGo(c.taille)
  return auteur
    ? t('historique.par', { auteur, date: dateRelative(c.date, maintenant) })
    : t('gauche.publie', { date: quand(c.date, maintenant) })
}

function dernierePublication(c: Ligne, { moi, maintenant }: Lecteur): string | null {
  if (dateSure(c.date, maintenant) === null) return null
  const date = quand(c.date, maintenant)
  const auteur = autrui(c, moi)
  const cle = auteur ? 'publie_par' : estDeMoi(c, moi) ? 'publie_par_toi' : 'publie'
  return c.debut
    ? t(`entete.debut_${cle}`, { debut: c.debut, date, auteur: auteur ?? '' })
    : t(`entete.${cle}`, { date, auteur: auteur ?? '' })
}

// ─── État ────────────────────────────────────────────────────────────────────────────────────────

function phraseDuChoix(c: Ligne, moi: string | null, types: TypeAsset[], fichiers: number): string {
  if (etatConnu(c) === 'a_trancher')
    return c.raisonConseil
      ? t(`etat.premiere.${c.raisonConseil}`, { n: fichiers })
      : t('etat.differents')
  const auteur = autrui(c, moi)
  const n = types.length || (c.conflits ?? 0)
  if (!auteur) return t('etat.change_des_deux_cotes', { n })
  return n === 1
    ? t(`etat.meme_asset.${types[0] ?? 'autre'}`, { auteur })
    : t('etat.memes_assets', { auteur })
}

function phraseDuTelechargement(c: Ligne, moi: string | null): string {
  const auteur = autrui(c, moi)
  if (auteur) return t('etat.nouvelle_version_de', { auteur })
  return t(estDeMoi(c, moi) ? 'etat.ma_nouvelle_version' : 'etat.nouvelle_version')
}

interface Contexte {
  tache: Tache | undefined
  fini: Pick<Fini, 'sens' | 'le'> | undefined
  aChoisir: TypeAsset[]
  fichiersAChoisir?: number
  lecteur: Lecteur
}

export function phraseDEtat(c: Ligne, situation: Situation, contexte: Contexte): string {
  const calme = situation === 'publier' || (situation === 'jour' && !c.decoches && !contexte.fini)
  const publication = calme ? dernierePublication(c, contexte.lecteur) : null
  if (publication) return publication
  const phrase = phraseDeSituation(c, situation, contexte)
  return c.debut ? t('entete.debut_et_phrase', { debut: c.debut, phrase }) : phrase
}

function phraseDeSituation(
  c: Ligne,
  situation: Situation,
  { tache, fini, aChoisir, fichiersAChoisir = 0, lecteur }: Contexte,
): string {
  switch (situation) {
    case 'encours':
      return t(tache?.phase === 'attente' ? 'etat.attend' : 'etat.en_cours')
    case 'echec':
      return t(`etat.echec_${tache && tache.sens !== 'doublons' ? tache.sens : 'comparer'}`)
    case 'suspens':
      return t('etat.envoye')
    case 'nouveau':
      return t('etat.dossier_inconnu')
    case 'distant':
      return t('etat.pas_sur_ce_pc')
    case 'inconnu':
      return t(c.horsOutil ? 'etat.autre_outil' : 'etat.pas_verifie')
    case 'dossier':
      return t(etatConnu(c) === 'dossier_vide' ? 'etat.dossier_vide' : 'etat.dossier_absent')
    case 'erreur':
      return t('etat.erreur')
    case 'choisir':
      return phraseDuChoix(c, lecteur.moi, aChoisir, fichiersAChoisir)
    case 'telecharger':
      return phraseDuTelechargement(c, lecteur.moi)
    case 'publier':
      return t('etat.a_publier')
    case 'jour': {
      if (c.etat === 'verification') return t('etat.a_jour_avant')
      if (c.decoches) return t('etat.sauf_decoches', { n: c.decoches })
      if (!fini) return t('etat.a_jour')
      const date = quand(fini.le, lecteur.maintenant)
      return t(fini.sens === 'publier' ? 'etat.publie' : 'etat.telecharge', { date })
    }
  }
}

// ─── Tout lancer ─────────────────────────────────────────────────────────────────────────────────

const GESTES = ['publier', 'telecharger', 'verifier'] as const
export function toutFaire(lignes: { action: (typeof GESTES)[number] }[]): string {
  const gestes = GESTES.filter((geste) => lignes.some((l) => l.action === geste))
  return t(`tout.faire.${gestes.join('_')}` as Cle, { n: lignes.length })
}

// ─── Notes et envois ─────────────────────────────────────────────────────────────────────────────

export function noteRecue(version: Version, moi: string | null): string {
  const { note } = version
  const auteur = autrui(version, moi)
  if (auteur) return t('agir.note_de', { auteur, note })
  return estDeMoi(version, moi) ? t('agir.ma_note', { note }) : t('agir.note_sans_auteur', { note })
}

export function avancement(tache: Tache): string {
  if (tache.essai > 1) return t('avancement.essai', { essai: tache.essai })
  if (tache.phase === 'attente') return t('avancement.attend')
  return t(litEnLigne(tache) ? 'avancement.lecture_en_ligne' : `avancement.${tache.sens}`)
}

export function signature(version: Version, { moi, maintenant }: Lecteur): string {
  const date = dateRelative(version.date, maintenant)
  if (estDeMoi(version, moi)) return t('historique.par_toi', { date })
  const auteur = autrui(version, moi)
  return auteur ? t('historique.par', { auteur, date }) : date
}

export const noteOuRien = (v: Version) =>
  v.horsOutil ? t('historique.autre_outil') : lisible(v.note) || t('historique.sans_note')

export function boutonDuTelechargement(changements: Changement[] | null, n: number | null) {
  const [seul, ...autres] = changements ?? []
  if (seul && !autres.length)
    return seul.genre === 'supprime'
      ? t('agir.telecharger_version')
      : t('agir.telecharger_fichier', { fichier: nomCourt(seul.chemin) })
  return n ? t('agir.telecharger', { n }) : t('agir.telecharger_version')
}

// ─── Choix ───────────────────────────────────────────────────────────────────────────────────────

export const compteDesChoix = (n: number, restants = n) =>
  restants === 0
    ? t('signe.pret')
    : t(restants === n ? 'choix.a_faire' : 'choix.restants', { n: restants })

export function etapeUne(gardes: TypeAsset[], autres: Changement[], auteur: string | null): string {
  const reste = t(`choix.reste.${gardes.length === 1 ? gardes[0]! : 'plusieurs'}`)
  if (!autres.length) return t('choix.etape_1', { reste })
  const n = autres.length
  const fichier = nomCourt(autres[0]!.chemin)
  const arrive =
    n === 1
      ? auteur
        ? t('choix.autres.fichier_de', { auteur, fichier })
        : t('choix.autres.fichier', { fichier })
      : auteur
        ? t('choix.autres.fichiers_de', { auteur, n })
        : t('choix.autres.fichiers', { n })
  return t('choix.etape_1_et_autres', { autres: arrive, reste })
}

export const titreDeLAutre = (auteur: string | null) =>
  auteur ? t('choix.celle_de', { auteur }) : t('choix.celle_en_ligne')

export function absence(cas: CasDeChoix, auteur: string | null): string {
  switch (cas) {
    case 'supprime_en_ligne':
      return auteur ? t('choix.supprime_en_ligne_par', { auteur }) : t('choix.supprime_en_ligne')
    case 'supprime_chez_moi':
      return t('choix.supprime_ici')
    case 'seul_chez_moi':
      return t('choix.pas_en_ligne')
    default:
      return t('choix.pas_ici')
  }
}

const MIEN: Record<CasDeChoix, Cle> = {
  conflit: 'choix.garder_la_mienne',
  supprime_en_ligne: 'choix.garder_la_mienne',
  supprime_chez_moi: 'choix.laisser_supprime',
  seul_chez_moi: 'choix.le_garder',
  seul_en_ligne: 'choix.ne_pas_prendre',
}
export const garderLeMien = (cas: CasDeChoix) => t(MIEN[cas])

export function garderLAutre(cas: CasDeChoix, auteur: string | null): string {
  if (cas === 'supprime_en_ligne') return t('choix.supprimer_aussi')
  if (cas === 'seul_chez_moi') return t('choix.le_retirer')
  if (cas === 'seul_en_ligne') return t('choix.le_prendre')
  return auteur ? t('choix.garder_celle_de', { auteur }) : t('choix.garder_en_ligne')
}

export function phraseDAvis(noms: string[], ou: 'dossier' | 'ligne' | null): string {
  const cle = ({ dossier: 'choix.a_change_ici', ligne: 'choix.a_change_en_ligne' } as const)[ou!]
  return t(cle ?? 'choix.a_change', { n: noms.length, nom: noms[0] ?? '' })
}
