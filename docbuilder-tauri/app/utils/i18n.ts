import type { MessageKey } from '~/locales/it'
import { it } from '~/locales/it'

let messages: Record<string, string> = it

/** Cambia lingua (per ora esiste solo l'italiano). */
export function setLocale(m: Record<string, string>) {
  messages = m
}

/** Testo dell'interfaccia. I segnaposto `{nome}` vengono sostituiti con i valori in `params`. */
export function t(key: MessageKey, params?: Record<string, string | number>): string {
  const text = messages[key] ?? it[key]
  return params ? text.replace(/\{(\w+)\}/g, (_, k: string) => String(params[k] ?? `{${k}}`)) : text
}
