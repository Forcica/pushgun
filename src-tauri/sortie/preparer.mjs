import { createHash } from 'node:crypto'
import { existsSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { lireLOutil, verifier } from './versions.mjs'

const [dossier] = process.argv.slice(2)
const arreter = (raison) => {
  console.error(raison)
  process.exit(1)
}
if (!dossier) arreter('Il manque le dossier à préparer.')

const { version, setup, portable, depot, pubkey } = lireLOutil()
let notes
try {
  notes = verifier().notes
} catch (e) {
  arreter(e.message)
}
const ici = (fichier) => join(dossier, fichier)
const exiger = (fichier) => {
  if (!existsSync(ici(fichier))) arreter(`Il manque ${fichier} dans ${dossier}.`)
  return readFileSync(ici(fichier))
}

const enClair = (texte) => Buffer.from(texte, 'base64').toString('utf8').split('\n')
const numero = (ligne) => Buffer.from(ligne, 'base64').subarray(2, 10).toString('hex')
const page = depot.replace(/\/+$/, '')

function signe(fichier) {
  const signature = exiger(`${fichier}.sig`).toString('utf8').trim()
  const lignes = enClair(signature)
  if (numero(lignes[1]) !== numero(enClair(pubkey)[1])) {
    arreter(`${fichier}.sig vient d'une autre clé que celle de tauri.conf.json.`)
  }
  const notees = lignes[2].split('\t')
  if (!notees.includes(`version:${version}`) || !notees.includes(`file:${fichier}`)) {
    arreter(`${fichier}.sig n'est pas la signature de la ${version}.`)
  }
  return { signature, url: `${page}/releases/download/v${version}/${fichier}` }
}

const fichiers = [setup, portable]
const sommes = fichiers.map((fichier) => {
  const empreinte = createHash('sha256').update(exiger(fichier)).digest('hex')
  return `${empreinte}  ${fichier}\n`
})
writeFileSync(ici('SHA256SUMS.txt'), sommes.join(''))
writeFileSync(ici('notes.md'), `${notes}\n`)
const prets = [...fichiers, 'SHA256SUMS.txt']

if (pubkey) {
  const fiche = {
    version,
    notes,
    pub_date: new Date().toISOString().replace(/\.\d+Z$/, 'Z'),
    platforms: {
      'windows-x86_64': signe(setup),
      'windows-x86_64-portable': signe(portable),
    },
  }
  writeFileSync(ici('latest.json'), JSON.stringify(fiche, null, 2) + '\n')
  prets.push('latest.json')
} else {
  console.error('Sans clé publique, cette version ne pourra pas se mettre à jour seule.')
}
console.log(prets.join('\n'))
