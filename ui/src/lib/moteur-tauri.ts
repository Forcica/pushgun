import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { open } from '@tauri-apps/plugin-dialog'
import { enErreur } from './erreur'
import type { Arret, Plateforme } from './moteur'

async function appeler<T>(commande: string, arguments_: Record<string, unknown> = {}): Promise<T> {
  try {
    return await invoke<T>(commande, arguments_)
  } catch (cause) {
    throw enErreur(cause)
  }
}

function ecouter<T>(nom: string, suite: (valeur: T) => void): Promise<Arret> {
  return listen<T>(nom, (evenement) => suite(evenement.payload))
}

export function creerMoteurTauri(): Plateforme {
  const fenetre = getCurrentWindow()
  return {
    moteur: {
      demarrage: () => appeler('demarrage'),
      lireReglages: () => appeler('lire_reglages'),
      ecrireReglages: (reglages) => appeler('ecrire_reglages', { reglages }),
      enregistrerSalon: (salon) => appeler('enregistrer_salon', { salon }),
      retirerSalon: (id) => appeler('retirer_salon', { id }),
      testerSalon: (id) => appeler('tester_salon', { id }),
      annoncePrevue: (id) => appeler('annonce_prevue', { id }),
      proposerLiens: (dossiers, lien) => appeler('proposer_liens', { dossiers, lien }),
      demanderImages: (ids) => appeler('demander_images', { ids }),
      enregistrerLiens: (liens) => appeler('enregistrer_liens', { liens }),
      retirerLien: (id) => appeler('retirer_lien', { id }),
      creerContent: (creation) => appeler('creer_content', { creation }),
      proposerDossier: (id, parent) => appeler('proposer_dossier', { id, parent }),
      telechargerDans: (id, dossier) => appeler('telecharger_dans', { id, dossier }),
      fiche: (id) => appeler('fiche', { id }),
      modifierFiche: (id, modification) => appeler('modifier_fiche', { id, modification }),
      listerContents: () => appeler('lister_contents'),
      verifier: (ids) => appeler('verifier', { ids }),
      changements: (id) => appeler('changements', { id }),
      controler: (id, chemins) => appeler('controler', { id, chemins }),
      apercu: (id, chemin, cote) => appeler('apercu', { id, chemin, cote }),
      vignettes: (id, cote, chemins) => appeler('vignettes', { id, cote, chemins }),
      apercuImage: (chemin) => appeler('apercu_image', { chemin }),
      comparer: (ids) => appeler('comparer', { ids }),
      cocher: (id, chemins, coche) => appeler('cocher', { id, chemins, coche }),
      publier: (demandes) => appeler('publier', { demandes }),
      recuperer: (ids) => appeler('recuperer', { ids }),
      resoudre: (id, choix) => appeler('resoudre', { id, choix }),
      reglerCollection: (id, lien) => appeler('regler_collection', { id, lien }),
      doublons: (id) => appeler('doublons', { id }),
      chercherDoublons: (id, telecharger) => appeler('chercher_doublons', { id, telecharger }),
      retirerDoublons: (id, chemins) => appeler('retirer_doublons', { id, chemins }),
      remettreDoublons: (id) => appeler('remettre_doublons', { id }),
      lireAssistant: () => appeler('lire_assistant'),
      reglerAssistant: (niveau, contents) => appeler('regler_assistant', { niveau, contents }),
      couperAssistant: () => appeler('couper_assistant'),
      repondreAssistant: (cle, accord, imageDessinee) =>
        appeler('repondre_assistant', { cle, accord, imageDessinee }),
      configurationAssistant: () => appeler('configuration_assistant'),
      lireMiseAJour: () => appeler('lire_mise_a_jour'),
      chercherMiseAJour: () => appeler('chercher_mise_a_jour'),
      installerMiseAJour: () => appeler('installer_mise_a_jour'),
      ouvrirPageMiseAJour: () => appeler('ouvrir_page_mise_a_jour'),
      listerTaches: () => appeler('lister_taches'),
      annulerTache: (cle) => appeler('annuler_tache', { cle }),
      renvoyerAnnonce: (cle) => appeler('renvoyer_annonce', { cle }),
      historique: (id) => appeler('historique', { id }),
      ouvrirDossier: (id) => appeler('ouvrir_dossier', { id }),
      ouvrirPage: (id) => appeler('ouvrir_page', { id }),
      ouvrirHistoriqueSteam: (id) => appeler('ouvrir_historique_steam', { id }),
      ouvrirSauvegardes: () => appeler('ouvrir_sauvegardes'),
      ouvrirSteam: () => appeler('ouvrir_steam'),
      ouvrirJournal: () => appeler('ouvrir_journal'),
      ouvrirAideDiscord: () => appeler('ouvrir_aide_discord'),
      quitter: (terminer) => appeler('quitter', { terminer }),
      surSteam: (suite) => ecouter('steam', suite),
      surContent: (suite) => ecouter('content', suite),
      surImage: (suite) => ecouter('image', suite),
      surTache: (suite) => ecouter('tache', suite),
      surTaches: (suite) => ecouter('taches', suite),
      surAssistant: (suite) => ecouter('assistant', suite),
      surMiseAJour: (suite) => ecouter('mise_a_jour', suite),
      surAvancementDossiers: (suite) => ecouter('avancement_dossiers', suite),
      surMontrerEnvois: (suite) => ecouter('montrer_envois', suite),
    },
    fenetre: {
      deplacer: () => fenetre.startDragging(),
      reduire: () => fenetre.minimize(),
      basculerTaille: () => fenetre.toggleMaximize(),
      estAgrandie: () => fenetre.isMaximized(),
      surTaille: (suite) => fenetre.onResized(suite),
      surFermeture: (suite) =>
        fenetre.onCloseRequested((evenement) => {
          evenement.preventDefault()
          suite()
        }),
      choisirDossier: (title, depart) =>
        open({ title, directory: true, defaultPath: depart ?? undefined }),
      choisirImage: (title, name) =>
        open({ title, filters: [{ name, extensions: ['jpg', 'jpeg', 'png', 'gif'] }] }),
      copier: (texte) => navigator.clipboard.writeText(texte),
    },
  }
}
