import { t } from './textes'
import type { Salon } from './types'

export const nomDuSalon = ({ id, nom }: Pick<Salon, 'id' | 'nom'>): string =>
  nom || t('discord.sans_nom', { n: Number(id) || 1 })
