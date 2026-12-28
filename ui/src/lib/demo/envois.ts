import { nomDuDossier } from '../chemins'
import type { Moteur } from '../moteur'
import type { DemandeEnvoi, Tache } from '../types'
import {
  annoncer,
  annulee,
  avancer,
  exigerEcriture,
  exigerSteam,
  fiche,
  lancer,
  maj,
  taches,
} from './atelier'
import { AUTRE, MOI, changement, chateau, compter, creerVersions, mot, secondes } from './donnees'
import { antiDoublon } from './doublons'
import { lent, pause } from './echanges'
import { PANNES } from './erreurs'
import type { FicheDemo } from './fiche'

// ─── Publier ─────────────────────────────────────────────────────────────────────────────────────

async function publierUne(tache: Tache, demande: DemandeEnvoi) {
  const f = fiche(demande.id)
  if (annulee(tache)) return
  maj(tache, { phase: 'gma' })
  if (!(await avancer(tache, f.c.taille, 600))) return
  maj(tache, { phase: 'steam', prete: true, annulable: false, fait: 0, total: 0 })
  await pause(300)
  if (f.panne === 'delai') {
    for (let essai = 1; essai <= 3; essai++) {
      maj(tache, { essai })
      await avancer(tache, 1e7, 600, 0.4)
    }
    f.panne = null
    return maj(tache, { phase: 'echec', erreur: PANNES.delai() })
  }
  if (f.panne === 'inattendu')
    return maj(tache, {
      phase: 'echec',
      erreur: PANNES.inattendu('SubmitItemUpdate: unexpected callback 3405'),
    })
  if (f.panne === 'croise') {
    f.panne = null
    Object.assign(f.c, { versionEnLigne: 4, auteur: AUTRE, date: secondes() - 60 })
    f.workshop = [changement('materials/armes/fourreau.vtf', 'ajoute', 900)]
    f.versions = creerVersions(f.c, mot('Ajoute un fourreau.', 'Adds a sheath.'))
    Object.assign(f.versions[0]!, compter(f.workshop))
    annoncer(f)
    return maj(tache, { phase: 'echec', erreur: PANNES.plusRecent(AUTRE, 4) })
  }
  const refus = antiDoublon.controler(demande)
  if (refus) return maj(tache, { phase: 'echec', erreur: refus })
  await avancer(tache, f.c.taille / 50, 2600)
  if (f.panne === 'pas_visible')
    return maj(tache, { phase: 'fini', erreur: PANNES.pasVisible(f.c.nom) })

  const version = (f.c.versionEnLigne ?? 0) + 1
  const partis = f.dossier.filter((x) => x.coche)
  for (const v of f.versions) Object.assign(v, { enLigne: false, base: false })
  f.versions.unshift({
    version,
    auteur: MOI,
    date: secondes(),
    note: demande.note,
    ...compter(partis),
    enLigne: true,
    base: true,
    horsOutil: false,
  })
  f.dossier = f.dossier.filter((x) => !x.coche)
  for (const x of f.dossier) f.decisions.add(x.chemin)
  Object.assign(f.c, {
    versionEnLigne: version,
    baseVersion: version,
    auteur: MOI,
    date: secondes(),
    etat: 'a_jour',
  })
  const erreur = f.panne === 'discord' ? PANNES.discordEchec() : antiDoublon.apresEnvoi(f.c.id)
  annoncer(f)
  maj(tache, { phase: 'fini', version, erreur })
}

// ─── Télécharger et vérifier ─────────────────────────────────────────────────────────────────────

function installer(f: FicheDemo) {
  f.workshop = []
  for (const x of f.dossier) Object.assign(x, { conflit: false, conseil: null })
  f.dates = undefined
  Object.assign(f.c, { baseVersion: f.c.versionEnLigne, horsOutil: false, etat: 'a_jour' })
  if (!f.c.fichiers) Object.assign(f.c, { fichiers: 212, taille: f.page.taille || 3e8 })
}

async function telechargerUne(tache: Tache) {
  const f = fiche(tache.id)
  if (annulee(tache)) return
  if (!f.surPlace || f.c.etat === 'dossier_vide') {
    maj(tache, { phase: 'telechargement' })
    if (!(await avancer(tache, f.page.taille, 1800))) return
    f.surPlace = true
  }
  maj(tache, { phase: 'application', annulable: false, fait: 0, total: 0 })
  await avancer(tache, 1e8, 1200)
  if (f.panne === 'place_prise') {
    f.panne = null
    annoncer(f)
    return maj(tache, { phase: 'echec', erreur: PANNES.placePrise('sound/pluie/fine.wav') })
  }
  installer(f)
  annoncer(f)
  maj(tache, { phase: 'fini' })
}

async function comparerUne(tache: Tache) {
  const f = fiche(tache.id)
  if (annulee(tache)) return
  if (!f.surPlace) {
    maj(tache, { phase: 'telechargement' })
    if (!(await avancer(tache, f.page.taille, 1500))) return
    f.surPlace = true
  }
  maj(tache, { phase: 'application', annulable: lent })
  if (!(await avancer(tache, f.c.taille, lent ? 4000 : 250))) return
  if (f.panne === 'lien_douteux') {
    f.panne = null
    const erreur = PANNES.lienDouteux(nomDuDossier(f.c.dossier ?? ''), f.c.titreWorkshop)
    return maj(tache, { phase: 'echec', erreur })
  }
  if (f.c.horsOutil) {
    const quai = (ko: number) =>
      changement('materials/port/quai.vtf', 'modifie', ko, { conflit: true })
    f.dossier = [quai(700)]
    f.workshop = [quai(710)]
    f.c.etat = 'a_trancher'
  } else if (f.c.etat === 'inconnu') {
    const differe = f.c.dossier === chateau().dossier
    const connue = f.workshop.length ? 3 : f.c.versionEnLigne
    Object.assign(f.c, differe ? { etat: 'a_trancher' } : { etat: 'a_jour', baseVersion: connue })
  }
  annoncer(f)
  maj(tache, { phase: 'fini' })
}

// ─── Demandes au moteur ──────────────────────────────────────────────────────────────────────────

let file: Promise<unknown> = Promise.resolve()

export const envois = {
  async publier(demandes) {
    exigerEcriture()
    exigerSteam()
    const nouvelles = lancer(
      demandes.map((d) => d.id),
      'publier',
    )
    for (const [i, tache] of nouvelles.entries())
      file = file.then(() => publierUne(tache, demandes[i]!))
  },
  async recuperer(ids) {
    exigerEcriture()
    exigerSteam()
    for (const tache of lancer(ids, 'recuperer')) void telechargerUne(tache)
  },
  async resoudre(id, choix) {
    exigerEcriture()
    const f = fiche(id)
    const leurs = new Set(choix.filter((x) => x.garder === 'leur').map((x) => x.chemin))
    const tache = lancer([id], 'recuperer')[0]!
    await telechargerUne(tache)
    if ((tache.phase as string) === 'echec') return
    f.dossier = f.dossier.filter((x) => !leurs.has(x.chemin))
    annoncer(f)
  },

  async telechargerDans(id, dossier) {
    exigerEcriture()
    exigerSteam()
    const f = fiche(id)
    Object.assign(f.c, { dossier, etat: 'dossier_vide' })
    f.surPlace = false
    annoncer(f)
    void telechargerUne(lancer([id], 'recuperer')[0]!)
  },
  async comparer(ids) {
    exigerSteam()
    const nouvelles = lancer(ids, 'comparer')
    void (async () => {
      for (const tache of nouvelles) await comparerUne(tache)
    })()
  },
  async listerTaches() {
    return structuredClone(taches)
  },
  async annulerTache(cle) {
    const tache = taches.find((t) => t.cle === cle)
    if (tache?.annulable) maj(tache, { phase: 'annule', fait: 0, total: 0 })
  },
  async renvoyerAnnonce(cle) {
    await pause(500)
    const tache = taches.find((t) => t.cle === cle)
    if (tache) maj(tache, { erreur: null })
  },
} satisfies Partial<Moteur>
