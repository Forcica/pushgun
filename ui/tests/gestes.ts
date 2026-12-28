import type { Ecran } from './outils.ts'

// ─── Doublons ────────────────────────────────────────────────────────────────────────────────────

export const donnerLaCollection = async (e: Ecran) => {
  await e.onglet('doublons').click()
  await e.page.getByLabel(e.dit('doublons.lien')).fill(e.collection)
}
export const chercherLesDoublons = async (e: Ecran) => {
  await donnerLaCollection(e)
  await e.bouton('doublons.chercher').click()
  await e.page.getByText(e.nomDeLaCollection).first().waitFor()
}
export const retirerLesDoublons = async (e: Ecran) => {
  await chercherLesDoublons(e)
  await e.bouton('doublons.retirer', { n: 12 }).click()
  await e.bouton('doublons.fait.aller').waitFor()
}

// ─── Contents ────────────────────────────────────────────────────────────────────────────────────

export const fini = (e: Ecran, cle: string) => e.etat.filter({ hasText: e.dit(cle) }).waitFor()
export const verifier = async (e: Ecran) => {
  await e.bouton('agir.verifier').click()
  await e.page.locator('[data-principal]:enabled').filter({ hasText: '9' }).waitFor()
}
export const parcourir = async (e: Ecran, dossier: string) => {
  await e.plus('nouveau')
  await e.choisira(dossier)
  await e.dansLaBoite('commun.parcourir').click()
}

// ─── Assistant ───────────────────────────────────────────────────────────────────────────────────

export const ouvrirLAssistant = async (e: Ecran) => {
  await e.bouton('gauche.reglages').click()
  await e.dansLaBoite('assistant.regler').click()
}
export const laBande = (e: Ecran) => e.bouton('assistant.couper').waitFor()
export const lAccord = (e: Ecran) => e.page.locator('.accord .plein:enabled').waitFor()

// ─── Mises à jour ────────────────────────────────────────────────────────────────────────────────

export const majDuHaut = (e: Ecran, cle: string) =>
  e.page.locator('[data-maj]').getByRole('button', { name: e.dit(cle) })
export const majDesReglages = async (e: Ecran, cle: string) => {
  await e.bouton('gauche.reglages').click()
  await e.dansLaBoite(cle).last().scrollIntoViewIfNeeded()
  await e.boite.getByRole('checkbox').last().scrollIntoViewIfNeeded()
}
