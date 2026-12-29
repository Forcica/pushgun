import type { ActionErreur, Erreur } from '../types'

const erreur = (
  code: string,
  action: ActionErreur,
  valeurs: Erreur['valeurs'] = {},
  partiel: Partial<Erreur> = {},
): Erreur => ({ code, valeurs, technique: null, chemin: null, action, ...partiel })

export const PANNES = {
  delai: () => erreur('steam_delai_envoi', 'reessayer', { essais: 3, envoi: 'ancienne' }),
  acces: (nom: string) => erreur('steam_acces', 'ouvrir_page', { nom }),
  ferme: () => erreur('steam_ferme', 'ouvrir_steam'),
  protege: (chemin: string) => erreur('fichier_protege', 'ouvrir_dossier', {}, { chemin }),
  placePrise: (chemin: string) => erreur('place_prise_dossier', 'ouvrir_dossier', {}, { chemin }),
  dossierAbsent: (nom: string) => erreur('dossier_absent', 'choisir_dossier', { nom }),
  racineAbsente: (dossier: string) => erreur('racine_absente', 'choisir_dossier', { dossier }),
  pasDeContent: () => erreur('pas_de_content', 'choisir_dossier'),
  pasVisible: (nom: string) => erreur('pas_encore_visible', 'ouvrir_page', { nom }),
  plusRecent: (auteur: string, version: number) =>
    erreur('plus_recent_auteur', 'recuperer', { auteur, version }),
  lienDouteux: (nom: string, titre: string) =>
    erreur('lien_douteux', 'choisir_dossier', { communs: 3, total: 2023, nom, titre }),
  lienPris: (nom: string) => erreur('lien_deja_pris', 'aucune', { nom }),
  dossierPris: (nom: string) => erreur('dossier_deja_pris', 'aucune', { nom }),
  discordEchec: () => erreur('discord_echec', 'aucune'),
  discordRefus: () => erreur('discord_refus', 'aucune'),
  image: () => erreur('image_refusee_steam', 'aucune', { page: 'vide' }),
  imageRefusee: () => erreur('image_refusee', 'aucune'),
  collection: (code: 'introuvable' | 'vide') => erreur(`collection_${code}`, 'aucune'),
  pasUneCollection: () => erreur('pas_une_collection', 'aucune'),
  doublonChange: (chemin: string) => erreur('doublon_change', 'aucune', {}, { chemin }),
  retrait: (code: 'disparu' | 'inconnu', n: number, nom: string) =>
    erreur(`retrait_${code}`, 'aucune', { n, nom }),
  maj: (code: string, valeurs: Erreur['valeurs'] = {}) =>
    erreur(`maj_${code}`, ['ancienne', 'demande'].includes(code) ? 'aucune' : 'reessayer', valeurs),
  apercu: () => erreur('apercu_impossible', 'aucune'),
  lecture: () => erreur('mode_lecture', 'aucune'),
  inattendu: (technique: string) => erreur('inattendu', 'reessayer', {}, { technique }),
}
