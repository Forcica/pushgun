import { estDans, nomDuDossier } from '../chemins'
import type { Moteur } from '../moteur'
import type { Id, LienPropose } from '../types'
import { annoncer, exigerEcriture, exigerSteam, fiche, monde, suivis } from './atelier'
import { RACINE, changement, chateau, creerContent, image, lienDe } from './donnees'
import { canaux, lent, pause, scene } from './echanges'
import { envois } from './envois'
import { PANNES } from './erreurs'
import { calculer, type FicheDemo } from './fiche'

const estLie = (f: FicheDemo) => f.c.dossier !== null

let dossiersLus = 0
async function lireLesDossiers(chemins: string[], duree: number) {
  const noms = chemins.map(nomDuDossier)
  const poids = noms.map((_, i) => (i % 7 === 3 ? 5 : 1))
  const total = noms.length
  if (total) canaux.avancement.emettre({ fait: 0, total: 0, dossier: noms[0]! })
  await pause(Math.min(400, duree / 10))
  const somme = poids.reduce((a, b) => a + b, 0)
  for (const [fait, dossier] of noms.entries()) {
    canaux.avancement.emettre({ fait, total, dossier })
    await pause((duree * poids[fait]!) / somme)
  }
  if (total) canaux.avancement.emettre({ fait: total, total, dossier: null })
}

async function verifierLesLiens(ids: Id[]) {
  await pause(400)
  const inconnus = ids.filter((id) => fiche(id).c.etat === 'inconnu')
  if (monde.steam.connecte && inconnus.length) await envois.comparer(inconnus)
}

export const dossiers = {
  async proposerLiens(dossiers) {
    const ici = suivis()
      .map((f) => f.c.dossier ?? f.ailleurs)
      .filter((d) => d !== null && d !== undefined)
    const aLire = [...ici, ...(lent ? monde.brouillons : [])]
    await lireLesDossiers(aLire, !lent ? 200 : scene === 'lent' && !dossiersLus++ ? 30_000 : 5000)
    await pause(lent ? 5000 : 50)
    exigerSteam()
    const lies = suivis()
      .map((f) => lienDe(f.c, f.c.dossier ?? f.ailleurs ?? null))
      .filter((l) => l.dossier)
    const connus = new Set(suivis().map((f) => f.c.dossier))
    const autres: LienPropose[] = []
    const neuf = chateau()
    for (const dossier of dossiers) {
      if (/vide$/.test(dossier)) throw PANNES.pasDeContent()
      if (
        estDans(dossier, neuf.dossier!) &&
        !connus.has(neuf.dossier) &&
        (monde.chateau || dossier === neuf.dossier)
      )
        autres.push({
          ...neuf,
          ignore: monde.ignores.has(neuf.dossier!),
          id: monde.reconnu ? suivis().findLast((f) => !estLie(f))!.c.id : null,
        })
      if (/autres$/.test(dossier)) {
        const [a, b] = suivis().filter((f) => !estLie(f))
        autres.push(lienDe(a!.c, `${dossier}\\carte`), lienDe(b!.c, `${dossier}\\armes_2024`), {
          ...neuf,
          dossier: `${dossier}\\tour`,
          nom: 'Tour',
        })
      }
      if (dossier.endsWith('perdu')) {
        const { taille, fichiers, types } = neuf
        autres.push({ ...neuf, dossier, nom: 'Perdu', taille, fichiers, types })
      }
    }
    const distants = suivis()
      .filter((f) => !estLie(f))
      .map((f) => lienDe(f.c, null))
    return structuredClone([...lies, ...autres, ...distants])
  },
  async enregistrerLiens(liens) {
    const lies = liens.flatMap((l) => (l.id && l.dossier ? [l.dossier] : []))
    await lireLesDossiers(lies, lent ? 4000 : 150)
    const neufs: Id[] = []
    for (const { id, dossier } of liens)
      for (const f of suivis())
        if (id && dossier && f.c.dossier === dossier && f.c.id !== id)
          throw PANNES.dossierPris(nomDuDossier(dossier))
    const cites = new Set(liens.map((l) => l.dossier))
    for (const { id, dossier } of liens) {
      const c = id && dossier && !monde.premier ? fiche(id).c : null
      const quitte = c?.dossier && c.etat !== 'dossier_absent' ? c.dossier : null
      if (quitte && !cites.has(quitte)) throw PANNES.lienPris(nomDuDossier(quitte))
    }
    for (const { id, dossier, ignore } of liens) {
      if (!id && dossier) monde.ignores[ignore ? 'add' : 'delete'](dossier)
      if (!id) continue
      const { c } = fiche(id)
      const f = fiche(id)
      if (!monde.premier && c.dossier === dossier && c.etat !== 'dossier_absent') continue
      Object.assign(c, { dossier, etat: 'inconnu', erreur: null, baseVersion: null })
      if (dossier === chateau().dossier) {
        const pierre = changement('materials/chateau/pierre.vtf', 'modifie', 440, { conflit: true })
        f.dossier = [
          pierre,
          changement('materials/chateau/toit.vtf', 'ajoute', 440, { conflit: true }),
        ]
        f.workshop = [{ ...pierre, date: null }]
      }
      calculer(f)
      if (f.surPlace) neufs.push(id)
    }
    void verifierLesLiens(neufs)
    monde.premier = false
  },
  async retirerLien(id) {
    await pause(80)
    Object.assign(fiche(id).c, { dossier: null, etat: 'distant' })
  },
  async creerContent(creation) {
    exigerEcriture()
    exigerSteam()
    await pause(900)
    if (creation.titre === 'refus') throw PANNES.image()
    const c = creerContent(creation.titre, null, 0.312, {
      dossier: creation.dossier,
      baseVersion: null,
      versionEnLigne: null,
    })
    const modele = suivis()[0]!
    const f: FicheDemo = {
      ...modele,
      c,
      panne: null,
      workshop: [],
      versions: [],
      rapport: {},
      surPlace: true,
      decisions: new Set(),
      note: creation.note,
      dossier: Array.from({ length: 706 }, (_, i) =>
        changement(`materials/chateau/pierre_${i}.vtf`, 'ajoute', 440),
      ),
      page: { ...modele.page, id: c.id, titre: creation.titre, image: null, abonnes: 0 },
    }
    c.image = f.page.image = creation.image ? image('foret') : creation.imageDessinee
    monde.fiches.set(c.id, f)
    annoncer(f)
    void envois.publier([
      {
        id: c.id,
        chemins: null,
        exclure: [],
        note: creation.note,
        discord: false,
        retraitsConfirmes: false,
      },
    ])
    return c.id
  },
  async proposerDossier(id, parent) {
    return `${parent ?? RACINE}\\${fiche(id).c.nom.replace(/[<>:"/\\|?*]/g, ' ')}`
  },
} satisfies Partial<Moteur>
