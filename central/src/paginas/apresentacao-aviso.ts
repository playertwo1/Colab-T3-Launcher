// Ponte entre o nível dos contratos (`ok | atencao | erro | desconhecido`) e o `Aviso` da interface.
// `desconhecido` vira `info`: a faixa informa sem dizer que algo falhou.

import type { NivelItem } from '../lib/contratos-drive';
import type { NivelAviso } from '../components/Aviso';
import type { NivelAviso as NivelAvisoContrato } from '../lib/contratos-controle-vm';

export function nivelDoAviso(nivel: NivelItem): NivelAviso {
  return nivel === 'desconhecido' ? 'info' : nivel;
}

/** Converte nível de contrato (`ok | atencao | erro | desconhecido | andamento`) para o `Aviso`. */
export function nivelDaFaixa(nivel: NivelAvisoContrato): NivelAviso {
  return nivel === 'desconhecido' || nivel === 'andamento' ? 'info' : nivel;
}
