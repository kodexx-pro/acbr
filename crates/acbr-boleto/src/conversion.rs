// SPDX-License-Identifier: LGPL-2.1-or-later
//! Port de ACBrBoletoConversao.pas: domínios e conversões usados na emissão/WS.
//! A tabela EBCDIC é completada diretamente da unit de referência durante este port.

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConversionError {
    InvalidValue { kind: &'static str, value: String },
    InvalidEbcdicBlock { block: String, position: usize },
}
impl fmt::Display for ConversionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidValue { kind, value } => write!(f, "valor inválido para {kind}: {value}"),
            Self::InvalidEbcdicBlock { block, position } => {
                write!(f, "bloco EBCDIC inválido na posição {position}: {block}")
            }
        }
    }
}
impl std::error::Error for ConversionError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RespostaEmissao {
    ClienteEmite,
    BancoEmite,
    BancoReemite,
    BancoNaoReemite,
    BancoPreEmite,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaracteristicaTitulo {
    Simples,
    Vinculada,
    Caucionada,
    Descontada,
    Vendor,
    Direta,
    SimplesRapidaComRegistro,
    CaucionadaRapidaComRegistro,
    DiretaEspecial,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pessoa {
    Fisica,
    Juridica,
    Outras,
    Nenhuma,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PessoaCedente {
    Fisica,
    Juridica,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutBoleto {
    Padrao,
    Carne,
    Fatura,
    PadraoEntrega,
    ReciboTopo,
    PadraoEntrega2,
    FaturaDetalhada,
    Termica80mm,
    PadraoPix,
    PrestacaoServicos,
    CarneA5,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AceiteTitulo {
    Sim,
    Nao,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TipoDiasInstrucao {
    Corridos,
    Uteis,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TipoImpressao {
    Carne,
    Normal,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum TipoDocumento {
    Tradicional = 1,
    Escritural = 2,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TipoCarteira {
    Simples,
    Registrada,
    Eletronica,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CarteiraEnvio {
    Cedente,
    Banco,
    BancoEmail,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodigoDesconto {
    SemDesconto,
    ValorFixo,
    Percentual,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodigoJuros {
    ValorDia,
    TaxaMensal,
    Isento,
    ValorMensal,
    TaxaDiaria,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodigoMulta {
    ValorFixo,
    Percentual,
    Isento,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodigoNegativacao {
    Nenhum,
    ProtestarCorridos,
    ProtestarUteis,
    NaoProtestar,
    Negativar,
    NaoNegativar,
    Cancelamento,
    NegativarUteis,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operacao {
    Incluir,
    Alterar,
    Baixar,
    Consultar,
    ConsultarDetalhe,
    PixCriar,
    PixCancelar,
    PixConsultar,
    Cancelar,
    Ticket,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TipoPagamento {
    AceitaQualquerValor,
    AceitaFaixaMinimoMaximo,
    NaoAceitaValorDivergente,
    SomenteValorMinimo,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SituacaoBoleto {
    Nenhuma,
    Aberto,
    Baixado,
    Cancelado,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoletoVencido {
    Nenhum,
    Nao,
    Sim,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetodoHttp {
    Post,
    Get,
    Patch,
    Put,
    Delete,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AmbienteWebService {
    Producao,
    Homologacao,
    Sandbox,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parametro {
    pub nome: String,
    pub valor: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EbcdicEntry {
    pub codigo: &'static str,
    pub valor: &'static str,
}

pub const FORMATO_DATA_PADRAO: &str = "ddmmyyyy";
pub const MIME_TYPE: &str = "text/xml";
pub const CONTENT_TYPE: &str = "text/xml; charset=utf-8";
pub const SOAP_VERSION: &str = "soapenv";

pub const EBCDIC_TABLE: [EbcdicEntry; 100] = [
    EbcdicEntry {
        codigo: "nnWWn",
        valor: "00",
    },
    EbcdicEntry {
        codigo: "NnwwN",
        valor: "01",
    },
    EbcdicEntry {
        codigo: "nNwwN",
        valor: "02",
    },
    EbcdicEntry {
        codigo: "NNwwn",
        valor: "03",
    },
    EbcdicEntry {
        codigo: "nnWwN",
        valor: "04",
    },
    EbcdicEntry {
        codigo: "NnWwn",
        valor: "05",
    },
    EbcdicEntry {
        codigo: "nNWwn",
        valor: "06",
    },
    EbcdicEntry {
        codigo: "nnwWN",
        valor: "07",
    },
    EbcdicEntry {
        codigo: "NnwWn",
        valor: "08",
    },
    EbcdicEntry {
        codigo: "nNwWn",
        valor: "09",
    },
    EbcdicEntry {
        codigo: "wnNNw",
        valor: "10",
    },
    EbcdicEntry {
        codigo: "WnnnW",
        valor: "11",
    },
    EbcdicEntry {
        codigo: "wNnnW",
        valor: "12",
    },
    EbcdicEntry {
        codigo: "WNnnw",
        valor: "13",
    },
    EbcdicEntry {
        codigo: "wnNnW",
        valor: "14",
    },
    EbcdicEntry {
        codigo: "WnNnw",
        valor: "15",
    },
    EbcdicEntry {
        codigo: "wNNnw",
        valor: "16",
    },
    EbcdicEntry {
        codigo: "wnnNW",
        valor: "17",
    },
    EbcdicEntry {
        codigo: "WnnNw",
        valor: "18",
    },
    EbcdicEntry {
        codigo: "wNnNw",
        valor: "19",
    },
    EbcdicEntry {
        codigo: "nwNNw",
        valor: "20",
    },
    EbcdicEntry {
        codigo: "NwnnW",
        valor: "21",
    },
    EbcdicEntry {
        codigo: "nWnnW",
        valor: "22",
    },
    EbcdicEntry {
        codigo: "NWnnw",
        valor: "23",
    },
    EbcdicEntry {
        codigo: "nwNnW",
        valor: "24",
    },
    EbcdicEntry {
        codigo: "NwNnw",
        valor: "25",
    },
    EbcdicEntry {
        codigo: "nWNnw",
        valor: "26",
    },
    EbcdicEntry {
        codigo: "nwnNW",
        valor: "27",
    },
    EbcdicEntry {
        codigo: "NwnNw",
        valor: "28",
    },
    EbcdicEntry {
        codigo: "nWnNw",
        valor: "29",
    },
    EbcdicEntry {
        codigo: "wwNNn",
        valor: "30",
    },
    EbcdicEntry {
        codigo: "WwnnN",
        valor: "31",
    },
    EbcdicEntry {
        codigo: "wWnnN",
        valor: "32",
    },
    EbcdicEntry {
        codigo: "WWnnn",
        valor: "33",
    },
    EbcdicEntry {
        codigo: "wwNnN",
        valor: "34",
    },
    EbcdicEntry {
        codigo: "WwNnn",
        valor: "35",
    },
    EbcdicEntry {
        codigo: "wWNnn",
        valor: "36",
    },
    EbcdicEntry {
        codigo: "wwnNN",
        valor: "37",
    },
    EbcdicEntry {
        codigo: "WwnNn",
        valor: "38",
    },
    EbcdicEntry {
        codigo: "wWnNn",
        valor: "39",
    },
    EbcdicEntry {
        codigo: "nnWNw",
        valor: "40",
    },
    EbcdicEntry {
        codigo: "NnwnW",
        valor: "41",
    },
    EbcdicEntry {
        codigo: "nNwnW",
        valor: "42",
    },
    EbcdicEntry {
        codigo: "NNwnw",
        valor: "43",
    },
    EbcdicEntry {
        codigo: "nnWnW",
        valor: "44",
    },
    EbcdicEntry {
        codigo: "NnWnw",
        valor: "45",
    },
    EbcdicEntry {
        codigo: "nNWnw",
        valor: "46",
    },
    EbcdicEntry {
        codigo: "nnwNW",
        valor: "47",
    },
    EbcdicEntry {
        codigo: "NnwNw",
        valor: "48",
    },
    EbcdicEntry {
        codigo: "nNwNw",
        valor: "49",
    },
    EbcdicEntry {
        codigo: "wnWNn",
        valor: "50",
    },
    EbcdicEntry {
        codigo: "WnwnN",
        valor: "51",
    },
    EbcdicEntry {
        codigo: "wNwnN",
        valor: "52",
    },
    EbcdicEntry {
        codigo: "WNwnn",
        valor: "53",
    },
    EbcdicEntry {
        codigo: "wnWnN",
        valor: "54",
    },
    EbcdicEntry {
        codigo: "WnWnn",
        valor: "55",
    },
    EbcdicEntry {
        codigo: "wNWnn",
        valor: "56",
    },
    EbcdicEntry {
        codigo: "wnwNN",
        valor: "57",
    },
    EbcdicEntry {
        codigo: "WnwNn",
        valor: "58",
    },
    EbcdicEntry {
        codigo: "wNwNn",
        valor: "59",
    },
    EbcdicEntry {
        codigo: "nwWNn",
        valor: "60",
    },
    EbcdicEntry {
        codigo: "NwwnN",
        valor: "61",
    },
    EbcdicEntry {
        codigo: "nWwnN",
        valor: "62",
    },
    EbcdicEntry {
        codigo: "NWwnn",
        valor: "63",
    },
    EbcdicEntry {
        codigo: "nwWnN",
        valor: "64",
    },
    EbcdicEntry {
        codigo: "NwWnn",
        valor: "65",
    },
    EbcdicEntry {
        codigo: "nWWnn",
        valor: "66",
    },
    EbcdicEntry {
        codigo: "nwwNN",
        valor: "67",
    },
    EbcdicEntry {
        codigo: "NwwNn",
        valor: "68",
    },
    EbcdicEntry {
        codigo: "nWwNn",
        valor: "69",
    },
    EbcdicEntry {
        codigo: "nnNWw",
        valor: "70",
    },
    EbcdicEntry {
        codigo: "NnnwW",
        valor: "71",
    },
    EbcdicEntry {
        codigo: "nNnwW",
        valor: "72",
    },
    EbcdicEntry {
        codigo: "NNnww",
        valor: "73",
    },
    EbcdicEntry {
        codigo: "nnNwW",
        valor: "74",
    },
    EbcdicEntry {
        codigo: "NnNww",
        valor: "75",
    },
    EbcdicEntry {
        codigo: "nNNww",
        valor: "76",
    },
    EbcdicEntry {
        codigo: "nnnWW",
        valor: "77",
    },
    EbcdicEntry {
        codigo: "NnnWw",
        valor: "78",
    },
    EbcdicEntry {
        codigo: "nNnWw",
        valor: "79",
    },
    EbcdicEntry {
        codigo: "wnNWn",
        valor: "80",
    },
    EbcdicEntry {
        codigo: "WnnwN",
        valor: "81",
    },
    EbcdicEntry {
        codigo: "wNnwN",
        valor: "82",
    },
    EbcdicEntry {
        codigo: "WNnwn",
        valor: "83",
    },
    EbcdicEntry {
        codigo: "wnNwN",
        valor: "84",
    },
    EbcdicEntry {
        codigo: "WnNwn",
        valor: "85",
    },
    EbcdicEntry {
        codigo: "wNNwn",
        valor: "86",
    },
    EbcdicEntry {
        codigo: "wnnWN",
        valor: "87",
    },
    EbcdicEntry {
        codigo: "WnnWn",
        valor: "88",
    },
    EbcdicEntry {
        codigo: "wNnWn",
        valor: "89",
    },
    EbcdicEntry {
        codigo: "nwNWn",
        valor: "90",
    },
    EbcdicEntry {
        codigo: "NwnwN",
        valor: "91",
    },
    EbcdicEntry {
        codigo: "nWnwN",
        valor: "92",
    },
    EbcdicEntry {
        codigo: "NWnwn",
        valor: "93",
    },
    EbcdicEntry {
        codigo: "nwNwN",
        valor: "94",
    },
    EbcdicEntry {
        codigo: "NwNwn",
        valor: "95",
    },
    EbcdicEntry {
        codigo: "nWNwn",
        valor: "96",
    },
    EbcdicEntry {
        codigo: "nwnWN",
        valor: "97",
    },
    EbcdicEntry {
        codigo: "NwnWn",
        valor: "98",
    },
    EbcdicEntry {
        codigo: "nWnWn",
        valor: "99",
    },
];

fn from_wire<T: Copy>(
    kind: &'static str,
    value: &str,
    pairs: &[(&str, T)],
) -> Result<T, ConversionError> {
    pairs
        .iter()
        .find(|(wire, _)| wire.eq_ignore_ascii_case(value))
        .map(|(_, item)| *item)
        .ok_or_else(|| ConversionError::InvalidValue {
            kind,
            value: value.to_owned(),
        })
}
fn to_wire<T: Copy + PartialEq>(value: T, pairs: &[(&'static str, T)]) -> &'static str {
    pairs
        .iter()
        .find(|(_, item)| *item == value)
        .map(|(wire, _)| *wire)
        .unwrap_or("")
}

const OPERACOES: [(&str, Operacao); 10] = [
    ("INCLUI_BOLETO", Operacao::Incluir),
    ("ALTERA_BOLETO", Operacao::Alterar),
    ("BAIXA_BOLETO", Operacao::Baixar),
    ("CONSULTA_BOLETO", Operacao::Consultar),
    ("GERA_TICKET", Operacao::Ticket),
    ("CONSULTA_BOLETO_DETALHE", Operacao::ConsultarDetalhe),
    ("PIX_CRIAR", Operacao::PixCriar),
    ("PIX_CANCELAR", Operacao::PixCancelar),
    ("PIX_CONSULTAR", Operacao::PixConsultar),
    ("CANCELAR_BOLETO", Operacao::Cancelar),
];
const JUROS: [(&str, CodigoJuros); 5] = [
    ("VALOR_POR_DIA", CodigoJuros::ValorDia),
    ("TAXA_MENSAL", CodigoJuros::TaxaMensal),
    ("ISENTO", CodigoJuros::Isento),
    ("VALOR_MENSAL", CodigoJuros::ValorMensal),
    ("TAXA_DIARIA", CodigoJuros::TaxaDiaria),
];
const NEGATIVACAO: [(&str, CodigoNegativacao); 8] = [
    ("NENHUM", CodigoNegativacao::Nenhum),
    ("PROTESTAR", CodigoNegativacao::ProtestarCorridos),
    ("PROTESTAR_UTEIS", CodigoNegativacao::ProtestarUteis),
    ("DEVOLVER", CodigoNegativacao::NaoProtestar),
    ("NEGATIVAR", CodigoNegativacao::Negativar),
    ("NAO_NEGATIVAR", CodigoNegativacao::NaoNegativar),
    ("CANCELAMENTO", CodigoNegativacao::Cancelamento),
    ("NEGATIVAR_UTEIS", CodigoNegativacao::NegativarUteis),
];
const PAGAMENTO: [(&str, TipoPagamento); 4] = [
    ("ACEITA_QUALQUER_VALOR", TipoPagamento::AceitaQualquerValor),
    (
        "ACEITA_VALORES_ENTRE_MINIMO_MAXIMO",
        TipoPagamento::AceitaFaixaMinimoMaximo,
    ),
    (
        "NAO_ACEITA_VALOR_DIVERGENTE",
        TipoPagamento::NaoAceitaValorDivergente,
    ),
    ("SOMENTE_VALOR_MINIMO", TipoPagamento::SomenteValorMinimo),
];
const ACEITE: [(&str, AceiteTitulo); 2] = [("S", AceiteTitulo::Sim), ("N", AceiteTitulo::Nao)];
const METODOS_HTTP: [(&str, MetodoHttp); 5] = [
    ("POST", MetodoHttp::Post),
    ("GET", MetodoHttp::Get),
    ("PATCH", MetodoHttp::Patch),
    ("PUT", MetodoHttp::Put),
    ("DELETE", MetodoHttp::Delete),
];

pub fn str_to_tipo_operacao(s: &str) -> Result<Operacao, ConversionError> {
    from_wire("operação", s, &OPERACOES)
}
pub fn tipo_operacao_to_str(value: Operacao) -> &'static str {
    to_wire(value, &OPERACOES)
}
pub fn str_to_tipo_juros(s: &str) -> Result<CodigoJuros, ConversionError> {
    from_wire("juros", s, &JUROS)
}
pub fn tipo_juros_to_str(value: CodigoJuros) -> &'static str {
    to_wire(value, &JUROS)
}
pub fn str_to_tipo_negativacao(s: &str) -> Result<CodigoNegativacao, ConversionError> {
    from_wire("negativação", s, &NEGATIVACAO)
}
pub fn tipo_negativacao_to_str(value: CodigoNegativacao) -> &'static str {
    to_wire(value, &NEGATIVACAO)
}
pub fn str_to_tipo_pagamento(s: &str) -> Result<TipoPagamento, ConversionError> {
    from_wire("tipo de pagamento", s, &PAGAMENTO)
}
pub fn tipo_pagamento_to_str(value: TipoPagamento) -> &'static str {
    to_wire(value, &PAGAMENTO)
}
pub fn str_to_aceite(s: &str) -> Result<AceiteTitulo, ConversionError> {
    from_wire("aceite", s, &ACEITE)
}
pub fn aceite_to_str(value: AceiteTitulo) -> &'static str {
    to_wire(value, &ACEITE)
}
pub fn str_to_metodo_http(s: &str) -> Result<MetodoHttp, ConversionError> {
    from_wire("método HTTP", s, &METODOS_HTTP)
}
pub fn metodo_http_to_str(value: MetodoHttp) -> &'static str {
    to_wire(value, &METODOS_HTTP)
}
pub fn ambiente_boleto_ws_to_str(value: AmbienteWebService) -> &'static str {
    match value {
        AmbienteWebService::Producao => "Produção",
        AmbienteWebService::Homologacao => "Homologação",
        AmbienteWebService::Sandbox => "SandBox",
    }
}

/// Traduz pares de cinco caracteres do interleaved 2 of 5 usado pelo retorno EBCDIC do ACBr.
/// Mantém o comportamento Pascal: remove todos os sinais < e >, ignora um bloco final incompleto,
/// e informa erro para o primeiro bloco completo desconhecido (posição iniciada em 1).
pub fn converter_ebcdic_para_codigo_barras(input: &str) -> Result<String, ConversionError> {
    let cleaned = input.replace('<', "").replace('>', "");
    let chars: Vec<char> = cleaned.chars().collect();
    let blocks = chars.len() / 5;
    let mut output = String::with_capacity(blocks * 2);
    for index in 0..blocks {
        let block: String = chars[index * 5..index * 5 + 5].iter().collect();
        match EBCDIC_TABLE.iter().find(|entry| entry.codigo == block) {
            Some(entry) => output.push_str(entry.valor),
            None => {
                return Err(ConversionError::InvalidEbcdicBlock {
                    block,
                    position: index + 1,
                })
            }
        }
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enum_conversions_roundtrip_and_ignore_ascii_case() {
        for (wire, value) in OPERACOES {
            assert_eq!(from_wire("operação", wire, &OPERACOES), Ok(value));
            assert_eq!(to_wire(value, &OPERACOES), wire);
        }
        for (wire, value) in JUROS {
            assert_eq!(from_wire("juros", wire, &JUROS), Ok(value));
            assert_eq!(to_wire(value, &JUROS), wire);
        }
        for (wire, value) in NEGATIVACAO {
            assert_eq!(from_wire("negativação", wire, &NEGATIVACAO), Ok(value));
            assert_eq!(to_wire(value, &NEGATIVACAO), wire);
        }
        for (wire, value) in PAGAMENTO {
            assert_eq!(from_wire("pagamento", wire, &PAGAMENTO), Ok(value));
            assert_eq!(to_wire(value, &PAGAMENTO), wire);
        }
        for (wire, value) in ACEITE {
            assert_eq!(from_wire("aceite", wire, &ACEITE), Ok(value));
            assert_eq!(to_wire(value, &ACEITE), wire);
        }
        for (wire, value) in METODOS_HTTP {
            assert_eq!(from_wire("HTTP", wire, &METODOS_HTTP), Ok(value));
            assert_eq!(to_wire(value, &METODOS_HTTP), wire);
        }
        assert_eq!(str_to_tipo_operacao("gera_ticket"), Ok(Operacao::Ticket));
        assert_eq!(
            tipo_operacao_to_str(Operacao::ConsultarDetalhe),
            "CONSULTA_BOLETO_DETALHE"
        );
        assert_eq!(
            str_to_tipo_juros("taxa_diaria"),
            Ok(CodigoJuros::TaxaDiaria)
        );
        assert_eq!(
            str_to_tipo_negativacao("devolver"),
            Ok(CodigoNegativacao::NaoProtestar)
        );
        assert_eq!(
            str_to_tipo_pagamento("SOMENTE_VALOR_MINIMO"),
            Ok(TipoPagamento::SomenteValorMinimo)
        );
        assert_eq!(str_to_aceite("n"), Ok(AceiteTitulo::Nao));
        assert_eq!(str_to_metodo_http("patch"), Ok(MetodoHttp::Patch));
        assert_eq!(metodo_http_to_str(MetodoHttp::Delete), "DELETE");
        assert!(str_to_aceite("sim").is_err());
    }

    #[test]
    fn ambiente_retorna_rotulos_delphi() {
        assert_eq!(
            ambiente_boleto_ws_to_str(AmbienteWebService::Producao),
            "Produção"
        );
        assert_eq!(
            ambiente_boleto_ws_to_str(AmbienteWebService::Sandbox),
            "SandBox"
        );
    }

    #[test]
    fn tabela_ebcdic_completa_reproduz_todos_os_100_codigos() {
        let encoded = EBCDIC_TABLE
            .iter()
            .map(|entry| entry.codigo)
            .collect::<String>();
        let expected = (0..100)
            .map(|value| format!("{value:02}"))
            .collect::<String>();
        assert_eq!(
            converter_ebcdic_para_codigo_barras(&encoded).unwrap(),
            expected
        );
        assert_eq!(
            EBCDIC_TABLE
                .iter()
                .map(|entry| entry.codigo)
                .collect::<std::collections::HashSet<_>>()
                .len(),
            100
        );
    }

    #[test]
    fn converte_blocos_ebcdic_e_remove_delimitadores() {
        let first = EBCDIC_TABLE[0].codigo;
        let second = EBCDIC_TABLE[1].codigo;
        assert_eq!(
            converter_ebcdic_para_codigo_barras(&format!("<{first}{second}>")).unwrap(),
            "0001"
        );
        assert_eq!(
            converter_ebcdic_para_codigo_barras(&format!("{first}x")).unwrap(),
            "00"
        );
        assert!(matches!(
            converter_ebcdic_para_codigo_barras("xxxxx"),
            Err(ConversionError::InvalidEbcdicBlock { position: 1, .. })
        ));
    }
}
