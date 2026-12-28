import { readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { pathToFileURL } from 'node:url'

export const depot = join(import.meta.dirname, '../..')
const lire = (...chemin) => readFileSync(join(depot, ...chemin), 'utf8').replaceAll('\r\n', '\n')

export function lireLOutil() {
  const { productName: nom, version, plugins } = JSON.parse(lire('src-tauri/tauri.conf.json'))
  return {
    nom,
    version,
    setup: `${nom}_${version}_x64-setup.exe`,
    portable: `${nom}_${version}_portable.zip`,
    ...plugins.updater,
  }
}

export function lireLeJournal(texte = lire('CHANGELOG.md')) {
  const [, premiere = ''] = texte.split(/^## /m)
  const fin = premiere.indexOf('\n')
  const titre = fin < 0 ? premiere : premiere.slice(0, fin)
  return {
    version: titre.trim().split(/\s/)[0].replace(/^v/, ''),
    notes: fin < 0 ? '' : premiere.slice(fin).trim(),
  }
}

export function verifier(etiquette) {
  const { version, pubkey } = lireLOutil()
  const cargo = /^\[workspace\.package\][^[]*?^version = "([^"]+)"/ms.exec(lire('Cargo.toml'))?.[1]
  const journal = lireLeJournal()
  const trouvees = {
    'src-tauri/tauri.conf.json': version,
    'Cargo.toml': cargo,
    'CHANGELOG.md': journal.version,
    ...(etiquette === undefined ? {} : { "l'étiquette": etiquette.replace(/^v/, '') }),
  }
  if (new Set(Object.values(trouvees)).size > 1) {
    const lignes = Object.entries(trouvees).map(([ou, v]) => `  ${ou} : ${v ?? 'absente'}`)
    throw new Error(`Les versions ne sont pas égales :\n${lignes.join('\n')}`)
  }
  if (etiquette !== undefined && etiquette !== `v${version}`) {
    throw new Error(`L'étiquette doit être v${version}, pas ${etiquette}.`)
  }
  if (etiquette !== undefined && !pubkey) {
    throw new Error(
      'Pas de clé publique dans tauri.conf.json : cette version ne pourrait jamais se mettre à jour. Voir docs/SORTIE.md.',
    )
  }
  if (!journal.notes) throw new Error(`CHANGELOG.md ne dit rien de la ${version}.`)
  return { version, notes: journal.notes }
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) {
  try {
    const [etiquette, notes] = process.argv.slice(2)
    const lu = verifier(etiquette)
    if (notes) writeFileSync(notes, `${lu.notes}\n`)
    console.log(lu.version)
  } catch (e) {
    console.error(e.message)
    process.exit(1)
  }
}
