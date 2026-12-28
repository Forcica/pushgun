import type { EtatDAsset } from './assets'
import { genreDe } from './brouillon.svelte'
import { GENRES_DE_DOUBLON } from './doublons'
import { lisible, nomCite } from './lisible'
import { liste, nombre, t, taille } from './textes'
import type { ActionAssistant, Changement, DemandeAssistant, Doublon, Genre, Niveau } from './types'

// ─── Demande ─────────────────────────────────────────────────────────────────────────────────────

export function titreDe(a: ActionAssistant, nom: string): string {
  switch (a.genre) {
    case 'publier': {
      const n = a.fichiers.length
      if (!a.supprimes) return t('assistant.veut.publier', { n, nom })
      const cle = a.supprimes === n ? 'publier_retraits' : 'publier_avec_retraits'
      return t(`assistant.veut.${cle}`, { n, nom })
    }
    case 'choisir':
      return t(`assistant.veut.${a.coche ? 'cocher' : 'decocher'}`, { n: a.fichiers.length, nom })
    case 'resoudre':
      return t('assistant.veut.resoudre', { n: a.gardes.length + a.pris.length, nom })
    case 'retirer_doublons':
      return t('assistant.veut.retirer_doublons', { n: a.fichiers.length, nom })
    default:
      return t(`assistant.veut.${a.genre}`, { nom })
  }
}

export function ouiDe(a: ActionAssistant): string {
  if (a.genre === 'choisir') return t(`assistant.oui.${a.coche ? 'cocher' : 'decocher'}`)
  return t(`assistant.oui.${a.genre}`)
}

export function versionDe(a: ActionAssistant): string | null {
  if (!('version' in a) || a.version === null) return null
  const version = nombre(a.version)
  return 'auteur' in a && a.auteur
    ? t('assistant.version_de', { version, auteur: nomCite(a.auteur) })
    : version
}

export function compteDe(a: ActionAssistant): string | null {
  const compter = (detail: string, octets: number) =>
    t('assistant.detail_et_taille', { detail, taille: taille(octets) })
  switch (a.genre) {
    case 'creer':
      return compter(t('assistant.nombre.fichiers', { n: a.fichiers }), a.taille)
    case 'retirer_doublons':
      return compter(t('assistant.nombre.fichiers', { n: a.fichiers.length }), a.taille)
    case 'publier':
    case 'telecharger': {
      const nombres = [
        ['ajoute', a.ajoutes],
        ['modifie', a.modifies],
        ['supprime', a.supprimes],
      ] as const
      const dits = nombres.flatMap(([genre, n]) =>
        n ? [t(`assistant.nombre.${genre}`, { n })] : [],
      )
      return compter(liste(dits), a.taille)
    }
    default:
      return null
  }
}

// ─── Avertissements ──────────────────────────────────────────────────────────────────────────────

function raisonDe({ toujours, action: a }: DemandeAssistant): string | null {
  switch (toujours) {
    case 'retraits':
      return a.genre === 'publier' ? t('assistant.toujours.retraits', { n: a.supprimes }) : null
    case 'effacements':
      if (a.genre !== 'telecharger') return null
      return a.modifies
        ? t('assistant.toujours.remplacements', { n: a.supprimes + a.modifies })
        : t('assistant.toujours.effacements', { n: a.supprimes })
    case 'doublons':
      return a.genre === 'retirer_doublons'
        ? t('assistant.toujours.doublons', { n: a.fichiers.length })
        : null
    case 'choix':
    case 'visibilite':
    case 'creation':
      return t(`assistant.toujours.${toujours}`)
    default:
      return null
  }
}
export function alertesDe(demande: DemandeAssistant, niveau: Niveau): string[] {
  const { toujours, action: a } = demande
  const recoches = a.genre === 'publier' ? a.recoches.length : 0
  return [
    raisonDe(demande),
    recoches ? t('assistant.toujours.decoches', { n: recoches }) : null,
    toujours && niveau === 'autoriser' ? t('assistant.meme_autorise') : null,
  ].filter((phrase) => phrase !== null)
}

// ─── Fichiers ────────────────────────────────────────────────────────────────────────────────────

interface FichierDemande {
  cle: string
  x: Pick<Changement, 'chemin' | 'taille'>
  etat: EtatDAsset
  ailleurs: string
}
export type RangDeLaDemande = { cle: string; titre: string } | FichierDemande

const GRAVITE: Record<Genre, number> = { supprime: 0, modifie: 1, ajoute: 2 }
const parChemin = new Intl.Collator('en', { numeric: true })
const parGravite = (fichiers: Changement[]) =>
  fichiers.toSorted(
    (a, b) => GRAVITE[a.genre] - GRAVITE[b.genre] || parChemin.compare(a.chemin, b.chemin),
  )
const enRangs = (fichiers: Changement[], groupe = ''): RangDeLaDemande[] =>
  parGravite(fichiers).map((x) => ({
    cle: `${groupe} ${x.chemin}`,
    x,
    etat: groupe === 'gardes' ? 'choisi' : x.genre,
    ailleurs: '',
  }))
const enRang = (x: Doublon): RangDeLaDemande => ({
  cle: x.chemin,
  x,
  etat: 'supprime',
  ailleurs: x.ailleurs[0] ? t('doublons.dans', { nom: nomCite(x.ailleurs[0].titre) }) : '',
})
const sousUnTitre = (cle: string, titre: string, rangs: RangDeLaDemande[]): RangDeLaDemande[] =>
  rangs.length ? [{ cle, titre }, ...rangs] : []

export function rangsDe(a: ActionAssistant): RangDeLaDemande[] {
  switch (a.genre) {
    case 'resoudre':
      return (['pris', 'gardes', 'autres'] as const).flatMap((groupe) =>
        sousUnTitre(groupe, t(`assistant.groupe.${groupe}`), enRangs(a[groupe], groupe)),
      )
    case 'publier': {
      const recoches = new Set(a.recoches)
      if (!recoches.size) return enRangs(a.fichiers)
      const [siens, autres] = [true, false].map((oui) =>
        enRangs(a.fichiers.filter((x) => recoches.has(x.chemin) === oui)),
      ) as [RangDeLaDemande[], RangDeLaDemande[]]
      return [
        ...sousUnTitre('recoches', t('assistant.groupe.recoches'), siens),
        ...sousUnTitre('reste', t('assistant.groupe.reste'), autres),
      ]
    }
    case 'retirer_doublons':
      return GENRES_DE_DOUBLON.toReversed().flatMap((genre) =>
        sousUnTitre(
          genre,
          t(`doublons.genre.${genre}`),
          a.fichiers.filter((x) => x.genre === genre).map(enRang),
        ),
      )
    case 'modifier_fiche':
    case 'creer':
      return []
    default:
      return enRangs(a.fichiers)
  }
}

// ─── Page Workshop ───────────────────────────────────────────────────────────────────────────────

export interface ChampChange {
  cle: 'titre' | 'etiquettes' | 'qui_voit'
  avant: string
  apres: string
}

function etiquettes(noms: string[]): string {
  const connues = noms
    .filter((e) => e !== 'Addon')
    .map((e) => {
      const genre = genreDe([e])
      return genre ? t(`etiquette.${genre}`) : nomCite(e)
    })
  return connues.length ? liste(connues) : t('fiche.sans_etiquette')
}
export function champsChanges(a: ActionAssistant): ChampChange[] {
  if (a.genre !== 'modifier_fiche') return []
  const { avant, modification: m } = a
  const champs: ChampChange[] = []
  if (m.titre != null)
    champs.push({ cle: 'titre', avant: lisible(avant.titre), apres: lisible(m.titre) })
  if (m.etiquettes != null)
    champs.push({
      cle: 'etiquettes',
      avant: etiquettes(avant.etiquettes),
      apres: etiquettes(m.etiquettes),
    })
  if (m.visibilite != null)
    champs.push({
      cle: 'qui_voit',
      avant: t(`visibilite.${avant.visibilite}`),
      apres: t(`visibilite.${m.visibilite}`),
    })
  return champs
}
