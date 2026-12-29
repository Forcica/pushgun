import { SvelteSet } from 'svelte/reactivity'
import type { Application } from '../application.svelte'
import { estDans, memeDossier, nomDuDossier } from '../chemins'
import { enErreur } from '../erreur'
import { garder } from '../memoire'
import { t } from '../textes'
import type { AvancementDossiers, Id, LienPropose } from '../types'

const SANS_DETAILS: Omit<LienPropose, 'dossier' | 'id' | 'nom'> = {
  origine: 'aucune',
  titreWorkshop: null,
  image: null,
  taille: null,
  fichiers: null,
  types: [],
  vide: false,
  ignore: false,
  majLe: null,
  aTelecharger: null,
}

export class Dossiers {
  nouveaux = $state.raw<LienPropose[]>([])
  ignores = $state.raw<LienPropose[]>([])
  liaisons = new SvelteSet<Id>()

  constructor(private app: Application) {}

  deDepart(): string | null {
    return this.app.reglages.dossiers[0] ?? null
  }

  // ─── Lire ──────────────────────────────────────────────────────────────────────────────────────

  enLecture = $state.raw<{
    etape: 'lecture' | 'ajout'
    avancement: AvancementDossiers | null
  } | null>(null)
  private lectures = 0

  private async enLisant<T>(etape: 'lecture' | 'ajout', faire: () => Promise<T>): Promise<T> {
    this.lectures++
    this.enLecture = { etape, avancement: null }
    try {
      return await faire()
    } finally {
      this.lectures--
      this.enLecture = this.lectures ? { etape, avancement: null } : null
    }
  }
  avancer = (avancement: AvancementDossiers) => {
    if (this.enLecture) this.enLecture = { ...this.enLecture, avancement }
  }
  proposer(dossiers: string[]): Promise<LienPropose[]> {
    return this.enLisant('lecture', () => this.app.moteur.proposerLiens(dossiers, null))
  }
  async chercher() {
    const { contents, reglages, steam } = this.app
    if (!reglages.dossiers.length) this.nouveaux = this.ignores = []
    if (!reglages.dossiers.length || !steam.connecte) return
    const trouves = await this.proposer(reglages.dossiers).catch(() => null)
    if (!trouves) return
    const aLier = ({ id }: LienPropose) => !id || contents.parId.get(id)?.dossier === null
    const lus = trouves.filter((l) => l.dossier)
    this.nouveaux = lus.filter((l) => !l.ignore && aLier(l))
    this.ignores = lus.filter((l) => l.ignore)
    this.oublierCeuxQuiSontLies()
  }
  oublierCeuxQuiSontLies() {
    const lies = new Set(this.app.contents.tous.map((c) => c.dossier).filter(Boolean))
    if (this.nouveaux.some((l) => lies.has(l.dossier!)))
      this.nouveaux = this.nouveaux.filter((l) => !lies.has(l.dossier!))
  }

  // ─── Relier ────────────────────────────────────────────────────────────────────────────────────

  private async lier(
    lien: Pick<LienPropose, 'dossier' | 'id' | 'nom'> & Partial<LienPropose>,
    quitte: string | null = null,
  ) {
    const ancien = quitte && { dossier: quitte, id: null, nom: nomDuDossier(quitte) }
    const liens = ancien ? [ancien, lien] : [lien]
    await this.enLisant('ajout', async () => {
      await this.app.moteur.enregistrerLiens(liens.map((l) => ({ ...SANS_DETAILS, ...l })))
      await this.app.contents.relire()
    })
  }
  async montrer(id: Id) {
    const { contents, fenetre, taches } = this.app
    const c = contents.parId.get(id)
    if (!c) return
    const dossier = await fenetre.choisirDossier(
      t('quel.boite_dossier', { nom: c.nom }),
      c.dossier ?? this.deDepart(),
    )
    if (!dossier) return
    taches.refus.delete(id)
    this.liaisons.add(id)
    try {
      const lus = await this.proposer([dossier])
      const lignes = lus.filter((l) => l.dossier && estDans(dossier, l.dossier))
      const ligne =
        lignes.find((l) => memeDossier(l.dossier!, dossier)) ??
        lignes.find((l) => l.id === id) ??
        (lignes.length === 1 ? lignes[0] : undefined)
      const nom = c.titreWorkshop || c.complet
      const choisi = ligne?.dossier ?? dossier
      const quitte = c.dossier && !memeDossier(c.dossier, choisi) ? c.dossier : null
      await this.lier({ ...ligne, dossier: choisi, id, nom }, quitte)
    } catch (cause) {
      taches.refus.set(id, enErreur(cause))
    } finally {
      this.liaisons.delete(id)
    }
  }
  async relier(dossier: string, id: Id, ancien: Id | null) {
    const { contents, moteur, taches } = this.app
    if (ancien !== null) await moteur.retirerLien(ancien)
    const lien = this.nouveaux.find((l) => l.dossier === dossier)
    const c = contents.parId.get(id)
    const nom = c?.titreWorkshop || c?.complet || nomDuDossier(dossier)
    await this.lier({ ...lien, dossier, id, nom })
    taches.ecarter(id)
    contents.recherche = ''
    contents.choisir(id)
  }

  // ─── Ignorer ───────────────────────────────────────────────────────────────────────────────────

  private enregistrerSansLier(liens: LienPropose[]) {
    return this.app.moteur.enregistrerLiens(liens.map((l) => ({ ...l, id: null })))
  }
  async ignorer(dossier: string) {
    const lien = this.nouveaux.find((l) => l.dossier === dossier)
    if (!lien) return
    const ignore = { ...lien, ignore: true }
    await this.enregistrerSansLier([ignore])
    this.nouveaux = this.nouveaux.filter((l) => l.dossier !== dossier)
    this.ignores = [...this.ignores, ignore]
  }
  async remettre(liens: LienPropose[]) {
    if (!liens.length) return
    const remis = liens.map((l) => ({ ...l, ignore: false }))
    await this.enregistrerSansLier(remis)
    const vises = new Set(liens.map((l) => l.dossier))
    this.ignores = this.ignores.filter((l) => !vises.has(l.dossier))
    this.nouveaux = [...this.nouveaux.filter((l) => !vises.has(l.dossier)), ...remis]
  }

  // ─── Dossiers suivis ───────────────────────────────────────────────────────────────────────────

  async changer(dossiers: string[]) {
    await this.app.ecrireReglages({ dossiers })
    await this.chercher()
  }
  suivre(dossiers: string[], lignes: LienPropose[]): Promise<void> {
    return this.enLisant('ajout', async () => {
      const { contents, moteur, reglages, verification } = this.app
      await this.app.ecrireReglages({ dossiers: [...new Set([...reglages.dossiers, ...dossiers])] })
      const sures = lignes.filter((l) => l.dossier && l.id)
      if (sures.length) await moteur.enregistrerLiens(sures)
      await contents.relire()
      const autres = lignes.filter((l) => l.dossier && !l.id && !l.ignore)
      const deja = new Set(this.nouveaux.map((l) => l.dossier))
      this.nouveaux = [...this.nouveaux, ...autres.filter((l) => !deja.has(l.dossier))]
      this.app.premier = false
      void verification.lancer()
    })
  }
  async commencerSans() {
    garder('sans_dossier', true)
    this.app.premier = false
    await this.app.verification.lancer()
  }
}
