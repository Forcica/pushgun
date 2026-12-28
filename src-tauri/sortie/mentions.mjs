import { execFileSync } from 'node:child_process'
import { existsSync, readdirSync, readFileSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

const ici = dirname(fileURLToPath(import.meta.url))
const depot = join(ici, '../..')
const lire = (...chemin) => readFileSync(join(depot, ...chemin), 'utf8').replaceAll('\r\n', '\n')
const [large, mince] = ['=', '-'].map((signe) => signe.repeat(80))
const bloc = (licence, utilisateurs, texte) =>
  [large, licence, ...utilisateurs.map((u) => `  ${u}`), mince, texte.trim(), ''].join('\n')

const about = ['about', 'generate', '--fail', '--locked', '--manifest-path', 'src-tauri/Cargo.toml']
const options = { cwd: depot, encoding: 'utf8', maxBuffer: 1 << 26 }
const config = ['--config', 'about.toml', 'src-tauri/sortie/mentions.hbs']
const rust = execFileSync('cargo', [...about, ...config], options).replaceAll('\r\n', '\n')

const parTexte = new Map()
for (const [chemin, infos] of Object.entries(JSON.parse(lire('ui/package-lock.json')).packages)) {
  if (!chemin || infos.dev) continue
  const fichiers = readdirSync(join(depot, 'ui', chemin)).filter((f) => /^licen[cs]e/i.test(f))
  const texte = fichiers.length
    ? fichiers.map((f) => lire('ui', chemin, f).trim()).join('\n\n')
    : `This package ships no license file. It declares: ${infos.license}`
  const cle = `${infos.license}\n${texte}`
  const nom = `${chemin.replace(/^.*node_modules\//, '')} ${infos.version}`
  parTexte.set(cle, [...(parTexte.get(cle) ?? []), nom])
}
const interfaces = [...parTexte].map(([cle, noms]) => {
  const fin = cle.indexOf('\n')
  return bloc(cle.slice(0, fin), noms, cle.slice(fin + 1))
})

const police = ['ui', 'public', 'mona-sans-OFL.txt']
if (existsSync(join(depot, ...police))) {
  interfaces.push(bloc('SIL Open Font License 1.1', ['Mona Sans'], lire(...police)))
}

const tout = [
  'This program uses the components below. Each one keeps its own license.\n',
  lire('src-tauri/sortie/mentions-autres.txt'),
  ...interfaces,
  rust.trim() + '\n',
]
writeFileSync(join(depot, 'THIRD-PARTY-LICENSES.txt'), tout.join('\n'))
console.log(`THIRD-PARTY-LICENSES.txt : ${interfaces.length} textes pour l'interface.`)
