// SPDX-License-Identifier: LGPL-2.1-or-later
use super::{
    BoletoError, Cnab400TitleRecords, CnabFileBuilder, CnabRecordWidth, Date, FixedWidthRecord,
};

fn digits(value: &str) -> Result<String, BoletoError> {
    if value.bytes().all(|b| b.is_ascii_digit()) {
        Ok(value.to_owned())
    } else {
        Err(BoletoError::InvalidRecordField)
    }
}

fn text(value: &str) -> Result<String, BoletoError> {
    if value.is_ascii() {
        Ok(value.to_uppercase())
    } else {
        Err(BoletoError::InvalidRecordField)
    }
}

fn date(value: Option<Date>) -> String {
    value.map_or_else(
        || "000000".into(),
        |d| format!("{:02}{:02}{:02}", d.day, d.month, d.year.rem_euclid(100)),
    )
}

fn money(value: f64, width: usize) -> Result<String, BoletoError> {
    if !value.is_finite() || value < 0.0 {
        return Err(BoletoError::InvalidRecordField);
    }
    let cents = (value * 100.0).round();
    if cents > 10_f64.powi(width as i32) - 1.0 {
        return Err(BoletoError::InvalidRecordField);
    }
    Ok(format!("{:0width$}", cents as u64, width = width))
}

fn put(
    record: &mut FixedWidthRecord,
    start: usize,
    width: usize,
    value: &str,
    right: bool,
    pad: char,
) -> Result<(), BoletoError> {
    record.set(start, width, value, right, pad)
}

/// Detalhe Tipo 1 CNAB 400 do Sicoob com regras de título já resolvidas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SicoobCnab400Titulo {
    pub tipo_beneficiario: String,
    pub documento_beneficiario: String,
    pub agencia: String,
    pub agencia_dv: String,
    pub conta: String,
    pub conta_dv: String,
    pub seu_numero: String,
    pub nosso_numero_com_dv: String,
    pub parcela: u8,
    pub tipo_emissao: String,
    pub modalidade: String,
    pub ocorrencia: String,
    pub numero_documento: String,
    pub vencimento: Date,
    pub valor_centavos: String,
    pub agencia_cobradora_dv: String,
    pub especie: String,
    pub aceite: String,
    pub data_documento: Date,
    pub instrucao1: String,
    pub instrucao2: String,
    /// Campo numérico de seis posições já escalado como determina a unit ACBr.
    pub juros_mensal_escalado: String,
    pub multa_percentual_escalada: String,
    pub distribuicao: String,
    pub data_desconto: Option<Date>,
    pub desconto_centavos: String,
    pub tipo_sacado: String,
    pub documento_sacado: String,
    pub nome_sacado: String,
    pub endereco_sacado: String,
    pub bairro_sacado: String,
    pub cep_sacado: String,
    pub cidade_sacado: String,
    pub uf_sacado: String,
    pub mensagem: String,
    pub dias_protesto: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SicoobCnab400Header {
    pub agencia: String,
    pub agencia_dv: String,
    pub codigo_cedente: String,
    pub nome_beneficiario: String,
    pub data_geracao: Date,
    pub numero_remessa: u32,
}
impl SicoobCnab400Header {
    pub fn record(&self) -> Result<String, BoletoError> {
        let mut r = FixedWidthRecord::new(400);
        put(&mut r, 1, 1, "0", false, ' ')?;
        put(&mut r, 2, 1, "1", false, ' ')?;
        put(&mut r, 3, 7, "REMESSA", false, ' ')?;
        put(&mut r, 10, 2, "01", false, ' ')?;
        put(&mut r, 12, 8, "COBRANCA", false, ' ')?;
        put(&mut r, 27, 4, &digits(&self.agencia)?, true, '0')?;
        put(&mut r, 31, 1, &text(&self.agencia_dv)?, false, ' ')?;
        put(&mut r, 32, 9, &digits(&self.codigo_cedente)?, true, '0')?;
        put(&mut r, 47, 30, &text(&self.nome_beneficiario)?, false, ' ')?;
        put(&mut r, 77, 18, "756BANCOOBCED", false, ' ')?;
        put(&mut r, 95, 6, &date(Some(self.data_geracao)), false, ' ')?;
        put(
            &mut r,
            101,
            7,
            &format!("{:07}", self.numero_remessa),
            true,
            '0',
        )?;
        put(&mut r, 395, 6, "000001", true, '0')?;
        r.render(' ')
    }
}

pub struct SicoobCnab400Remittance;
impl SicoobCnab400Remittance {
    pub fn generate(
        header: &SicoobCnab400Header,
        titles: &[SicoobCnab400Titulo],
    ) -> Result<String, BoletoError> {
        let mut details = Vec::new();
        for title in titles {
            details.extend(title.cnab400_records(details.len() + 2)?);
        }
        let mut trailer = FixedWidthRecord::new(400);
        put(&mut trailer, 1, 1, "9", false, ' ')?;
        put(
            &mut trailer,
            395,
            6,
            &format!("{:06}", details.len() + 2),
            true,
            '0',
        )?;
        let mut file = CnabFileBuilder::new(CnabRecordWidth::Cnab400);
        file.set_header(&header.record()?)?;
        for record in details {
            file.push_detail(&record)?;
        }
        file.set_trailer(&trailer.render(' ')?)?;
        file.finish()
    }
}

impl SicoobCnab400Titulo {
    pub(crate) fn cnab400_records(
        &self,
        first_sequence: usize,
    ) -> Result<Vec<String>, BoletoError> {
        let mut r = FixedWidthRecord::new(400);
        let fields = [
            (1, 1, "1".to_owned(), false, ' '),
            (2, 2, digits(&self.tipo_beneficiario)?, false, ' '),
            (4, 14, digits(&self.documento_beneficiario)?, true, ' '),
            (18, 4, digits(&self.agencia)?, true, '0'),
            (22, 1, digits(&self.agencia_dv)?, true, '0'),
            (23, 8, digits(&self.conta)?, true, '0'),
            (31, 1, text(&self.conta_dv)?, false, ' '),
            (32, 6, "000000".into(), false, ' '),
            (38, 25, text(&self.seu_numero)?, false, ' '),
            (63, 12, digits(&self.nosso_numero_com_dv)?, true, '0'),
            (75, 2, format!("{:02}", self.parcela.max(1)), true, '0'),
            (77, 2, "00".into(), false, ' '),
            (86, 3, "000".into(), true, '0'),
            (89, 1, "0".into(), true, '0'),
            (90, 5, "00000".into(), true, '0'),
            (95, 1, "0".into(), true, '0'),
            (96, 6, "000000".into(), true, '0'),
            (106, 1, text(&self.tipo_emissao)?, false, ' '),
            (107, 2, digits(&self.modalidade)?, true, '0'),
            (109, 2, digits(&self.ocorrencia)?, false, ' '),
            (111, 10, text(&self.numero_documento)?, false, ' '),
            (121, 6, date(Some(self.vencimento)), false, ' '),
            (127, 13, digits(&self.valor_centavos)?, true, '0'),
            (140, 3, "756".into(), false, ' '),
            (143, 4, digits(&self.agencia)?, true, '0'),
            (147, 1, text(&self.agencia_cobradora_dv)?, false, ' '),
            (148, 2, text(&self.especie)?, false, ' '),
            (150, 1, text(&self.aceite)?, false, ' '),
            (151, 6, date(Some(self.data_documento)), false, ' '),
            (157, 2, digits(&self.instrucao1)?, true, '0'),
            (159, 2, digits(&self.instrucao2)?, true, '0'),
            (161, 6, digits(&self.juros_mensal_escalado)?, true, '0'),
            (167, 6, digits(&self.multa_percentual_escalada)?, true, '0'),
            (173, 1, text(&self.distribuicao)?, false, ' '),
            (174, 6, date(self.data_desconto), false, ' '),
            (180, 13, digits(&self.desconto_centavos)?, true, '0'),
            (193, 1, "9".into(), false, ' '),
            (194, 12, "000000000000".into(), false, ' '),
            (206, 13, "0000000000000".into(), false, ' '),
            (219, 2, digits(&self.tipo_sacado)?, false, ' '),
            (221, 14, digits(&self.documento_sacado)?, true, '0'),
            (235, 40, text(&self.nome_sacado)?, false, ' '),
            (275, 37, text(&self.endereco_sacado)?, false, ' '),
            (312, 15, text(&self.bairro_sacado)?, false, ' '),
            (327, 8, text(&self.cep_sacado)?, false, ' '),
            (335, 15, text(&self.cidade_sacado)?, false, ' '),
            (350, 2, text(&self.uf_sacado)?, false, ' '),
            (352, 40, text(&self.mensagem)?, false, ' '),
            (392, 2, digits(&self.dias_protesto)?, true, '0'),
            (395, 6, format!("{:06}", first_sequence), true, '0'),
        ];
        for (start, width, value, right, pad) in fields {
            put(&mut r, start, width, &value, right, pad)?;
        }
        Ok(vec![r.render(' ')?])
    }
}

/// Detalhe Tipo 1 CNAB 400 Sicredi para cobrança registrada, com códigos ACBr resolvidos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SicrediCnab400Titulo {
    pub tipo_impressao: String,
    pub tipo_boleto: String,
    pub hibrido: String,
    pub tipo_desconto: String,
    pub tipo_juros: String,
    pub tipo_multa: String,
    pub data_inicio_juros: String,
    pub data_inicio_multa: String,
    pub nosso_numero: String,
    pub data_instrucao: String,
    pub complemento_ocorrencia: String,
    pub postagem: String,
    pub numero_parcela: String,
    pub total_parcelas: String,
    pub desconto_antecipacao_centavos: String,
    pub multa_percentual: String,
    pub multa_centavos: String,
    pub ocorrencia: String,
    pub seu_numero: String,
    pub vencimento: Date,
    pub valor_centavos: String,
    pub especie: String,
    pub aceite: String,
    pub data_documento: Date,
    pub codigo_protesto: String,
    pub dias_protesto: String,
    pub juros_centavos: String,
    pub data_desconto: Option<Date>,
    pub desconto_centavos: String,
    pub codigo_negativacao: String,
    pub dias_negativacao: String,
    pub abatimento_centavos: String,
    pub tipo_sacado: String,
    pub documento_sacado: String,
    pub nome_sacado: String,
    pub endereco_sacado: String,
    pub cep_sacado: String,
    pub documento_avalista: String,
    pub nome_avalista: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SicrediCnab400Header {
    pub codigo_cedente: String,
    pub documento_beneficiario: String,
    pub data_geracao: Date,
    pub numero_remessa: u32,
}
impl SicrediCnab400Header {
    pub fn record(&self) -> Result<String, BoletoError> {
        let mut r = FixedWidthRecord::new(400);
        put(&mut r, 1, 1, "0", false, ' ')?;
        put(&mut r, 2, 1, "1", false, ' ')?;
        put(&mut r, 3, 7, "REMESSA", false, ' ')?;
        put(&mut r, 10, 2, "01", false, ' ')?;
        put(&mut r, 12, 15, "COBRANCA", false, ' ')?;
        put(&mut r, 27, 5, &digits(&self.codigo_cedente)?, true, '0')?;
        put(
            &mut r,
            32,
            14,
            &digits(&self.documento_beneficiario)?,
            true,
            '0',
        )?;
        put(&mut r, 77, 3, "748", false, ' ')?;
        put(&mut r, 80, 15, "SICREDI", false, ' ')?;
        put(
            &mut r,
            95,
            8,
            &format!(
                "{:04}{:02}{:02}",
                self.data_geracao.year, self.data_geracao.month, self.data_geracao.day
            ),
            false,
            ' ',
        )?;
        put(
            &mut r,
            111,
            7,
            &format!("{:07}", self.numero_remessa),
            true,
            '0',
        )?;
        put(&mut r, 391, 4, "2.00", false, ' ')?;
        put(&mut r, 395, 6, "000001", true, '0')?;
        r.render(' ')
    }
}

pub struct SicrediCnab400Remittance;
impl SicrediCnab400Remittance {
    pub fn generate(
        header: &SicrediCnab400Header,
        titles: &[SicrediCnab400Titulo],
    ) -> Result<String, BoletoError> {
        let mut details = Vec::new();
        for title in titles {
            details.extend(title.cnab400_records(details.len() + 2)?);
        }
        let mut trailer = FixedWidthRecord::new(400);
        put(&mut trailer, 1, 1, "9", false, ' ')?;
        put(&mut trailer, 2, 1, "1", false, ' ')?;
        put(&mut trailer, 3, 3, "748", false, ' ')?;
        put(
            &mut trailer,
            6,
            5,
            &digits(&header.codigo_cedente)?,
            true,
            '0',
        )?;
        put(
            &mut trailer,
            395,
            6,
            &format!("{:06}", details.len() + 2),
            true,
            '0',
        )?;
        let mut file = CnabFileBuilder::new(CnabRecordWidth::Cnab400);
        file.set_header(&header.record()?)?;
        for record in details {
            file.push_detail(&record)?;
        }
        file.set_trailer(&trailer.render(' ')?)?;
        file.finish()
    }
}
impl SicrediCnab400Titulo {
    pub(crate) fn cnab400_records(
        &self,
        first_sequence: usize,
    ) -> Result<Vec<String>, BoletoError> {
        let mut r = FixedWidthRecord::new(400);
        let fields = [
            (1, 1, "1".into(), false, ' '),
            (2, 1, "A".into(), false, ' '),
            (3, 1, "A".into(), false, ' '),
            (4, 1, text(&self.tipo_impressao)?, false, ' '),
            (6, 1, text(&self.hibrido)?, false, ' '),
            (17, 1, "A".into(), false, ' '),
            (18, 1, text(&self.tipo_desconto)?, false, ' '),
            (19, 1, text(&self.tipo_juros)?, false, ' '),
            (20, 1, text(&self.tipo_multa)?, false, ' '),
            (21, 8, digits(&self.data_inicio_juros)?, false, ' '),
            (29, 8, digits(&self.data_inicio_multa)?, false, ' '),
            (48, 9, digits(&self.nosso_numero)?, true, '0'),
            (63, 8, digits(&self.data_instrucao)?, false, ' '),
            (71, 1, text(&self.complemento_ocorrencia)?, false, ' '),
            (72, 1, text(&self.postagem)?, false, ' '),
            (74, 1, text(&self.tipo_boleto)?, false, ' '),
            (75, 2, digits(&self.numero_parcela)?, true, '0'),
            (77, 2, digits(&self.total_parcelas)?, true, '0'),
            (
                83,
                10,
                digits(&self.desconto_antecipacao_centavos)?,
                true,
                '0',
            ),
            (93, 4, digits(&self.multa_percentual)?, true, '0'),
            (97, 12, digits(&self.multa_centavos)?, true, '0'),
            (109, 2, digits(&self.ocorrencia)?, false, ' '),
            (111, 10, text(&self.seu_numero)?, false, ' '),
            (121, 6, date(Some(self.vencimento)), false, ' '),
            (127, 13, digits(&self.valor_centavos)?, true, '0'),
            (149, 1, text(&self.especie)?, false, ' '),
            (150, 1, text(&self.aceite)?, false, ' '),
            (151, 6, date(Some(self.data_documento)), false, ' '),
            (157, 2, digits(&self.codigo_protesto)?, false, ' '),
            (159, 2, digits(&self.dias_protesto)?, true, '0'),
            (161, 13, digits(&self.juros_centavos)?, true, '0'),
            (174, 6, date(self.data_desconto), false, ' '),
            (180, 13, digits(&self.desconto_centavos)?, true, '0'),
            (193, 2, digits(&self.codigo_negativacao)?, false, ' '),
            (195, 2, digits(&self.dias_negativacao)?, true, '0'),
            (197, 9, "000000000".into(), false, ' '),
            (206, 13, digits(&self.abatimento_centavos)?, true, '0'),
            (219, 1, text(&self.tipo_sacado)?, false, ' '),
            (220, 1, "0".into(), false, ' '),
            (221, 14, digits(&self.documento_sacado)?, true, '0'),
            (235, 40, text(&self.nome_sacado)?, false, ' '),
            (275, 40, text(&self.endereco_sacado)?, false, ' '),
            (315, 5, "00000".into(), false, ' '),
            (320, 6, "000000".into(), false, ' '),
            (327, 8, digits(&self.cep_sacado)?, false, ' '),
            (335, 5, "00000".into(), false, ' '),
            (340, 14, digits(&self.documento_avalista)?, true, '0'),
            (354, 41, text(&self.nome_avalista)?, false, ' '),
            (395, 6, format!("{:06}", first_sequence), true, '0'),
        ];
        for (s, w, v, right, pad) in fields {
            put(&mut r, s, w, &v, right, pad)?;
        }
        Ok(vec![r.render(' ')?])
    }
}

/// Header e parâmetros de arquivo Caixa CNAB 400.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaixaCnab400Header {
    pub agencia: String,
    /// Código já resolvido pela regra `DefineCodigoCedente` do ACBr.
    pub codigo_cedente: String,
    pub nome_beneficiario: String,
    pub data_geracao: Date,
    pub numero_remessa: u32,
    /// `007` quando a configuração do banco requer essa versão; senão, ausente.
    pub versao_layout: Option<String>,
}

impl CaixaCnab400Header {
    pub fn record(&self) -> Result<String, BoletoError> {
        let mut r = FixedWidthRecord::new(400);
        put(&mut r, 1, 1, "0", false, ' ')?;
        put(&mut r, 2, 1, "1", false, ' ')?;
        put(&mut r, 3, 7, "REMESSA", false, ' ')?;
        put(&mut r, 10, 2, "01", false, ' ')?;
        put(&mut r, 12, 15, "COBRANCA", false, ' ')?;
        let agency = digits(&self.agencia)?;
        let agency = if agency.len() > 4 {
            &agency[agency.len() - 4..]
        } else {
            &agency
        };
        put(&mut r, 27, 4, agency, true, '0')?;
        put(&mut r, 31, 7, &text(&self.codigo_cedente)?, false, ' ')?;
        put(&mut r, 47, 30, &text(&self.nome_beneficiario)?, false, ' ')?;
        put(&mut r, 77, 3, "104", false, ' ')?;
        put(&mut r, 80, 15, "C ECON FEDERAL", false, ' ')?;
        put(&mut r, 95, 6, &date(Some(self.data_geracao)), false, ' ')?;
        if let Some(version) = self.versao_layout.as_deref() {
            if version != "007" {
                return Err(BoletoError::InvalidRecordField);
            }
            put(&mut r, 101, 3, version, false, ' ')?;
        }
        put(
            &mut r,
            390,
            5,
            &format!("{:05}", self.numero_remessa),
            true,
            '0',
        )?;
        put(&mut r, 395, 6, "000001", true, '0')?;
        r.render(' ')
    }
}

/// Campos do detalhe Tipo 1 Caixa já resolvidos conforme a configuração/título ACBr.
#[derive(Debug, Clone, PartialEq)]
pub struct CaixaCnab400Titulo {
    pub tipo_beneficiario: String,
    pub documento_beneficiario: String,
    pub agencia: String,
    pub codigo_cedente: String,
    pub tipo_boleto: String,
    pub seu_numero: String,
    pub modalidade: String,
    /// Valor completo de `FormataNossoNumero`; o layout usa os caracteres 3 a 17.
    pub nosso_numero_formatado: String,
    pub codigo_juros: String,
    pub data_mora: Option<Date>,
    pub codigo_desconto: String,
    pub ocorrencia: String,
    pub numero_documento: String,
    pub vencimento: Date,
    pub valor: f64,
    pub especie: String,
    pub aceite: String,
    pub data_documento: Date,
    pub instrucao1: String,
    pub instrucao2: String,
    pub juros_diario: f64,
    pub data_desconto: Option<Date>,
    pub desconto: f64,
    pub iof: f64,
    pub abatimento: f64,
    pub tipo_sacado: String,
    pub documento_sacado: String,
    pub nome_sacado: String,
    pub endereco_sacado: String,
    pub bairro_sacado: String,
    pub cep_sacado: String,
    pub cidade_sacado: String,
    pub uf_sacado: String,
    pub data_multa: Option<Date>,
    pub multa: f64,
    pub nome_avalista: String,
    pub instrucao3: String,
    pub dias_protesto: String,
    pub mensagens: Vec<String>,
}

impl CaixaCnab400Titulo {
    pub(crate) fn cnab400_records(
        &self,
        first_sequence: usize,
    ) -> Result<Vec<String>, BoletoError> {
        let mut out = vec![self.detail(first_sequence)?];
        if !self.mensagens.is_empty() {
            out.push(self.message_record(first_sequence + 1)?);
        }
        Ok(out)
    }

    fn detail(&self, seq: usize) -> Result<String, BoletoError> {
        let mut r = FixedWidthRecord::new(400);
        let nn = digits(&self.nosso_numero_formatado)?;
        let nn_field = nn.get(2..17).ok_or(BoletoError::InvalidRecordField)?;
        let mut fields = vec![
            (1, 1, "1".into(), false, ' '),
            (2, 2, digits(&self.tipo_beneficiario)?, true, '0'),
            (4, 14, digits(&self.documento_beneficiario)?, true, '0'),
            (18, 4, digits(&self.agencia)?, true, '0'),
            (22, 6, digits(&self.codigo_cedente)?, true, '0'),
            (28, 2, digits(&self.tipo_boleto)?, false, ' '),
            (30, 2, "00".into(), false, ' '),
            (32, 25, text(&self.seu_numero)?, false, ' '),
            (57, 2, digits(&self.modalidade)?, false, '0'),
            (59, 15, nn_field.into(), true, '0'),
            (77, 1, digits(&self.codigo_juros)?, false, ' '),
            (78, 6, date(self.data_mora), false, ' '),
            (84, 1, digits(&self.codigo_desconto)?, false, ' '),
            (107, 2, "01".into(), false, ' '),
            (109, 2, digits(&self.ocorrencia)?, false, ' '),
            (111, 10, text(&self.numero_documento)?, false, ' '),
            (121, 6, date(Some(self.vencimento)), false, ' '),
            (127, 13, money(self.valor, 13)?, true, '0'),
            (140, 3, "104".into(), false, ' '),
            (143, 5, "00000".into(), false, ' '),
            (148, 2, digits(&self.especie)?, true, '0'),
            (150, 1, text(&self.aceite)?, false, ' '),
            (151, 6, date(Some(self.data_documento)), false, ' '),
            (157, 2, digits(&self.instrucao1)?, true, '0'),
            (159, 2, digits(&self.instrucao2)?, true, '0'),
            (161, 13, money(self.juros_diario, 13)?, true, '0'),
            (
                174,
                6,
                if self.desconto > 0.0 && self.data_desconto.is_none() {
                    "777777".into()
                } else {
                    date(self.data_desconto)
                },
                false,
                ' ',
            ),
            (180, 13, money(self.desconto, 13)?, true, '0'),
            (193, 13, money(self.iof, 13)?, true, '0'),
            (206, 13, money(self.abatimento, 13)?, true, '0'),
            (219, 2, digits(&self.tipo_sacado)?, false, ' '),
            (221, 14, digits(&self.documento_sacado)?, true, '0'),
            (235, 40, text(&self.nome_sacado)?, false, ' '),
            (275, 40, text(&self.endereco_sacado)?, false, ' '),
            (315, 12, text(&self.bairro_sacado)?, false, ' '),
            (327, 8, digits(&self.cep_sacado)?, true, '0'),
            (335, 15, text(&self.cidade_sacado)?, false, ' '),
            (350, 2, text(&self.uf_sacado)?, false, ' '),
            (352, 6, date(self.data_multa), false, ' '),
            (358, 10, money(self.multa, 10)?, true, '0'),
            (368, 22, text(&self.nome_avalista)?, false, ' '),
            (390, 2, digits(&self.instrucao3)?, true, '0'),
            (392, 2, digits(&self.dias_protesto)?, true, '0'),
            (394, 1, "1".into(), false, ' '),
            (395, 6, format!("{:06}", seq), true, '0'),
        ];
        for (start, width, value, right, pad) in fields.drain(..) {
            put(&mut r, start, width, &value, right, pad)?;
        }
        r.render(' ')
    }

    fn message_record(&self, seq: usize) -> Result<String, BoletoError> {
        let mut r = FixedWidthRecord::new(400);
        put(&mut r, 1, 1, "2", false, ' ')?;
        put(&mut r, 2, 2, &digits(&self.tipo_beneficiario)?, true, '0')?;
        put(
            &mut r,
            4,
            14,
            &digits(&self.documento_beneficiario)?,
            true,
            '0',
        )?;
        let agency = digits(&self.agencia)?;
        let agency = if agency.len() > 4 {
            &agency[agency.len() - 4..]
        } else {
            &agency
        };
        put(&mut r, 18, 4, agency, true, '0')?;
        put(&mut r, 22, 7, &digits(&self.codigo_cedente)?, false, ' ')?;
        put(&mut r, 57, 2, &digits(&self.modalidade)?, false, '0')?;
        let nn = digits(&self.nosso_numero_formatado)?;
        put(
            &mut r,
            59,
            15,
            nn.get(2..17).ok_or(BoletoError::InvalidRecordField)?,
            true,
            '0',
        )?;
        put(&mut r, 107, 2, "01", false, ' ')?;
        put(&mut r, 109, 2, &digits(&self.ocorrencia)?, false, ' ')?;
        put(&mut r, 140, 3, "104", false, ' ')?;
        for (index, message) in self.mensagens.iter().take(6).enumerate() {
            put(&mut r, 143 + index * 40, 40, &text(message)?, false, ' ')?;
        }
        put(&mut r, 395, 6, &format!("{:06}", seq), true, '0')?;
        r.render(' ')
    }
}

/// Montagem do arquivo Caixa completo: header, detalhes (+ mensagens) e trailer.
pub struct CaixaCnab400Remittance;
impl CaixaCnab400Remittance {
    pub fn generate(
        header: &CaixaCnab400Header,
        titles: &[CaixaCnab400Titulo],
    ) -> Result<String, BoletoError> {
        let header_record = header.record()?;
        let mut details = Vec::new();
        for title in titles {
            details.extend(title.generate_cnab400_records(details.len() + 2)?);
        }
        let mut trailer = FixedWidthRecord::new(400);
        put(&mut trailer, 1, 1, "9", false, ' ')?;
        put(
            &mut trailer,
            395,
            6,
            &format!("{:06}", details.len() + 2),
            true,
            '0',
        )?;
        let mut file = CnabFileBuilder::new(CnabRecordWidth::Cnab400);
        file.set_header(&header_record)?;
        for detail in details {
            file.push_detail(&detail)?;
        }
        file.set_trailer(&trailer.render(' ')?)?;
        file.finish()
    }
}

/// Header Santander CNAB 400 com os dados cadastrais já definidos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SantanderCnab400Header {
    pub codigo_transmissao: String,
    pub nome_beneficiario: String,
    pub codigo_banco: String,
    pub data_geracao: Date,
}
impl SantanderCnab400Header {
    pub fn record(&self) -> Result<String, BoletoError> {
        let mut r = FixedWidthRecord::new(400);
        put(&mut r, 1, 1, "0", false, ' ')?;
        put(&mut r, 2, 1, "1", false, ' ')?;
        put(&mut r, 3, 7, "REMESSA", false, ' ')?;
        put(&mut r, 10, 2, "01", false, ' ')?;
        put(&mut r, 12, 15, "COBRANCA", false, ' ')?;
        put(
            &mut r,
            27,
            20,
            &digits(&self.codigo_transmissao)?,
            true,
            '0',
        )?;
        put(&mut r, 47, 30, &text(&self.nome_beneficiario)?, false, ' ')?;
        put(&mut r, 77, 3, &digits(&self.codigo_banco)?, true, '0')?;
        put(&mut r, 80, 15, "SANTANDER", false, ' ')?;
        put(&mut r, 95, 6, &date(Some(self.data_geracao)), false, ' ')?;
        put(&mut r, 392, 3, "000", false, ' ')?;
        put(&mut r, 395, 6, "000001", true, '0')?;
        r.render(' ')
    }
}

/// Campos resolvidos para o detalhe Tipo 1 Santander CNAB 400.
#[derive(Debug, Clone, PartialEq)]
pub struct SantanderCnab400Titulo {
    pub tipo_beneficiario: String,
    pub documento_beneficiario: String,
    pub codigo_transmissao: String,
    pub seu_numero: String,
    pub nosso_numero_7: String,
    pub nosso_numero_dv: String,
    pub data_abatimento: Option<Date>,
    pub percentual_multa: f64,
    pub data_multa: Option<Date>,
    pub carteira: String,
    pub ocorrencia: String,
    pub numero_documento: String,
    pub vencimento: Date,
    pub valor: f64,
    pub agencia_cobradora: String,
    pub especie: String,
    pub data_documento: Date,
    pub instrucao1: String,
    pub instrucao2: String,
    pub juros_diario: f64,
    pub data_desconto: Option<Date>,
    pub desconto: f64,
    pub iof: f64,
    pub abatimento: f64,
    pub tipo_sacado: String,
    pub documento_sacado: String,
    pub nome_sacado: String,
    pub endereco_sacado: String,
    pub bairro_sacado: String,
    pub cep_sacado: String,
    pub cidade_sacado: String,
    pub uf_sacado: String,
    pub agencia_conta_complemento: String,
    pub conta_dv: String,
    pub protesto: String,
    pub mensagens: Vec<String>,
}
impl SantanderCnab400Titulo {
    pub(crate) fn cnab400_records(
        &self,
        first_sequence: usize,
    ) -> Result<Vec<String>, BoletoError> {
        let mut out = vec![self.detail(first_sequence)?];
        out.extend(self.message_records(first_sequence + 1)?);
        Ok(out)
    }

    fn detail(&self, seq: usize) -> Result<String, BoletoError> {
        let mut r = FixedWidthRecord::new(400);
        let mut fields = vec![
            (1, 1, "1".into(), false, ' '),
            (2, 2, digits(&self.tipo_beneficiario)?, true, '0'),
            (4, 14, digits(&self.documento_beneficiario)?, true, '0'),
            (18, 20, digits(&self.codigo_transmissao)?, false, '0'),
            (38, 25, text(&self.seu_numero)?, false, ' '),
            (63, 7, digits(&self.nosso_numero_7)?, true, '0'),
            (70, 1, digits(&self.nosso_numero_dv)?, false, ' '),
            (71, 6, date(self.data_abatimento), false, ' '),
            (
                78,
                1,
                if self.percentual_multa > 0.0 {
                    "4"
                } else {
                    "0"
                }
                .into(),
                false,
                ' ',
            ),
            (79, 4, money(self.percentual_multa, 4)?, true, '0'),
            (83, 2, "00".into(), false, ' '),
            (85, 13, "0000000000000".into(), false, ' '),
            (102, 6, date(self.data_multa), false, ' '),
            (108, 1, digits(&self.carteira)?, false, ' '),
            (109, 2, digits(&self.ocorrencia)?, false, ' '),
            (111, 10, text(&self.numero_documento)?, false, ' '),
            (121, 6, date(Some(self.vencimento)), false, ' '),
            (127, 13, money(self.valor, 13)?, true, '0'),
            (140, 3, "033".into(), false, ' '),
            (143, 5, digits(&self.agencia_cobradora)?, true, '0'),
            (148, 2, digits(&self.especie)?, true, '0'),
            (150, 1, "N".into(), false, ' '),
            (151, 6, date(Some(self.data_documento)), false, ' '),
            (157, 2, digits(&self.instrucao1)?, true, '0'),
            (159, 2, digits(&self.instrucao2)?, true, '0'),
            (161, 13, money(self.juros_diario, 13)?, true, '0'),
            (174, 6, date(self.data_desconto), false, ' '),
            (180, 13, money(self.desconto, 13)?, true, '0'),
            (193, 13, money(self.iof, 13)?, true, '0'),
            (206, 13, money(self.abatimento, 13)?, true, '0'),
            (219, 2, digits(&self.tipo_sacado)?, true, '0'),
            (221, 14, digits(&self.documento_sacado)?, true, '0'),
            (235, 40, text(&self.nome_sacado)?, false, ' '),
            (275, 40, text(&self.endereco_sacado)?, false, ' '),
            (315, 12, text(&self.bairro_sacado)?, false, ' '),
            (327, 8, digits(&self.cep_sacado)?, false, ' '),
            (335, 15, text(&self.cidade_sacado)?, false, ' '),
            (350, 2, text(&self.uf_sacado)?, false, ' '),
            (382, 2, " I".into(), false, ' '),
            (384, 1, text(&self.agencia_conta_complemento)?, false, ' '),
            (385, 1, text(&self.conta_dv)?, false, ' '),
            (392, 2, digits(&self.protesto)?, false, ' '),
            (395, 6, format!("{:06}", seq), true, '0'),
        ];
        if self.percentual_multa < 0.0 {
            return Err(BoletoError::InvalidRecordField);
        }
        for (start, width, value, right, pad) in fields.drain(..) {
            put(&mut r, start, width, &value, right, pad)?;
        }
        r.render(' ')
    }
    fn message_records(&self, first_seq: usize) -> Result<Vec<String>, BoletoError> {
        let mut result = Vec::new();
        for (chunk_index, chunk) in self.mensagens.chunks(3).enumerate() {
            let mut r = FixedWidthRecord::new(400);
            put(&mut r, 1, 1, "2", false, ' ')?;
            put(
                &mut r,
                18,
                20,
                &digits(&self.codigo_transmissao)?,
                true,
                '0',
            )?;
            for (i, msg) in chunk.iter().enumerate() {
                let start = [50, 102, 154][i];
                put(&mut r, start, 50, &text(msg)?, false, ' ')?;
                put(&mut r, [48, 100, 152][i], 2, "02", false, ' ')?;
            }
            put(&mut r, 383, 1, "I", false, ' ')?;
            put(
                &mut r,
                384,
                1,
                &text(&self.agencia_conta_complemento)?,
                false,
                ' ',
            )?;
            put(&mut r, 385, 1, &text(&self.conta_dv)?, false, ' ')?;
            put(
                &mut r,
                395,
                6,
                &format!("{:06}", first_seq + chunk_index),
                true,
                '0',
            )?;
            result.push(r.render(' ')?);
        }
        Ok(result)
    }
}
/// Arquivo Santander CNAB 400 completo, com trailer totalizador.
pub struct SantanderCnab400Remittance;
impl SantanderCnab400Remittance {
    pub fn generate(
        header: &SantanderCnab400Header,
        titles: &[SantanderCnab400Titulo],
    ) -> Result<String, BoletoError> {
        let header_record = header.record()?;
        let mut details = Vec::new();
        let mut total = 0.0;
        for title in titles {
            total += title.valor;
            details.extend(title.generate_cnab400_records(details.len() + 2)?);
        }
        let mut trailer = FixedWidthRecord::new(400);
        put(&mut trailer, 1, 1, "9", false, ' ')?;
        put(
            &mut trailer,
            2,
            6,
            &format!("{:06}", details.len() + 2),
            true,
            '0',
        )?;
        put(&mut trailer, 8, 13, &money(total, 13)?, true, '0')?;
        put(
            &mut trailer,
            395,
            6,
            &format!("{:06}", details.len() + 2),
            true,
            '0',
        )?;
        let mut file = CnabFileBuilder::new(CnabRecordWidth::Cnab400);
        file.set_header(&header_record)?;
        for detail in details {
            file.push_detail(&detail)?;
        }
        file.set_trailer(&trailer.render(' ')?)?;
        file.finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn caixa_header() -> CaixaCnab400Header {
        CaixaCnab400Header {
            agencia: "1234".into(),
            codigo_cedente: "123456".into(),
            nome_beneficiario: "EMPRESA".into(),
            data_geracao: Date::new(2026, 11, 30).unwrap(),
            numero_remessa: 42,
            versao_layout: Some("007".into()),
        }
    }
    fn caixa_title() -> CaixaCnab400Titulo {
        CaixaCnab400Titulo {
            tipo_beneficiario: "02".into(),
            documento_beneficiario: "12345678000199".into(),
            agencia: "1234".into(),
            codigo_cedente: "123456".into(),
            tipo_boleto: "11".into(),
            seu_numero: "DOC-1".into(),
            modalidade: "14".into(),
            nosso_numero_formatado: "000123456789012345".into(),
            codigo_juros: "5".into(),
            data_mora: None,
            codigo_desconto: "0".into(),
            ocorrencia: "01".into(),
            numero_documento: "DOC-1".into(),
            vencimento: Date::new(2026, 12, 31).unwrap(),
            valor: 100.25,
            especie: "01".into(),
            aceite: "N".into(),
            data_documento: Date::new(2026, 11, 30).unwrap(),
            instrucao1: "01".into(),
            instrucao2: "00".into(),
            juros_diario: 0.0,
            data_desconto: None,
            desconto: 0.0,
            iof: 0.0,
            abatimento: 0.0,
            tipo_sacado: "01".into(),
            documento_sacado: "12345678901".into(),
            nome_sacado: "CLIENTE".into(),
            endereco_sacado: "RUA 1".into(),
            bairro_sacado: "CENTRO".into(),
            cep_sacado: "12345678".into(),
            cidade_sacado: "CIDADE".into(),
            uf_sacado: "SP".into(),
            data_multa: None,
            multa: 0.0,
            nome_avalista: "".into(),
            instrucao3: "00".into(),
            dias_protesto: "99".into(),
            mensagens: vec!["MENSAGEM".into()],
        }
    }
    fn santander_header() -> SantanderCnab400Header {
        SantanderCnab400Header {
            codigo_transmissao: "12345678901234567890".into(),
            nome_beneficiario: "EMPRESA".into(),
            codigo_banco: "033".into(),
            data_geracao: Date::new(2026, 11, 30).unwrap(),
        }
    }
    fn santander_title() -> SantanderCnab400Titulo {
        SantanderCnab400Titulo {
            tipo_beneficiario: "02".into(),
            documento_beneficiario: "12345678000199".into(),
            codigo_transmissao: "12345678901234567890".into(),
            seu_numero: "DOC-1".into(),
            nosso_numero_7: "1234567".into(),
            nosso_numero_dv: "8".into(),
            data_abatimento: None,
            percentual_multa: 2.0,
            data_multa: None,
            carteira: "5".into(),
            ocorrencia: "01".into(),
            numero_documento: "DOC-1".into(),
            vencimento: Date::new(2026, 12, 31).unwrap(),
            valor: 100.25,
            agencia_cobradora: "00000".into(),
            especie: "01".into(),
            data_documento: Date::new(2026, 11, 30).unwrap(),
            instrucao1: "00".into(),
            instrucao2: "00".into(),
            juros_diario: 0.0,
            data_desconto: None,
            desconto: 0.0,
            iof: 0.0,
            abatimento: 0.0,
            tipo_sacado: "01".into(),
            documento_sacado: "12345678901".into(),
            nome_sacado: "CLIENTE".into(),
            endereco_sacado: "RUA 1".into(),
            bairro_sacado: "CENTRO".into(),
            cep_sacado: "12345678".into(),
            cidade_sacado: "CIDADE".into(),
            uf_sacado: "SP".into(),
            agencia_conta_complemento: "1".into(),
            conta_dv: "2".into(),
            protesto: "00".into(),
            mensagens: vec!["LINHA 1".into(), "LINHA 2".into()],
        }
    }

    fn sicoob_title() -> SicoobCnab400Titulo {
        SicoobCnab400Titulo {
            tipo_beneficiario: "02".into(),
            documento_beneficiario: "12345678000199".into(),
            agencia: "1234".into(),
            agencia_dv: "5".into(),
            conta: "12345678".into(),
            conta_dv: "9".into(),
            seu_numero: "DOC-1".into(),
            nosso_numero_com_dv: "123456789012".into(),
            parcela: 1,
            tipo_emissao: "1".into(),
            modalidade: "01".into(),
            ocorrencia: "01".into(),
            numero_documento: "DOC-1".into(),
            vencimento: Date::new(2026, 12, 31).unwrap(),
            valor_centavos: "0000000010025".into(),
            agencia_cobradora_dv: "5".into(),
            especie: "01".into(),
            aceite: "1".into(),
            data_documento: Date::new(2026, 11, 30).unwrap(),
            instrucao1: "00".into(),
            instrucao2: "00".into(),
            juros_mensal_escalado: "000000".into(),
            multa_percentual_escalada: "000000".into(),
            distribuicao: "1".into(),
            data_desconto: None,
            desconto_centavos: "0000000000000".into(),
            tipo_sacado: "01".into(),
            documento_sacado: "12345678901".into(),
            nome_sacado: "CLIENTE".into(),
            endereco_sacado: "RUA 1".into(),
            bairro_sacado: "CENTRO".into(),
            cep_sacado: "12345678".into(),
            cidade_sacado: "CIDADE".into(),
            uf_sacado: "SP".into(),
            mensagem: "".into(),
            dias_protesto: "00".into(),
        }
    }
    fn sicredi_title() -> SicrediCnab400Titulo {
        SicrediCnab400Titulo {
            tipo_impressao: "A".into(),
            tipo_boleto: "A".into(),
            hibrido: " ".into(),
            tipo_desconto: "A".into(),
            tipo_juros: "A".into(),
            tipo_multa: "B".into(),
            data_inicio_juros: "20270101".into(),
            data_inicio_multa: "20270101".into(),
            nosso_numero: "123456789".into(),
            data_instrucao: "20261130".into(),
            complemento_ocorrencia: " ".into(),
            postagem: "S".into(),
            numero_parcela: "01".into(),
            total_parcelas: "01".into(),
            desconto_antecipacao_centavos: "0000000000".into(),
            multa_percentual: "0200".into(),
            multa_centavos: "000000000000".into(),
            ocorrencia: "01".into(),
            seu_numero: "DOC-1".into(),
            vencimento: Date::new(2026, 12, 31).unwrap(),
            valor_centavos: "0000000010025".into(),
            especie: "A".into(),
            aceite: "N".into(),
            data_documento: Date::new(2026, 11, 30).unwrap(),
            codigo_protesto: "06".into(),
            dias_protesto: "03".into(),
            juros_centavos: "0000000000000".into(),
            data_desconto: None,
            desconto_centavos: "0000000000000".into(),
            codigo_negativacao: "00".into(),
            dias_negativacao: "00".into(),
            abatimento_centavos: "0000000000000".into(),
            tipo_sacado: "1".into(),
            documento_sacado: "12345678901".into(),
            nome_sacado: "CLIENTE".into(),
            endereco_sacado: "RUA 1".into(),
            cep_sacado: "12345678".into(),
            documento_avalista: "".into(),
            nome_avalista: "".into(),
        }
    }

    #[test]
    fn caixa_header_detail_trailer_positions_and_sizes() {
        let h = caixa_header().record().unwrap();
        let t = caixa_title();
        let d = t.generate_cnab400_records(2).unwrap();
        assert_eq!(h.len(), 400);
        assert_eq!(&h[0..11], "01REMESSA01");
        assert_eq!(&h[26..30], "1234");
        assert_eq!(&h[76..79], "104");
        assert_eq!(&h[389..400], "00042000001");
        assert_eq!(d.len(), 2);
        assert!(d.iter().all(|x| x.len() == 400));
        assert_eq!(&d[0][..1], "1");
        assert_eq!(&d[0][126..139], "0000000010025");
        assert_eq!(&d[1][..1], "2");
        assert_eq!(&d[1][394..400], "000003");
        let f = CaixaCnab400Remittance::generate(&caixa_header(), &[t]).unwrap();
        let rows: Vec<_> = f.lines().collect();
        assert_eq!(rows.len(), 4);
        assert_eq!(rows[3].len(), 400);
        assert_eq!(&rows[3][..1], "9");
        assert_eq!(&rows[3][394..400], "000004");
    }

    #[test]
    fn santander_header_detail_trailer_total_and_messages() {
        let h = santander_header().record().unwrap();
        let t = santander_title();
        let d = t.generate_cnab400_records(2).unwrap();
        assert_eq!(h.len(), 400);
        assert_eq!(&h[..11], "01REMESSA01");
        assert_eq!(&h[76..79], "033");
        assert_eq!(&h[394..400], "000001");
        assert_eq!(d.len(), 2);
        assert_eq!(d[0].len(), 400);
        assert_eq!(&d[0][126..139], "0000000010025");
        assert_eq!(d[1].len(), 400);
        assert_eq!(&d[1][0..1], "2");
        let f = SantanderCnab400Remittance::generate(&santander_header(), &[t]).unwrap();
        let rows: Vec<_> = f.lines().collect();
        assert_eq!(rows.len(), 4);
        assert_eq!(&rows[3][..1], "9");
        assert_eq!(&rows[3][7..20], "0000000010025");
        assert_eq!(&rows[3][394..400], "000004");
    }

    #[test]
    fn sicoob_detail_uses_common_cnab_contract_and_fixed_positions() {
        let detail = sicoob_title().generate_cnab400_records(3).unwrap();
        assert_eq!(detail.len(), 1);
        assert_eq!(detail[0].len(), 400);
        assert_eq!(&detail[0][0..1], "1");
        assert_eq!(&detail[0][139..142], "756");
        assert_eq!(&detail[0][126..139], "0000000010025");
        assert_eq!(&detail[0][394..400], "000003");
    }

    #[test]
    fn builds_complete_sicoob_remittance_with_header_and_trailer() {
        let header = SicoobCnab400Header {
            agencia: "1234".into(),
            agencia_dv: "5".into(),
            codigo_cedente: "123456789".into(),
            nome_beneficiario: "COOPERATIVA".into(),
            data_geracao: Date::new(2026, 11, 30).unwrap(),
            numero_remessa: 8,
        };
        let file = SicoobCnab400Remittance::generate(&header, &[sicoob_title()]).unwrap();
        let records: Vec<_> = file.lines().collect();
        assert_eq!(records.len(), 3);
        assert_eq!(records[0].len(), 400);
        assert_eq!(&records[0][76..94], "756BANCOOBCED     ");
        assert_eq!(&records[0][100..107], "0000008");
        assert_eq!(&records[1][0..1], "1");
        assert_eq!(&records[1][394..400], "000002");
        assert_eq!(&records[2][0..1], "9");
        assert_eq!(&records[2][394..400], "000003");
    }

    #[test]
    fn sicredi_registered_detail_uses_common_cnab_contract() {
        let detail = sicredi_title().generate_cnab400_records(5).unwrap();
        assert_eq!(detail.len(), 1);
        assert_eq!(detail[0].len(), 400);
        assert_eq!(&detail[0][0..4], "1AAA");
        assert_eq!(&detail[0][47..56], "123456789");
        assert_eq!(&detail[0][126..139], "0000000010025");
        assert_eq!(&detail[0][394..400], "000005");
    }

    #[test]
    fn builds_complete_sicredi_remittance_with_header_and_trailer() {
        let header = SicrediCnab400Header {
            codigo_cedente: "12345".into(),
            documento_beneficiario: "12345678000199".into(),
            data_geracao: Date::new(2026, 11, 30).unwrap(),
            numero_remessa: 19,
        };
        let file = SicrediCnab400Remittance::generate(&header, &[sicredi_title()]).unwrap();
        let records: Vec<_> = file.lines().collect();
        assert_eq!(records.len(), 3);
        assert_eq!(records[0].len(), 400);
        assert_eq!(&records[0][76..79], "748");
        assert_eq!(&records[0][94..102], "20261130");
        assert_eq!(&records[0][394..400], "000001");
        assert_eq!(&records[1][0..1], "1");
        assert_eq!(&records[1][394..400], "000002");
        assert_eq!(&records[2][0..5], "91748");
        assert_eq!(&records[2][5..10], "12345");
        assert_eq!(&records[2][394..400], "000003");
    }

    #[test]
    fn both_layouts_reject_invalid_widths_and_money() {
        let mut t = caixa_title();
        t.codigo_cedente = "123456789".into();
        assert_eq!(
            t.generate_cnab400_records(2),
            Err(BoletoError::InvalidRecordField)
        );
        let mut t = santander_title();
        t.valor = f64::NAN;
        assert_eq!(
            t.generate_cnab400_records(2),
            Err(BoletoError::InvalidRecordField)
        );
    }
}
