import type { Application } from '../application.svelte'
import { remplaceLeMien, type Difference } from '../assets'
import { enErreur } from '../erreur'
import { etatConnu } from '../etat'
import { t } from '../textes'
import type { Creation, DemandeEnvoi, Id, Tache } from '../types'

export class Envois {
  private demandes = new Map<Id, DemandeEnvoi>()
  creations = 0

  constructor(private app: Application) {}

  comparer(ids: Id[]) {
    return this.app.taches.essayer(ids, 'comparer', () => this.app.moteur.comparer(ids))
  }

  // ─── Publier ───────────────────────────────────────────────────────────────────────────────────

  async publier(ids: Id[]) {
    if (this.app.lecture || !ids.length) return
    const { lectures, taches, contents, reglages, moteur } = this.app
    await taches.essayer(ids, 'publier', async () => {
      await lectures.casesEnvoyees(ids)
      const demandes = await Promise.all(
        ids.map(async (id) => ({
          id,
          chemins: null,
          exclure: [],
          note: await lectures.noteDe(id),
          discord: reglages.discordConfigure && reglages.discordActif,
          retraitsConfirmes: false,
        })),
      )
      for (const demande of demandes) {
        const { id } = demande
        this.demandes.set(id, demande)
        const { dossier } = await lectures.chargerSiBesoin(id)
        const coches = dossier.filter((x) => x.coche)
        const retires = coches.filter((x) => x.genre === 'supprime').length
        taches.noterCeQuiPart(id, coches.length, retires)
        contents.resteLEtapeDeux.delete(id)
      }
      await moteur.publier(demandes)
    })
  }
  async publierQuandMeme(id: Id) {
    const demande = this.demandes.get(id)
    if (this.app.lecture || !demande) return
    await this.app.taches.essayer([id], 'publier', () =>
      this.app.moteur.publier([{ ...demande, retraitsConfirmes: true }]),
    )
  }
  oublierLePublie(id: Id) {
    const { contents, lectures, doublons } = this.app
    contents.vue(id).asset = null
    lectures.notes.delete(id)
    lectures.versions.delete(id)
    doublons.oublierLeRetrait(id)
  }
  async renvoyerAnnonce(tache: Tache) {
    try {
      await this.app.moteur.renvoyerAnnonce(tache.cle)
      this.app.appliquer()
    } catch (cause) {
      this.app.taches.refus.set(tache.id, enErreur(cause))
    }
  }

  // ─── Créer ─────────────────────────────────────────────────────────────────────────────────────

  async creer(creation: Creation, fichiers: number) {
    this.creations++
    try {
      const id = await this.app.moteur.creerContent(creation)
      this.app.taches.noterCeQuiPart(id, fichiers, 0)
      this.app.appliquer()
      await this.montrerLaCreation(id, creation.dossier)
    } finally {
      this.creations--
    }
  }
  private async montrerLaCreation(id: Id, dossier: string) {
    const { contents, dossiers, taches } = this.app
    dossiers.nouveaux = dossiers.nouveaux.filter((l) => l.dossier !== dossier)
    if (!contents.parId.has(id)) await contents.relire()
    if (!taches.estConnue(id)) taches.annoncer([id], 'publier')
    this.app.premier = false
    contents.recherche = ''
    contents.choisir(id)
  }

  // ─── Télécharger ───────────────────────────────────────────────────────────────────────────────

  async telecharger(ids: Id[]) {
    if (this.app.lecture) return
    const { lectures, taches, moteur } = this.app
    await taches.essayer(ids, 'recuperer', async () => {
      await Promise.all(ids.map((id) => lectures.chargerSiBesoin(id).catch(() => {})))
      for (const id of ids) taches.noterSiRemplace(id, this.remplacera(id))
      await moteur.recuperer(ids)
    })
  }
  async telechargerDans(id: Id) {
    const { contents, dossiers, taches, moteur, fenetre } = this.app
    const c = contents.parId.get(id)
    if (this.app.lecture || !c) return
    const parent = await fenetre.choisirDossier(
      t('quel.boite_ranger', { nom: c.nom }),
      dossiers.deDepart(),
    )
    if (!parent) return
    await taches.essayer([id], 'recuperer', async () => {
      taches.noterSiRemplace(id, false)
      const dossier = await moteur.proposerDossier(id, parent)
      await moteur.telechargerDans(id, dossier ?? parent)
    })
  }
  remplacera(id: Id): boolean {
    const { contents, lectures } = this.app
    const c = contents.parId.get(id)
    if (!c || c.dossier === null || etatConnu(c) === 'dossier_vide') return false
    const enLigne = lectures.listes.get(id)?.workshop
    if (enLigne) {
      const enChoix = ['conflit', 'a_trancher'].includes(etatConnu(c))
      const { differences, pris } = lectures.choix.de(id)
      const aChoisir = new Set(enChoix ? differences.flatMap((d) => d.chemins) : [])
      return (
        (enChoix && pris.some(remplaceLeMien)) ||
        enLigne.some((x) => x.genre !== 'ajoute' && !aChoisir.has(x.chemin))
      )
    }
    const neuves = lectures.versions.get(id)?.filter((v) => v.version > (c.baseVersion ?? 0))
    return !neuves?.length || neuves.some((v) => v.horsOutil || v.modifies + v.supprimes > 0)
  }

  // ─── Choix ─────────────────────────────────────────────────────────────────────────────────────

  suivreLeConseil(id: Id) {
    return this.appliquerChoix(id, this.app.lectures.choix.de(id).differences)
  }
  async appliquerChoix(id: Id, conseillees: Difference[] | null = null) {
    if (this.app.lecture) return
    const { contents, lectures, taches, moteur } = this.app
    try {
      if (!(await lectures.relire(id))) return
    } catch (cause) {
      taches.refus.set(id, enErreur(cause))
      return
    }
    const choix = lectures.choix.de(id)
    if (conseillees && !choix.suivreLeConseil(conseillees)) return
    if (choix.restants.length) return
    if (this.resteAPublier(id)) contents.resteLEtapeDeux.add(id)
    taches.noterSiRemplace(id, this.remplacera(id))
    const ok = await taches.essayer([id], 'recuperer', () => moteur.resoudre(id, choix.resultat()))
    this.app.appliquer()
    if (ok) taches.taire(id)
    if (!ok || contents.situation(id) === 'echec') contents.resteLEtapeDeux.delete(id)
    else lectures.choix.oublier(id)
  }
  resteAPublier(id: Id): boolean {
    const { lectures } = this.app
    const autres = lectures.listes.get(id)?.dossier.some((x) => !x.conflit && x.coche)
    return lectures.choix.de(id).gardes.length > 0 || !!autres
  }

  // ─── Réessayer et arrêter ──────────────────────────────────────────────────────────────────────

  async recommencer({ id, sens }: Tache) {
    if (sens === 'comparer') return this.comparer([id])
    if (this.app.lecture) return
    if (this.app.contents.parId.get(id)?.etat === 'distant') return this.telechargerDans(id)
    if (sens === 'recuperer') return this.telecharger([id])
    const demande = this.demandes.get(id)
    return demande
      ? this.app.taches.essayer([id], 'publier', () => this.app.moteur.publier([demande]))
      : this.publier([id])
  }
  annuler(tache: Tache): Promise<void> {
    return this.app.faire(this.app.moteur.annulerTache(tache.cle))
  }
}
