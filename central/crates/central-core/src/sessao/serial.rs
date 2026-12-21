//! Formato de enum e data compartilhado com o WPF.
//!
//! Na escrita, enums vão como índice numérico (0 = primeira variante declarada no C#), exatamente
//! como o `System.Text.Json` grava um enum sem conversor (o caso do WPF). Na leitura, aceita
//! índice ou nome (`"OpenCode"`, `"EncerrandoSessao"`), para tolerar arquivos gerados à mão.
//! Ordem das variantes: `src/CentralColab.Core/Sessao/MaquinaTrocaVm.cs:7-19` e
//! `src/CentralColab.Core/Sessao/VinculoSessao.cs:8-18`.

use chrono::{DateTime, FixedOffset};
use serde::de::{self, Deserializer};
use serde::ser::{self, Serializer};
use serde::Deserialize;

use crate::drive::formatar_datetime_stj;
use crate::vm::ModalidadeVm;

/// Enum com nome estável e lista de variantes na ordem do C# (o índice é a posição na lista).
pub(crate) trait EnumSerial: Copy + PartialEq + 'static {
    const VARIANTES: &'static [Self];
    fn nome(self) -> &'static str;

    /// Índice da variante na ordem declarada no C#.
    fn indice(self) -> Option<u64> {
        Self::VARIANTES
            .iter()
            .position(|variante| *variante == self)
            .and_then(|posicao| u64::try_from(posicao).ok())
    }
}

impl EnumSerial for ModalidadeVm {
    const VARIANTES: &'static [Self] = &[ModalidadeVm::OpenCode, ModalidadeVm::Midia];

    fn nome(self) -> &'static str {
        match self {
            ModalidadeVm::OpenCode => "OpenCode",
            ModalidadeVm::Midia => "Midia",
        }
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
pub(crate) enum NomeOuIndice {
    Nome(String),
    Indice(u64),
}

pub(crate) fn converter<T: EnumSerial, E: de::Error>(valor: NomeOuIndice) -> Result<T, E> {
    match valor {
        NomeOuIndice::Nome(nome) => T::VARIANTES
            .iter()
            .copied()
            .find(|variante| variante.nome() == nome.as_str())
            .ok_or_else(|| E::custom(format!("valor de enum desconhecido: '{nome}'"))),
        NomeOuIndice::Indice(indice) => usize::try_from(indice)
            .ok()
            .and_then(|i| T::VARIANTES.get(i).copied())
            .ok_or_else(|| E::custom(format!("índice de enum fora do intervalo: {indice}"))),
    }
}

/// Índice de escrita; variante fora da tabela não deveria existir, mas vira erro de serialização.
fn indice_de<T: EnumSerial, E: ser::Error>(valor: &T) -> Result<u64, E> {
    valor
        .indice()
        .ok_or_else(|| E::custom("variante de enum fora da tabela de índices"))
}

/// `#[serde(with = "serial::enumerado")]` para um enum obrigatório (gravado como índice).
pub(crate) mod enumerado {
    use super::*;

    pub(crate) fn serialize<T: EnumSerial, S: Serializer>(valor: &T, serializador: S) -> Result<S::Ok, S::Error> {
        serializador.serialize_u64(indice_de(valor)?)
    }

    pub(crate) fn deserialize<'de, T: EnumSerial, D: Deserializer<'de>>(desserializador: D) -> Result<T, D::Error> {
        converter(NomeOuIndice::deserialize(desserializador)?)
    }
}

/// `#[serde(with = "serial::enumerado_opcional")]` para `Option<enum>` (`null` vira `None`).
pub(crate) mod enumerado_opcional {
    use super::*;

    pub(crate) fn serialize<T: EnumSerial, S: Serializer>(valor: &Option<T>, serializador: S) -> Result<S::Ok, S::Error> {
        match valor {
            Some(variante) => serializador.serialize_u64(indice_de(variante)?),
            None => serializador.serialize_none(),
        }
    }

    pub(crate) fn deserialize<'de, T: EnumSerial, D: Deserializer<'de>>(
        desserializador: D,
    ) -> Result<Option<T>, D::Error> {
        Option::<NomeOuIndice>::deserialize(desserializador)?
            .map(|valor| converter::<T, D::Error>(valor))
            .transpose()
    }
}

/// `#[serde(with = "serial::enumerado_lista")]` para `Vec<enum>`.
pub(crate) mod enumerado_lista {
    use super::*;

    pub(crate) fn serialize<T: EnumSerial, S: Serializer>(valor: &[T], serializador: S) -> Result<S::Ok, S::Error> {
        let indices: Vec<u64> = valor
            .iter()
            .map(indice_de::<T, S::Error>)
            .collect::<Result<_, _>>()?;
        serializador.collect_seq(indices)
    }

    pub(crate) fn deserialize<'de, T: EnumSerial, D: Deserializer<'de>>(desserializador: D) -> Result<Vec<T>, D::Error> {
        Vec::<NomeOuIndice>::deserialize(desserializador)?
            .into_iter()
            .map(|valor| converter::<T, D::Error>(valor))
            .collect()
    }
}

/// `#[serde(serialize_with = "serial::datetime_fixo")]`: formato do `DateTimeOffset` do STJ.
pub(crate) fn datetime_fixo<S: Serializer>(valor: &DateTime<FixedOffset>, serializador: S) -> Result<S::Ok, S::Error> {
    serializador.serialize_str(&formatar_datetime_stj(valor))
}
