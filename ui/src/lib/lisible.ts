const SENS = '\\u061c\\u200e\\u200f\\u202a-\\u202e\\u2066-\\u2069'
const CACHES =
  `${SENS}\\0-\\x08\\x0b-\\x1f\\x7f-\\x9f\\u00ad\\u180e\\u200b\\u2028\\u2029` +
  '\\u2060-\\u206f\\ufeff\\u{e0000}-\\u{e007f}'

const SENS_SEUL = new RegExp(`[${SENS}]`, 'gu')
const DANS_UN_TEXTE = new RegExp(`[${CACHES}]`, 'gu')
const DANS_UN_CHEMIN = /(?! )[\p{Default_Ignorable_Code_Point}\p{Cc}\p{Z}\u2800]/gu

const nommer = (signe: string) =>
  `<U+${signe.codePointAt(0)!.toString(16).toUpperCase().padStart(4, '0')}>`

export const lisible = (texte: string) => texte.replace(DANS_UN_TEXTE, '')
export const cheminLisible = (chemin: string) => chemin.replace(DANS_UN_CHEMIN, nommer)
export const codeLisible = (ligne: string) => ligne.replace(SENS_SEUL, nommer)
export const nomCite = (nom: string) =>
  lisible(nom)
    .replace(/[«»“”„"‹›]/g, '')
    .replace(/\s+/g, ' ')
    .trim() || '?'
