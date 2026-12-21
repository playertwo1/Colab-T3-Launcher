//! Tipos compartilhados pelos comandos de Drive e de VM: erro tipado, nível de apresentação
//! (`EstadoItem` do WPF) e aviso exibido na página.
//!
//! A interface recebe `codigo` para decidir o que mostrar e `mensagem` para exibir. Detalhes
//! de E/S (caminhos, erros do sistema) não vão para a tela.

use serde::Serialize;

/// Motivo de uma falha de comando. Cada variante tem uma mensagem fixa ou derivada do WPF.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum CodigoErro {
    /// Não há pasta Meu Drive salva nos ajustes.
    RaizNaoConfigurada,
    /// Outra operação do Drive já está em andamento.
    OperacaoEmAndamento,
    /// A pasta escolhida ou o caminho não passou na validação.
    PastaInvalida,
    /// A pasta existe na configuração mas não está disponível agora.
    PastaIndisponivel,
    /// O destino pedido não pôde ser resolvido dentro da raiz.
    DestinoInvalido,
    /// Notebook com URL ou ID inválido.
    UrlInvalida,
    /// O painel só abre com sinal recente e endereço HTTPS da rede Tailscale.
    PainelIndisponivel,
    /// Não há sonda emitida nesta sessão para verificar.
    SondaAusente,
    /// A operação foi cancelada porque a janela está sendo fechada.
    Cancelado,
    /// Falha inesperada de E/S ou de execução.
    Falha,
    /// Os arquivos do launcher não foram encontrados nos recursos do aplicativo.
    LauncherAusente,
    /// Índice de perfil fora do catálogo (1 a 7).
    PerfilInvalido,
    /// Já existe uma operação de VM em andamento; só uma por vez.
    OperacaoVmEmAndamento,
    /// A ação consome unidades ou exige que a pessoa confirme antes.
    ConfirmacaoNecessaria,
    /// A troca de VM não pode seguir (sem troca pendente, pendente demais, falha ao gravar).
    TrocaInvalida,
}

/// Erro devolvido pelo comando. Serializado como `{ codigo, mensagem }`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ErroComando {
    pub codigo: CodigoErro,
    pub mensagem: String,
}

impl ErroComando {
    pub fn new(codigo: CodigoErro, mensagem: impl Into<String>) -> Self {
        Self {
            codigo,
            mensagem: mensagem.into(),
        }
    }

    pub fn cancelado() -> Self {
        Self::new(CodigoErro::Cancelado, "Operação cancelada.")
    }

    pub fn falha(mensagem: impl Into<String>) -> Self {
        Self::new(CodigoErro::Falha, mensagem)
    }
}

/// Nível de apresentação: mesmos quatro estados do `EstadoItem` do WPF.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum NivelItem {
    Ok,
    Atencao,
    Erro,
    Desconhecido,
    /// Operação em curso (`EstadoItem.Andamento` do WPF).
    Andamento,
}

/// Aviso da página: texto e nível, como o `AvisoPagina` do WPF.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AvisoDto {
    pub nivel: NivelItem,
    pub texto: String,
}

impl AvisoDto {
    pub fn new(nivel: NivelItem, texto: impl Into<String>) -> Self {
        Self {
            nivel,
            texto: texto.into(),
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn erro_serializa_codigo_e_mensagem_em_camel_case() {
        let erro = ErroComando::new(CodigoErro::RaizNaoConfigurada, "Configure a pasta.");

        let json = serde_json::to_value(&erro).unwrap();

        assert_eq!(json["codigo"], "raizNaoConfigurada");
        assert_eq!(json["mensagem"], "Configure a pasta.");
        assert_eq!(json.as_object().unwrap().len(), 2);
    }

    #[test]
    fn aviso_e_nivel_serializam_como_a_interface_espera() {
        let aviso = AvisoDto::new(NivelItem::Atencao, "Sem sinal recente.");

        let json = serde_json::to_value(&aviso).unwrap();

        assert_eq!(json["nivel"], "atencao");
        assert_eq!(json["texto"], "Sem sinal recente.");
    }

    #[test]
    fn cancelamento_tem_codigo_proprio() {
        assert_eq!(ErroComando::cancelado().codigo, CodigoErro::Cancelado);
    }
}
