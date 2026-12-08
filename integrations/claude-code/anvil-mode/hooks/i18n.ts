import type { Effort, Lang } from '../types'

export type Strings = {
  turnOn: string
  turnOff: string
  executorRole: string
  sessionModel: string
  levels: Record<Effort, string>
  failed: (reason: string) => string
  unavailable: string
  commandDescription: string
  notInitialized: string
  modeOn: string
  modeOff: string
  noChange: string
  safeCommandDescription: string
  safeOn: string
  safeOff: string
  repliesRole: string
  repliesNormal: string
  repliesBrief: string
  briefCommandDescription: string
  briefOn: string
  briefOff: string
}

export const STRINGS: Record<Lang, Strings> = {
  es: {
    turnOn: 'Activar orquestador',
    turnOff: 'Desactivar',
    executorRole: 'Ejecutor',
    sessionModel: 'El de la sesión',
    levels: { low: 'Bajo', medium: 'Medio', high: 'Alto', xhigh: 'Extra', max: 'Máx' },
    failed: reason => `Anvil: ${reason}`,
    unavailable: 'Anvil: el comando `anvil` no está disponible',
    commandDescription: 'Activa o desactiva el modo orquestador de Anvil',
    notInitialized: 'Anvil no está inicializado aquí. Ejecuta `anvil init` primero.',
    modeOn: 'Modo orquestador activado.',
    modeOff: 'Modo orquestador desactivado.',
    noChange: 'el cambio falló',
    safeCommandDescription: 'Activa o desactiva el modo seguro de Anvil',
    safeOn: 'Modo seguro activado: Anvil pregunta antes de comandos riesgosos.',
    safeOff: 'Modo seguro desactivado: Anvil trabaja sin preguntar.',
    repliesRole: 'Respuestas',
    repliesNormal: 'Normales',
    repliesBrief: 'Breves',
    briefCommandDescription: 'Activa o desactiva las respuestas breves de Anvil',
    briefOn: 'Respuestas breves activadas: el agente va directo a la respuesta.',
    briefOff: 'Respuestas breves desactivadas: el agente responde con su largo normal.',
  },
  en: {
    turnOn: 'Turn on orchestrator',
    turnOff: 'Turn off',
    executorRole: 'Executor',
    sessionModel: 'Session model',
    levels: { low: 'Low', medium: 'Medium', high: 'High', xhigh: 'Extra', max: 'Max' },
    failed: reason => `Anvil: ${reason}`,
    unavailable: 'Anvil: the `anvil` command is not available',
    commandDescription: 'Turn Anvil orchestrator mode on or off',
    notInitialized: 'Anvil is not initialized here. Run `anvil init` first.',
    modeOn: 'Orchestrator mode on.',
    modeOff: 'Orchestrator mode off.',
    noChange: 'the change failed',
    safeCommandDescription: 'Turn Anvil safe mode on or off',
    safeOn: 'Safe mode on: Anvil asks before risky commands.',
    safeOff: 'Safe mode off: Anvil works without asking.',
    repliesRole: 'Replies',
    repliesNormal: 'Normal',
    repliesBrief: 'Brief',
    briefCommandDescription: 'Turn Anvil brief replies on or off',
    briefOn: 'Brief replies on: the agent gets straight to the answer.',
    briefOff: 'Brief replies off: the agent replies at its normal length.',
  },
}

const capitalize = (value: string) => value.charAt(0).toUpperCase() + value.slice(1)

/** The catalog's name when it has one; aliases are capitalized, other ids shown as they are. */
export function modelName(model: string, t: Strings, known?: string): string {
  if (model === 'inherit') {
    return t.sessionModel
  }

  return known ?? (model.startsWith('claude-') ? model : capitalize(model))
}

export const effortName = (effort: Effort, t: Strings) => t.levels[effort] ?? effort
