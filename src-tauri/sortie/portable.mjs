import { readdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { crc32 } from 'node:zlib'
import { lireLOutil } from './versions.mjs'
import { emballer } from './zip.mjs'

const LISTE = 'fichiers.json'

const [source, sortie = '.'] = process.argv.slice(2)
const { nom, version, portable } = lireLOutil()
const entrees = readdirSync(source, { withFileTypes: true })
const refus = entrees.filter((e) => !e.isFile() || e.name === LISTE)
if (refus.length) {
  console.error(`Seulement des fichiers, sans ${LISTE} : ${refus.map((e) => e.name).join(', ')}`)
  process.exit(1)
}
const noms = entrees.map((e) => e.name).sort()
const exiges = [
  `${nom}.exe`,
  'steam_api64.dll',
  'LICENSE.txt',
  'NOTICE.md',
  'THIRD-PARTY-LICENSES.txt',
]
for (const attendu of exiges) {
  if (!noms.includes(attendu)) {
    console.error(`Il manque ${attendu} dans ${source}.`)
    process.exit(1)
  }
}
const lus = noms.map((n) => [n, readFileSync(join(source, n))])
const contenus = Object.fromEntries(lus.map(([n, o]) => [n, [o.length, crc32(o)]]))
const liste = Buffer.from(JSON.stringify({ version, fichiers: contenus }, null, 2) + '\n')
const tout = [...lus, [LISTE, liste]].map(([n, o]) => [`${nom}/${n}`, o])
writeFileSync(join(sortie, portable), emballer(tout))
console.log(`${portable} : ${noms.join(', ')}`)
