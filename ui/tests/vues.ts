import {
  chercherLesDoublons,
  fini,
  lAccord,
  laBande,
  majDesReglages,
  majDuHaut,
  ouvrirLAssistant,
  parcourir,
  retirerLesDoublons,
  verifier,
} from './gestes.ts'
import type { Ecran } from './outils.ts'

export interface Vue {
  nom: string
  scene: string
  faire?: (e: Ecran) => Promise<unknown>
}

export const PRINCIPALES: Vue[] = [
  { nom: 'publier', scene: 'jour' },
  { nom: 'telecharger', scene: 'jour', faire: (e) => e.content(e.nom('sons')).click() },
  { nom: 'choisir', scene: 'jour', faire: (e) => e.content(e.nom('map')).click() },
  {
    nom: 'a-jour',
    scene: 'jour',
    faire: async (e) => {
      await e.deplier()
      await e.content(e.nom('enseignes')).click()
    },
  },
  { nom: 'noms-numerotes', scene: 'numerotes' },
  {
    nom: 'ordre-des-contents',
    scene: 'numerotes',
    faire: (e) => e.page.getByRole('navigation').locator('.tri').click(),
  },
  { nom: 'historique', scene: 'jour', faire: (e) => e.onglet('historique').click() },
  { nom: 'fiche', scene: 'jour', faire: (e) => e.onglet('fiche').click() },
  { nom: 'pas-sur-ce-pc', scene: 'jour', faire: (e) => e.aller(e.nom('ancienne')) },
  {
    nom: 'tout-mettre-a-jour',
    scene: 'jour',
    faire: (e) => e.tout.click(),
  },
  {
    nom: 'ajouter',
    scene: 'jour',
    faire: async (e) => {
      await parcourir(e, `D:\\contents\\${e.nom('chateau')}`)
      await e.boite.getByText(e.dit('ajouter.deja_en_ligne')).waitFor()
    },
  },
  { nom: 'doublons', scene: 'doublons', faire: chercherLesDoublons },
  { nom: 'reglages', scene: 'jour', faire: (e) => e.bouton('gauche.reglages').click() },
  { nom: 'assistant-publier', scene: 'assistant', faire: lAccord },
  { nom: 'premiere-comparaison', scene: 'dates-recents' },
  { nom: 'premier-lancement', scene: 'premier' },
  {
    nom: 'lecture-des-dossiers',
    scene: 'lent',
    faire: async (e) => {
      await e.principal.click()
      await e.page.locator('p.rang', { hasText: '11' }).waitFor()
    },
  },
  {
    nom: 'verification-en-lot',
    scene: 'lent',
    faire: async (e) => {
      await e.principal.click()
      const place = e.page.getByRole('navigation').getByRole('progressbar', { name: '4' })
      await place.waitFor({ timeout: 20_000 })
    },
  },
  {
    nom: 'publie',
    scene: 'jour',
    faire: async (e) => {
      await e.bouton('agir.publier', { n: 9 }).click()
      await e.page.getByText(e.dit('repos.identique')).waitFor()
    },
  },
  {
    nom: 'menu-plus',
    scene: 'jour',
    faire: async (e) => {
      await e.bouton('gauche.ajouter').click()
      await e.page.getByRole('menu').waitFor()
    },
  },
]

export const RARES: Vue[] = [
  // ─── Mises à jour ──────────────────────────────────────────────────────────────────────────────

  { nom: 'maj-disponible', scene: 'maj', faire: (e) => majDuHaut(e, 'maj.installer').waitFor() },
  { nom: 'maj-nouveautes', scene: 'maj', faire: (e) => majDuHaut(e, 'maj.nouveautes').click() },
  {
    nom: 'maj-notes-longues',
    scene: 'maj-piege',
    faire: (e) => majDuHaut(e, 'maj.nouveautes').click(),
  },
  {
    nom: 'maj-telechargement',
    scene: 'maj',
    faire: async (e) => {
      await majDuHaut(e, 'maj.installer').click()
      await e.page.locator('[data-maj] .fait').waitFor()
    },
  },
  {
    nom: 'maj-attend-un-travail',
    scene: 'maj',
    faire: async (e) => {
      await majDuHaut(e, 'maj.installer').click({ trial: true })
      await e.principal.click()
      await majDuHaut(e, 'maj.installer').click()
      await e.page.locator('.attend').filter({ hasText: /\S/ }).waitFor()
    },
  },
  {
    nom: 'maj-attend-une-reponse',
    scene: 'maj-demande',
    faire: async (e) => {
      await lAccord(e)
      await e.page.keyboard.press('Escape')
      await majDuHaut(e, 'maj.installer').click()
      await e.page.locator('.attend').filter({ hasText: /\S/ }).waitFor()
    },
  },
  {
    nom: 'maj-coupee',
    scene: 'maj-coupee',
    faire: async (e) => {
      await majDuHaut(e, 'maj.installer').click()
      await majDuHaut(e, 'agir.reessayer').waitFor()
    },
  },
  { nom: 'maj-faite', scene: 'maj-faite', faire: (e) => majDuHaut(e, 'maj.nouveautes').waitFor() },
  { nom: 'maj-ratee', scene: 'maj-ratee', faire: (e) => majDuHaut(e, 'maj.page').waitFor() },
  {
    nom: 'reglages-maj',
    scene: 'maj-a-jour',
    faire: (e) => majDesReglages(e, 'maj.chercher'),
  },
  {
    nom: 'reglages-maj-disponible',
    scene: 'maj',
    faire: async (e) => {
      await majDuHaut(e, 'maj.installer').waitFor()
      await majDesReglages(e, 'maj.installer')
    },
  },
  {
    nom: 'reglages-maj-hors-ligne',
    scene: 'maj-hors-ligne',
    faire: async (e) => {
      await majDesReglages(e, 'maj.chercher')
      await e.dansLaBoite('maj.chercher').click()
      await e.boite.getByRole('alert').waitFor()
      await e.boite.getByRole('checkbox').last().scrollIntoViewIfNeeded()
    },
  },

  // ─── Assistant ─────────────────────────────────────────────────────────────────────────────────

  {
    nom: 'assistant-droits',
    scene: 'jour',
    faire: async (e) => {
      await ouvrirLAssistant(e)
      await e.boite.locator('[value=autoriser]').check()
      await e.boite.getByRole('checkbox').first().check()
    },
  },
  { nom: 'assistant-connecte', scene: 'assistant-regarder', faire: laBande },
  {
    nom: 'assistant-attend',
    scene: 'assistant-file',
    faire: async (e) => {
      await lAccord(e)
      await e.page.keyboard.press('Escape')
      await e.bouton('assistant.voir').waitFor()
    },
  },
  {
    nom: 'assistant-derriere-une-boite',
    scene: 'assistant',
    faire: async (e) => {
      await ouvrirLAssistant(e)
      await e.boite.getByText(e.dit('assistant.derriere')).waitFor()
    },
  },
  ...(
    [
      'retraits',
      'retraits-decoches',
      'decoches',
      'telecharger',
      'effacements',
      'doublons',
      'resoudre',
      'details',
      'creer',
      'cocher',
      'decocher',
      'discord',
    ] as const
  ).map((cas) => ({ nom: `assistant-${cas}`, scene: `assistant-${cas}`, faire: lAccord })),

  // ─── Première comparaison ──────────────────────────────────────────────────────────────────────

  { nom: 'premiere-petite-texture', scene: 'dates-un' },
  { nom: 'premiere-plus-anciens', scene: 'dates-anciens' },
  { nom: 'premiere-seulement-en-ligne', scene: 'dates-en-ligne' },
  { nom: 'premiere-melange', scene: 'dates-melange' },
  { nom: 'premiere-sans-conseil', scene: 'dates-partiel' },
  { nom: 'premiere-dates-douteuses', scene: 'dates-douteuses' },

  // ─── Lectures en cours ─────────────────────────────────────────────────────────────────────────

  {
    nom: 'lecture-des-pages',
    scene: 'lent',
    faire: async (e) => {
      await e.principal.click()
      await e.page
        .getByRole('progressbar', { name: e.dit('lecture.pages_workshop') })
        .waitFor({ timeout: 20_000 })
    },
  },
  {
    nom: 'lecture-sans-dossier',
    scene: 'lent-sans-dossier',
    faire: (e) => e.bouton('premier.sans_dossier').click(),
  },
  {
    nom: 'ouverture-de-steam',
    scene: 'lent-sans-steam',
    faire: (e) => e.bouton('bande.ouvrir_steam').click(),
  },
  {
    nom: 'reglages-lecture',
    scene: 'lent-ouvert',
    faire: async (e) => {
      await e.bouton('gauche.reglages').click()
      await e.dansLaBoite('reglages.ajouter_dossier').click()
      await e.boite.locator('p.rang [data-nom]').waitFor()
    },
  },
  {
    nom: 'ajouter-lecture',
    scene: 'lent-ouvert',
    faire: async (e) => {
      await parcourir(e, 'D:\\autres')
      await e.boite.locator('p.rang [data-nom]').waitFor()
    },
  },
  {
    nom: 'quel-lecture',
    scene: 'lent-ouvert',
    faire: async (e) => {
      await e.content(e.nom('chateau')).click()
      await e.bouton('agir.deja_en_ligne').click()
      await e.boite.getByRole('option').first().click()
      await e.dansLaBoite('quel.choisir').click()
      await e.boite.locator('p.rang [data-nom]').waitFor()
    },
  },
  {
    nom: 'relier-lecture',
    scene: 'lent-ouvert',
    faire: async (e) => {
      await e.aller(e.nom('ancienne'))
      await e.bouton('agir.deja_son_dossier').click()
      await e.page.getByRole('main').locator('p.rang [data-nom]').waitFor()
    },
  },
  {
    nom: 'fiche-lecture',
    scene: 'lent-ouvert',
    faire: (e) => e.onglet('fiche').click(),
  },
  ...(
    [
      ['texture-transparente', 'embleme'],
      ['texture-minuscule', 'icone'],
      ['texture-tres-large', 'bandeau'],
      ['texture-sans-image', 'toile'],
      ['map-changee', 'essais.bsp'],
      ['particules-retirees', 'essais.pcf'],
    ] as const
  ).map(([nom, fichier]) => ({
    nom,
    scene: 'textures',
    faire: (e: Ecran) => e.fichier(fichier).click(),
  })),

  // ─── Fichiers et envois ────────────────────────────────────────────────────────────────────────

  { nom: 'materiau', scene: 'jour', faire: (e) => e.fichier('claymore.vmt').click() },
  { nom: 'modele', scene: 'jour', faire: (e) => e.fichier('.mdl').click() },
  { nom: 'son', scene: 'jour', faire: (e) => e.fichier('parade_1').click() },
  {
    nom: 'supprime',
    scene: 'jour',
    faire: async (e) => {
      await e.content(e.nom('vehicules')).click()
      await e.fichier('ancien').click()
    },
  },
  {
    nom: 'en-cours',
    scene: 'jour',
    faire: async (e) => {
      await e.bouton('agir.publier', { n: 9 }).click()
      await e.page.locator('.agir').getByRole('progressbar').waitFor()
    },
  },
  {
    nom: 'publie-en-partie',
    scene: 'jour',
    faire: async (e) => {
      await e.fichiers.getByRole('option').last().locator('[data-coche]').click()
      await e.bouton('agir.publier', { n: 8 }).click()
      await e.bouton('agir.cocher').waitFor()
    },
  },
  {
    nom: 'telecharge',
    scene: 'jour',
    faire: async (e) => {
      await e.content(e.nom('sons')).click()
      await e.bouton('agir.telecharger', { n: 6 }).click()
      await e.page.getByText(e.dit('repos.telecharge')).waitFor()
    },
  },
  {
    nom: 'choisir-etape-1',
    scene: 'jour',
    faire: async (e) => {
      await e.content(e.nom('map')).click()
      await e.bouton('choix.garder_la_mienne').click()
    },
  },
  {
    nom: 'choisir-etape-2',
    scene: 'jour',
    faire: async (e) => {
      await e.content(e.nom('map')).click()
      await e.bouton('choix.garder_la_mienne').click()
      await e.bouton('agir.telecharger_fichier', { fichier: 'rp_harbor.bsp' }).click()
      await e.page.getByText(e.dit('choix.etape_2')).waitFor()
    },
  },
  {
    nom: 'details-enregistres',
    scene: 'jour',
    faire: async (e) => {
      await e.onglet('fiche').click()
      await e.bouton('fiche.changer_image').click()
      await e.page.locator('[data-principal]:enabled').click()
      await e.page.getByText(e.dit('fiche.enregistree')).waitFor()
    },
  },
  {
    nom: 'details-brouillon',
    scene: 'jour',
    faire: async (e) => {
      await e.onglet('fiche').click()
      await e.page.getByLabel(e.dit('fiche.titre')).first().fill('Armes blanches')
      await e.onglet('changements').click()
      await e.onglet('fiche').click()
    },
  },
  { nom: 'apres-verification', scene: 'a-verifier', faire: verifier },
  {
    nom: 'dossiers-ignores',
    scene: 'etats',
    faire: async (e) => {
      await e.aller(e.nom('chateau'))
      await e.bouton('agir.deja_en_ligne').click()
      await e.dansLaBoite('quel.ignorer').click()
      await e.bouton('gauche.reglages').click()
      await e.choisira('D:\\autres')
      await e.dansLaBoite('reglages.ajouter_dossier').click()
      await e.dansLaBoite('reglages.retirer_dossier', { dossier: 'D:\\autres' }).click()
      await e.boite.getByText(e.dit('reglages.retire')).waitFor()
    },
  },
  {
    nom: 'compte-vide',
    scene: 'premier-rien',
    faire: async (e) => {
      await e.plus('prendre')
      await e.boite.getByText(e.dit('quel.compte_vide')).waitFor()
    },
  },

  // ─── Doublons ──────────────────────────────────────────────────────────────────────────────────

  { nom: 'doublons-debut', scene: 'doublons', faire: (e) => e.onglet('doublons').click() },
  {
    nom: 'doublons-proposee',
    scene: 'jour',
    faire: async (e) => {
      await chercherLesDoublons(e)
      await e.content(e.nom('sons')).click()
      await e.onglet('doublons').click()
      await e.page.getByText(e.dit('doublons.intro')).waitFor()
    },
  },
  {
    nom: 'doublons-recherche',
    scene: 'doublons-telecharger',
    faire: async (e) => {
      await chercherLesDoublons(e)
      await e.bouton('doublons.telecharger').click()
      await e.page.getByRole('progressbar').waitFor()
    },
  },
  {
    nom: 'doublons-different',
    scene: 'doublons',
    faire: async (e) => {
      await chercherLesDoublons(e)
      const doublons = e.page.getByRole('listbox', { name: e.dit('milieu.doublons') })
      while (!(await e.enDouble('lames.vtf').count()))
        await doublons.evaluate((n) => (n.scrollTop += 150))
      await e.enDouble('lames.vtf').click()
    },
  },
  {
    nom: 'doublons-copie',
    scene: 'doublons',
    faire: async (e) => {
      await chercherLesDoublons(e)
      await e.page.getByRole('listbox', { name: e.dit('milieu.doublons') }).press('End')
      await e.enDouble('affiche.vtf').click()
    },
  },
  {
    nom: 'doublons-modele',
    scene: 'doublons',
    faire: async (e) => {
      await chercherLesDoublons(e)
      await e.enDouble('caisse').click()
    },
  },
  { nom: 'doublons-retires', scene: 'doublons', faire: retirerLesDoublons },
  {
    nom: 'doublons-a-publier',
    scene: 'doublons',
    faire: async (e) => {
      await retirerLesDoublons(e)
      await e.bouton('doublons.fait.aller').click()
      await e.bouton('agir.publier', { n: 13 }).waitFor()
    },
  },
  { nom: 'doublons-aucun', scene: 'doublons-aucun', faire: chercherLesDoublons },
  { nom: 'doublons-a-telecharger', scene: 'doublons-telecharger', faire: chercherLesDoublons },
  { nom: 'doublons-tout-a-telecharger', scene: 'doublons-loin', faire: chercherLesDoublons },
  {
    nom: 'doublons-illisibles',
    scene: 'doublons-illisibles',
    faire: async (e) => {
      await chercherLesDoublons(e)
      await e.bouton('agir.voir').click()
    },
  },
  { nom: 'doublons-lecture', scene: 'doublons-lecture', faire: chercherLesDoublons },
  { nom: 'doublons-signe', scene: 'doublons-connus' },
  {
    nom: 'doublons-lien-refuse',
    scene: 'doublons',
    faire: async (e) => {
      await e.onglet('doublons').click()
      await e.page.getByLabel(e.dit('doublons.lien')).fill('https://steamcommunity.com/?id=200')
      await e.bouton('doublons.chercher').click()
      await e.page.getByRole('alert').waitFor()
    },
  },
  {
    nom: 'doublons-disparu',
    scene: 'doublons-disparu',
    faire: async (e) => {
      await retirerLesDoublons(e)
      await e.bouton('doublons.fait.aller').click()
      await e.bouton('agir.publier', { n: 13 }).click()
      await e.bouton('agir.remettre').waitFor()
    },
  },
  {
    nom: 'doublons-en-ligne-mais',
    scene: 'doublons-pendant',
    faire: async (e) => {
      await retirerLesDoublons(e)
      await e.bouton('doublons.fait.aller').click()
      await e.bouton('agir.publier', { n: 13 }).click()
      await e.bouton('agir.remettre').waitFor()
    },
  },
  {
    nom: 'doublons-inconnu',
    scene: 'doublons-inconnu',
    faire: async (e) => {
      await retirerLesDoublons(e)
      await e.bouton('doublons.fait.aller').click()
      await e.bouton('agir.publier', { n: 13 }).click()
      await e.bouton('agir.remettre').waitFor()
    },
  },

  // ─── Télécharger et relier ─────────────────────────────────────────────────────────────────────

  {
    nom: 'telecharger-un-content',
    scene: 'jour',
    faire: async (e) => {
      await e.plus('prendre')
      await e.boite.getByRole('option').first().click()
    },
  },
  {
    nom: 'lie-sans-telecharger',
    scene: 'etats',
    faire: async (e) => {
      await e.aller(e.nom('chateau'))
      await e.bouton('agir.deja_en_ligne').click()
      await e.boite.getByRole('option').nth(1).click()
      await e.dansLaBoite('quel.choisir').click()
      await e.bouton('agir.verifier').waitFor()
    },
  },
  {
    nom: 'modele-modifie',
    scene: 'etats',
    faire: async (e) => {
      await e.aller('Gares')
      await e.fichier('quai').click()
    },
  },
  {
    nom: 'son-modifie',
    scene: 'etats',
    faire: async (e) => {
      await e.aller('Gares')
      await e.fichier('annonce').click()
    },
  },
  {
    nom: 'tout-et-le-reste',
    scene: 'etats',
    faire: async (e) => {
      await e.page.locator('nav .tourne').waitFor({ state: 'detached' })
      await e.tout.click()
    },
  },

  // ─── États rares ───────────────────────────────────────────────────────────────────────────────

  { nom: 'jamais-verifie', scene: 'etats', faire: (e) => e.aller('Lampes') },
  { nom: 'autre-outil', scene: 'etats', faire: (e) => e.aller('Vieux port') },
  { nom: 'dossier-introuvable', scene: 'etats', faire: (e) => e.aller('Cuisine') },
  { nom: 'dossier-vide', scene: 'etats', faire: (e) => e.aller('Salon') },
  { nom: 'illisible', scene: 'etats', faire: (e) => e.aller('Radio') },
  { nom: 'presque-plein', scene: 'etats', faire: (e) => e.aller('Gares') },
  { nom: 'trop-gros', scene: 'etats', faire: (e) => e.aller('Ponts') },
  { nom: 'content-d-un-autre', scene: 'etats', faire: (e) => e.aller('Statues') },
  { nom: 'remarques', scene: 'etats', faire: (e) => e.aller('Tentes') },
  {
    nom: 'fichiers-refuses',
    scene: 'etats',
    faire: async (e) => {
      await e.aller('Tentes')
      await e.bouton('agir.voir').first().click()
    },
  },
  { nom: 'decoche', scene: 'etats', faire: (e) => e.aller('Clefs') },
  { nom: 'des-deux-cotes', scene: 'etats', faire: (e) => e.aller('Navires') },
  { nom: 'dossier-inconnu', scene: 'etats', faire: (e) => e.aller(e.nom('chateau')) },
  {
    nom: 'quel-content',
    scene: 'etats',
    faire: async (e) => {
      await e.aller(e.nom('chateau'))
      await e.bouton('agir.deja_en_ligne').click()
      await e.boite.waitFor()
    },
  },

  // ─── Échecs ────────────────────────────────────────────────────────────────────────────────────

  {
    nom: 'echec',
    scene: 'echec',
    faire: async (e) => {
      await e.bouton('agir.publier', { n: 9 }).click()
      await fini(e, 'etat.echec_publier')
    },
  },
  {
    nom: 'echec-telechargement',
    scene: 'echec',
    faire: async (e) => {
      await e.content(e.nom('sons')).click()
      await e.bouton('agir.telecharger', { n: 6 }).click()
      await fini(e, 'etat.echec_recuperer')
    },
  },
  {
    nom: 'inattendu',
    scene: 'inattendu',
    faire: async (e) => {
      await e.bouton('agir.publier', { n: 9 }).click()
      await fini(e, 'etat.echec_publier')
    },
  },
  {
    nom: 'pas-encore-visible',
    scene: 'suspens',
    faire: async (e) => {
      await e.bouton('agir.publier', { n: 9 }).click()
      await fini(e, 'etat.envoye')
    },
  },
  {
    nom: 'publie-avant-toi',
    scene: 'croise',
    faire: async (e) => {
      await e.bouton('agir.publier', { n: 9 }).click()
      await e.bouton('agir.telecharger_fichier', { fichier: 'fourreau.vtf' }).waitFor()
    },
  },
  {
    nom: 'annonce-ratee',
    scene: 'discord',
    faire: async (e) => {
      await e.bouton('agir.publier', { n: 9 }).click()
      await e.bouton('agir.renvoyer_annonce').waitFor()
    },
  },
  {
    nom: 'lien-douteux',
    scene: 'lien-douteux',
    faire: async (e) => {
      await e.bouton('agir.verifier').click()
      await e.bouton('agir.erreur_lien').waitFor()
    },
  },

  // ─── Choix ─────────────────────────────────────────────────────────────────────────────────────

  { nom: 'plusieurs-choix', scene: 'choix', faire: (e) => e.content(e.nom('map')).click() },
  {
    nom: 'choix-modele',
    scene: 'choix',
    faire: async (e) => {
      await e.content(e.nom('map')).click()
      await e.fichier('phare').click()
    },
  },
  {
    nom: 'choix-texte',
    scene: 'trancher',
    faire: async (e) => {
      await e.content(e.nom('map')).click()
      await e.fichier('eau.vmt').click()
    },
  },
  {
    nom: 'choix-supprime',
    scene: 'choix',
    faire: async (e) => {
      await e.content(e.nom('map')).click()
      await e.fichier('bouee').click()
    },
  },

  // ─── Outil ─────────────────────────────────────────────────────────────────────────────────────

  { nom: 'mode-lecture', scene: 'lecture' },
  { nom: 'sans-steam', scene: 'sans-steam' },
  { nom: 'disque-absent', scene: 'racine' },
  { nom: 'reprise', scene: 'reprise' },
  {
    nom: 'fermer',
    scene: 'jour',
    faire: async (e) => {
      await e.bouton('agir.publier', { n: 9 }).click()
      await e.bouton('commun.fermer').click()
      await e.boite.waitFor()
    },
  },

  // ─── Ajouter ───────────────────────────────────────────────────────────────────────────────────

  {
    nom: 'ajouter-plusieurs',
    scene: 'jour',
    faire: async (e) => {
      await parcourir(e, 'D:\\autres')
      await e.dansLaBoite('ajouter.ajouter', { n: 3 }).waitFor()
    },
  },
  {
    nom: 'ajouter-titre-long',
    scene: 'jour',
    faire: async (e) => {
      await parcourir(e, `D:\\contents\\${e.nom('chateau')}`)
      await e.boite
        .getByRole('textbox')
        .nth(1)
        .fill('Modèles de personnages, armes blanches et véhicules du vieux port, partie 2')
    },
  },
  {
    nom: 'ajouter-sans-image',
    scene: 'jour',
    faire: async (e) => {
      await parcourir(e, `D:\\contents\\${e.nom('chateau')}`)
      await e.boite.getByRole('checkbox').check()
    },
  },
  {
    nom: 'ajouter-image-choisie',
    scene: 'jour',
    faire: async (e) => {
      await parcourir(e, `D:\\contents\\${e.nom('chateau')}`)
      await e.dansLaBoite('ajouter.choisir_image').click()
      await e.dansLaBoite('ajouter.retirer_image').waitFor()
    },
  },
  {
    nom: 'ajouter-refuse',
    scene: 'jour',
    faire: async (e) => {
      await parcourir(e, `D:\\contents\\${e.nom('chateau')}`)
      await e.boite.getByRole('textbox').nth(1).fill('refus')
      await e.dansLaBoite('ajouter.publier').click()
      await e.boite.getByRole('alert').waitFor()
    },
  },
  { nom: 'reglages-discord', scene: 'discord', faire: (e) => e.bouton('gauche.reglages').click() },
  {
    nom: 'webhook-neuf',
    scene: 'discord',
    faire: async (e) => {
      await e.bouton('gauche.reglages').click()
      await e.dansLaBoite('discord.ajouter').click()
    },
  },
  {
    nom: 'webhook-contributeurs',
    scene: 'discord',
    faire: async (e) => {
      await e.bouton('gauche.reglages').click()
      await e.dansLaBoite('discord.modifier_nom', { nom: 'Cartes' }).click()
    },
  },
  { nom: 'annonce-chez-un-autre', scene: 'discord-recu' },

  // ─── Premier lancement ─────────────────────────────────────────────────────────────────────────

  { nom: 'premier-connu', scene: 'premier-connu' },
  {
    nom: 'premier-sans-dossier',
    scene: 'premier',
    faire: async (e) => {
      await e.bouton('premier.sans_dossier').click()
      await e.contents.waitFor()
    },
  },
  {
    nom: 'premier-rien',
    scene: 'premier-rien',
    faire: async (e) => {
      await e.bouton('premier.sans_dossier').click()
      await e.page
        .locator('[data-principal]')
        .filter({ hasText: e.dit('gauche.nouveau') })
        .waitFor()
    },
  },
  { nom: 'premier-sans-steam', scene: 'premier-sans-steam' },

  // ─── Beaucoup ──────────────────────────────────────────────────────────────────────────────────

  { nom: 'trois-cents', scene: 'trois-cents', faire: (e) => e.contents.press('End') },
  { nom: 'dix-mille', scene: 'enorme', faire: (e) => e.content(e.nom('vehicules')).click() },
]
