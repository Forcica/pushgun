import { readFileSync } from 'node:fs'

const [programme, ...chemins] = process.argv.slice(2)
const octets = readFileSync(programme)
const formes = chemins.flatMap((chemin) => [
  `${chemin}\\`,
  `${chemin}/`,
  `${chemin.replaceAll('\\', '/')}/`,
])
const trouves = [...new Set(formes)].filter(
  (chemin) =>
    octets.includes(Buffer.from(chemin, 'utf8')) || octets.includes(Buffer.from(chemin, 'utf16le')),
)
if (trouves.length) {
  console.error(`Des chemins de cette machine restent dans le programme : ${trouves.join(', ')}`)
  process.exit(1)
}
console.log('Aucun chemin de cette machine dans le programme.')
