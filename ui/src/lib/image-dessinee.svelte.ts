import { imageParDefaut } from './image-par-defaut'

export class ImageDessinee {
  private url = $state.raw<string | null>(null)
  private enCours: Promise<void> = Promise.resolve()
  sans = $state(false)

  constructor(titre: () => string | null) {
    $effect(() => {
      const voulu = titre()
      let actuel = true
      this.enCours = (async () => {
        const url = voulu === null ? null : await imageParDefaut(voulu)
        if (actuel) this.url = url
      })()
      return () => (actuel = false)
    })
  }

  montree = $derived(this.sans ? null : this.url)
  async choisie(): Promise<string | null> {
    await this.enCours
    return this.montree
  }
}
