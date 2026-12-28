import { crc32, deflateRawSync } from 'node:zlib'

const DATE = (46 << 9) | (1 << 5) | 1
const UTF8 = 1 << 11

function champs(...valeurs) {
  const tampon = Buffer.alloc(valeurs.reduce((n, [taille]) => n + taille, 0))
  let place = 0
  for (const [taille, valeur] of valeurs) {
    tampon.writeUIntLE(valeur, place, taille)
    place += taille
  }
  return tampon
}

export function emballer(fichiers) {
  const corps = []
  const index = []
  let place = 0
  for (const [nom, octets] of fichiers) {
    const chemin = Buffer.from(nom)
    const serre = deflateRawSync(octets, { level: 9 })
    const communs = [
      [2, 20],
      [2, UTF8],
      [2, 8],
      [2, 0],
      [2, DATE],
      [4, crc32(octets)],
      [4, serre.length],
      [4, octets.length],
      [2, chemin.length],
      [2, 0],
    ]
    const tete = Buffer.concat([champs([4, 0x04034b50], ...communs), chemin, serre])
    const fin = [
      [2, 0],
      [2, 0],
      [2, 0],
      [4, 0],
      [4, place],
    ]
    index.push(champs([4, 0x02014b50], [2, 20], ...communs, ...fin), chemin)
    corps.push(tete)
    place += tete.length
  }
  const table = Buffer.concat(index)
  const nombre = fichiers.length
  const bout = champs(
    [4, 0x06054b50],
    [2, 0],
    [2, 0],
    [2, nombre],
    [2, nombre],
    [4, table.length],
    [4, place],
    [2, 0],
  )
  return Buffer.concat([...corps, table, bout])
}
