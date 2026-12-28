import { existsSync, readdirSync, readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import ts from 'typescript'
import { describe, expect, it } from 'vitest'

const racine = process.env.MOTEUR
  ? `${process.env.MOTEUR}/`
  : fileURLToPath(new URL('../../../', import.meta.url))
const commandes = `${racine}src-tauri/src/commandes.rs`

// ─── Rust ────────────────────────────────────────────────────────────────────────────────────────

const lire = (chemin: string) =>
  readFileSync(chemin, 'utf8')
    .split('#[cfg(test)]')[0]!
    .replace(/^\s*\/\/.*$/gm, '')
const camel = (nom: string) => nom.replace(/_(\w)/g, (_, l: string) => l.toUpperCase())
const serpent = (nom: string) => nom.replace(/\B([A-Z])/g, '_$1').toLowerCase()

function morceaux(texte: string): string[] {
  const suite: string[] = []
  let profondeur = 0
  let courant = ''
  for (const lettre of texte) {
    if ('<({['.includes(lettre)) profondeur++
    if ('>)}]'.includes(lettre)) profondeur--
    if (lettre === ',' && profondeur === 0) {
      suite.push(courant.trim())
      courant = ''
    } else courant += lettre
  }
  return [...suite, courant.trim()].filter(Boolean)
}

interface Declaration {
  attributs: string
  sorte: 'struct' | 'enum'
  corps: string
}
function declarations(textes: string[]): Map<string, Declaration> {
  const table = new Map<string, Declaration>()
  for (const texte of textes)
    for (const m of texte.matchAll(
      /((?:#\[[^\]]*\]\s*)*)pub(?:\(crate\))? (struct|enum) (\w+) \{/g,
    )) {
      const debut = m.index + m[0].length
      let fin = debut
      for (let profondeur = 1; profondeur > 0; fin++) {
        if (texte[fin] === '{') profondeur++
        if (texte[fin] === '}') profondeur--
      }
      const [, attributs = '', sorte, nom] = m
      table.set(nom!, {
        attributs,
        sorte: sorte as Declaration['sorte'],
        corps: texte.slice(debut, fin - 1),
      })
    }
  return table
}

const objet = (champs: Map<string, string>) =>
  `{${[...champs]
    .sort(([a], [b]) => (a < b ? -1 : 1))
    .map(([nom, forme]) => `${nom}:${forme}`)
    .join(',')}}`
const union = (formes: string[]) => [...new Set(formes)].sort().join('|')

class Rust {
  constructor(private table: Map<string, Declaration>) {}

  forme(type: string): string {
    const m = /^(?:\w+::)*(\w+)(?:<(.*)>)?$/s.exec(type.trim())
    if (type.trim() === '()') return 'void'
    if (!m) throw new Error(`Type Rust inconnu : ${type}`)
    const [, nom, dedans] = m
    if (nom === 'Option') return union([...this.forme(dedans!).split('¦'), 'null'])
    if (nom === 'Vec') return `[${this.forme(dedans!)}]`
    if (nom === 'String' || nom === 'Id') return 'string'
    if (nom === 'bool') return 'boolean'
    if (/^([iuf](8|16|32|64|size)|Cle)$/.test(nom!)) return 'number'
    if (nom === 'Valeurs') return '<number|string>'
    const d = this.table.get(nom!)
    if (!d) throw new Error(`Type Rust absent : ${nom}`)
    return d.sorte === 'struct' ? objet(this.champs(d.corps, d.attributs)) : this.enumeration(d)
  }

  private champs(corps: string, attributs: string): Map<string, string> {
    const champs = new Map<string, string>()
    for (const morceau of morceaux(corps)) {
      const m = /^((?:#\[[^\]]*\]\s*)*)(?:pub(?:\(crate\))? )?(\w+): (.+)$/s.exec(morceau)
      if (!m) throw new Error(`Champ illisible : ${morceau}`)
      const [, devant = '', nom, type] = m
      if (devant.includes('flatten')) {
        const d = this.table.get(type!)!
        for (const [cle, forme] of this.champs(d.corps, d.attributs)) champs.set(cle, forme)
        continue
      }
      const autre = /rename = "(\w+)"/.exec(devant)?.[1]
      const nomJson = attributs.includes('rename_all = "camelCase"') ? camel(nom!) : nom!
      champs.set(autre ?? nomJson, this.forme(type!))
    }
    return champs
  }

  private enumeration({ corps, attributs }: Declaration): string {
    const etiquette = /tag = "(\w+)"/.exec(attributs)?.[1]
    return union(
      morceaux(corps).map((variante) => {
        const [, nom, dedans] = /^(?:#\[[^\]]*\]\s*)*(\w+)(?:\s*\{(.*)\})?$/s.exec(variante)!
        if (!etiquette) return `"${serpent(nom!)}"`
        return objet(
          this.champs(dedans ?? '', '').set(etiquette, `"${serpent(nom!)}"`) as Map<string, string>,
        )
      }),
    )
  }

  commandes(texte: string): Map<string, string> {
    const table = new Map<string, string>()
    for (const [, nom, liste, retour] of texte.matchAll(
      /#\[tauri::command\]\s*(?:pub )?async fn (\w+)\(([^)]*(?:\([^)]*\)[^)]*)*)\) -> Resultat<(.+?)> \{/gs,
    )) {
      const arguments_ = new Map(
        morceaux(liste!)
          .map((a) => a.split(/:\s(.+)/s) as [string, string])
          .filter(([, type]) => !/State<|EtatMoteur|EtatAssistant|AppHandle/.test(type))
          .map(([cle, type]) => [camel(cle), this.forme(type)]),
      )
      table.set(nom!, `${objet(arguments_)} → ${this.forme(retour!)}`)
    }
    return table
  }
}

// ─── TypeScript ──────────────────────────────────────────────────────────────────────────────────

function lireMoteur() {
  const chemin = fileURLToPath(new URL('./moteur.ts', import.meta.url))
  const programme = ts.createProgram([chemin], {
    strict: true,
    noEmit: true,
    skipLibCheck: true,
    allowImportingTsExtensions: true,
    target: ts.ScriptTarget.ES2023,
    moduleResolution: ts.ModuleResolutionKind.Bundler,
    module: ts.ModuleKind.ESNext,
    types: [],
  })
  const lecteur = programme.getTypeChecker()
  const fichier = programme.getSourceFile(chemin)!

  function forme(type: ts.Type): string {
    if (type.flags & (ts.TypeFlags.Undefined | ts.TypeFlags.Null)) return 'null'
    if (type.flags & ts.TypeFlags.Void) return 'void'
    if (type.flags & ts.TypeFlags.BooleanLike) return 'boolean'
    if (type.isStringLiteral()) return JSON.stringify(type.value)
    if (type.flags & ts.TypeFlags.String) return 'string'
    if (type.flags & ts.TypeFlags.Number) return 'number'
    if (type.isUnion()) return union(type.types.map(forme))
    if (lecteur.isArrayType(type))
      return `[${forme(lecteur.getTypeArguments(type as ts.TypeReference)[0]!)}]`
    const table = lecteur.getIndexInfoOfType(type, ts.IndexKind.String)
    if (table) return `<${forme(table.type)}>`
    return objet(
      new Map(
        lecteur
          .getPropertiesOfType(type)
          .map((p) => [p.name, forme(lecteur.getTypeOfSymbolAtLocation(p, fichier))]),
      ),
    )
  }

  const moteur = fichier.statements.find(
    (s): s is ts.InterfaceDeclaration => ts.isInterfaceDeclaration(s) && s.name.text === 'Moteur',
  )!
  const methodes = new Map<
    string,
    { parametres: string[]; retour: string; ecoute: string | null }
  >()
  for (const p of lecteur.getPropertiesOfType(lecteur.getTypeAtLocation(moteur))) {
    const [signature] = lecteur.getTypeOfSymbolAtLocation(p, moteur).getCallSignatures()
    const types = signature!
      .getParameters()
      .map((x) => lecteur.getTypeOfSymbolAtLocation(x, moteur))
    const promesse = lecteur.getTypeArguments(signature!.getReturnType() as ts.TypeReference)[0]!
    const suite = types[0]?.getCallSignatures()[0]
    const recu = suite?.getParameters()[0]
    methodes.set(p.name, {
      parametres: suite ? [] : types.map(forme),
      retour: suite ? '' : forme(promesse),
      ecoute: suite
        ? recu
          ? forme(lecteur.getTypeOfSymbolAtLocation(recu, moteur))
          : 'void'
        : null,
    })
  }
  return methodes
}

describe.skipIf(!existsSync(commandes))('le moteur Rust', () => {
  const methodes = lireMoteur()
  const branchement = readFileSync(new URL('./moteur-tauri.ts', import.meta.url), 'utf8')
  const communs = ['types', 'erreur', 'langue'].map((f) =>
    lire(`${racine}crates/coeur/src/${f}.rs`),
  )
  const mcp = `${racine}crates/mcp/src/`
  const assistants = existsSync(mcp)
    ? readdirSync(mcp, { encoding: 'utf8', recursive: true })
        .filter((f) => f.endsWith('.rs'))
        .map((f) => lire(mcp + f))
    : []
  const mises = `${racine}src-tauri/src/mises_a_jour/`
  const misesAJour = existsSync(mises)
    ? ['mod', 'branchement'].map((f) => lire(`${mises}${f}.rs`))
    : []
  const rust = new Rust(declarations([...communs, ...misesAJour]))
  const rustDesAssistants = new Rust(declarations([...communs, ...assistants]))

  it('a chaque commande, avec les mêmes arguments et la même réponse', () => {
    const attendues = new Map([
      ...rust.commandes(lire(commandes)),
      ...misesAJour.flatMap((texte) => [...rust.commandes(texte)]),
      ...rustDesAssistants.commandes(lire(`${racine}src-tauri/src/assistant.rs`)),
    ])
    attendues.delete('interface_prete')
    attendues.set('creer_content', attendues.get('creer_content')!.replace('"amis"|', ''))
    const appelees = new Map<string, string>()
    for (const [, methode, parametres, commande, valeurs = ''] of branchement.matchAll(
      /(\w+): \(([^)]*)\) =>\s*appeler\('(\w+)'(?:, \{([^}]*)\})?\)/g,
    )) {
      const { parametres: types, retour } = methodes.get(methode!)!
      const noms = parametres!.split(',').map((x) => x.trim())
      const envoyes = new Map(
        valeurs
          .split(',')
          .map((x) => x.trim())
          .filter(Boolean)
          .map((nom) => [nom, types[noms.indexOf(nom)]!]),
      )
      appelees.set(commande!, `${objet(envoyes)} → ${retour}`)
    }
    expect(appelees.size).toBeGreaterThan(40)
    const ranger = (table: Map<string, string>) => Object.fromEntries([...table].sort())
    expect(ranger(appelees)).toEqual(ranger(attendues))
  })

  it('annonce les mêmes événements, avec les mêmes champs', () => {
    const dits = new Set(
      [lire(`${racine}src-tauri/src/fenetre.rs`), ...misesAJour].flatMap((texte) =>
        [...texte.matchAll(/\.dire\("(\w+)"/g)].map((m) => m[1]!),
      ),
    )
    const recus: Record<string, string> = {}
    for (const [, methode, evenement] of branchement.matchAll(
      /(\w+): \(suite\) => ecouter\('(\w+)'/g,
    ))
      recus[evenement!] = methodes.get(methode!)!.ecoute!
    expect(Object.keys(recus).sort()).toEqual([...dits].sort())
    expect(recus).toEqual({
      steam: rust.forme('Steam'),
      content: rust.forme('Content'),
      image: rust.forme('ImageRecue'),
      tache: rust.forme('Tache'),
      taches: rust.forme('Vec<Tache>'),
      avancement_dossiers: rust.forme('AvancementDossiers'),
      assistant: rustDesAssistants.forme('Etat'),
      mise_a_jour: rust.forme('MiseAJour'),
      montrer_envois: 'void',
    })
  })
})
