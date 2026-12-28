const DESSINES =
  /^[ -~\u00a0-\u00ac\u00ae-\u00b4\u00b6-\u00ff\u0131\u0152\u0153\u1ea0-\u1ed9\u2010-\u2026\u202f\u2039\u203a\u20ac\u2122\u2191\u2193\u2212]*$/

export const policeDesTitresEcrit = (texte: string) => DESSINES.test(texte)
export const titre = (texte: string) => ['titre', { autre: !policeDesTitresEcrit(texte) }]
