export class ParContent<T> {
  private connus = new Map<string, T>()

  constructor(private creer: (id: string) => T) {}

  de(id: string): T {
    const connu = this.connus.get(id)
    if (connu !== undefined) return connu
    let neuf: T
    $effect.root(() => {
      neuf = this.creer(id)
    })
    this.connus.set(id, neuf!)
    return neuf!
  }
  oublier(id: string) {
    this.connus.delete(id)
  }
}
