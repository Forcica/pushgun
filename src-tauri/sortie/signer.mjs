import { spawnSync } from 'node:child_process'
import { join, resolve } from 'node:path'
import { lireLOutil } from './versions.mjs'

const dossier = resolve(process.argv[2] ?? '.')
const { version, setup, portable, pubkey } = lireLOutil()
if (!pubkey) {
  console.log('Aucune clé publique dans tauri.conf.json : rien à signer.')
  process.exit(0)
}
if (!process.env.TAURI_SIGNING_PRIVATE_KEY && !process.env.TAURI_SIGNING_PRIVATE_KEY_PATH) {
  console.error('La clé de signature est absente. Voir docs/SORTIE.md, « Une seule fois : ta clé ».')
  process.exit(1)
}
const outil = join(import.meta.dirname, 'node_modules/@tauri-apps/cli/tauri.js')
for (const fichier of [setup, portable]) {
  const ordre = [outil, 'signer', 'sign', '--app-version', version, join(dossier, fichier)]
  const rendu = spawnSync(process.execPath, ordre, { stdio: ['ignore', 'ignore', 'inherit'] })
  if (rendu.status !== 0) {
    console.error(`${fichier} n'a pas pu être signé.`)
    process.exit(1)
  }
  console.log(`${fichier} : signé.`)
}
