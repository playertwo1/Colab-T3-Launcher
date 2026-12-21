// Ponte entre o nível dos contratos (`ok | atencao | erro | desconhecido`) e o `Aviso` da interface.
// `desconhecido` vira `info`: a faixa informa sem dizer que algo falhou.

import type { NivelItem } from '../lib/contratos-drive';
import type { NivelAviso } from '../components/Aviso';

export function nivelDoAviso(nivel: NivelItem): NivelAviso {
  return nivel === 'desconhecido' ? 'info' : nivel;
}
