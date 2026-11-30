// SPDX-License-Identifier: LGPL-2.1-or-later
//! Núcleo portável de boleto: código de barras, linha digitável e fator de vencimento.
//! Banco/convênio devem fornecer o campo livre conforme o manual homologado da instituição.

use std::fmt;

mod bank_registry;
mod banks_extra;
mod cnab240_bb;
mod cnab240_return_bb;
mod cnab400_bb;
mod cnab400_bradesco;
mod cnab400_caixa_santander;
mod cnab400_itau_bradesco_remittance;
mod cnab400_return;
mod cnab400_trait;
pub use cnab400_bradesco::{BradescoCnab400Avalista, BradescoCnab400Titulo};
pub use cnab400_caixa_santander::{
    CaixaCnab400Header, CaixaCnab400Remittance, CaixaCnab400Titulo, SantanderCnab400Header,
    SantanderCnab400Remittance, SantanderCnab400Titulo, SicoobCnab400Header,
    SicoobCnab400Remittance, SicoobCnab400Titulo, SicrediCnab400Header, SicrediCnab400Remittance,
    SicrediCnab400Titulo,
};
pub use cnab400_itau_bradesco_remittance::{
    BradescoCnab400Header, BradescoCnab400Remittance, ItauCnab400Header, ItauCnab400Remittance,
};
pub use cnab400_return::{
    Cnab400ReturnBank, Cnab400ReturnFile, Cnab400ReturnParser, Cnab400ReturnedTitle,
};
pub use cnab400_trait::Cnab400TitleRecords;
mod cnab400_itau;
pub use cnab400_itau::ItauCnab400Titulo;
mod cnab400_return_bb;
mod cnab400_unicred_sc;
pub use cnab240_bb::{BancoBrasilCnab240Headers, BancoBrasilCnab240Remessa};
pub use cnab240_return_bb::{
    BancoBrasilCnab240CabecalhoRetorno, BancoBrasilCnab240Retorno, BancoBrasilCnab240TituloRetorno,
};
pub use cnab400_unicred_sc::{UnicredRsCnab400Titulo, UnicredScCnab400Titulo};
pub mod conversion;
mod emission;
pub mod pricing;
pub mod webservice;
pub use pricing::{DadosTituloMensagens, PrazoInstrucao, TipoDesconto};
pub use webservice::{BoletoWebServiceUrl, ConfiguracaoAmbienteWebService, WebServiceUrlError};
mod sicredi;
pub use bank_registry::{
    bank_unit, bank_units, bank_units_by_code, BankFactory, BankFactoryError, BankParameters,
    BankUnitDefinition, BankUnitStatus, BANK_UNITS,
};
pub use banks_extra::{
    AlfaLayout, Bradesco400HeaderFields, Bradesco400Variant, BtgPactualLayout, CoraError,
    CoraLayout, CredisanLayout, FibraLayout, IndustrialBrasilLayout, PefisaLayout, PenseBankError,
    PenseBankLayout, PineBradescoLayout, QiTechLayout, UnicredRsLayout, UnicredScLayout, Uy3Layout,
    VortxLayout,
};
pub use cnab400_bb::{
    BancoBrasilCnab400Cedente, BancoBrasilCnab400Remessa, BancoBrasilCnab400Titulo,
};
pub use cnab400_return_bb::{
    BancoBrasilCnab400CabecalhoRetorno, BancoBrasilCnab400Retorno, BancoBrasilCnab400TituloRetorno,
};
pub use emission::{BoletoEmitido, Cedente, EmissorBoleto};
pub use sicredi::SicrediLayout;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Date {
    pub year: i32,
    pub month: u32,
    pub day: u32,
}
impl Date {
    pub fn new(year: i32, month: u32, day: u32) -> Result<Self, BoletoError> {
        if !(1..=12).contains(&month) || day == 0 || day > days_in_month(year, month) {
            return Err(BoletoError::InvalidDate);
        }
        Ok(Self { year, month, day })
    }
    pub fn days_since(self, other: Self) -> i64 {
        days_from_civil(self) - days_from_civil(other)
    }
    pub fn add_days(self, days: i64) -> Result<Self, BoletoError> {
        civil_from_days(days_from_civil(self) + days).ok_or(BoletoError::InvalidDate)
    }
}
fn leap(y: i32) -> bool {
    y % 4 == 0 && (y % 100 != 0 || y % 400 == 0)
}
fn days_in_month(y: i32, m: u32) -> u32 {
    match m {
        2 if leap(y) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}
fn days_from_civil(d: Date) -> i64 {
    let y = d.year - i32::from(d.month <= 2);
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = d.month as i32 + if d.month > 2 { -3 } else { 9 };
    let doy = (153 * mp + 2) / 5 + d.day as i32 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    (era * 146097 + doe - 719468) as i64
}
fn civil_from_days(z: i64) -> Option<Date> {
    let z = z + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = mp + if mp < 10 { 3 } else { -9 };
    let year = y + i64::from(month <= 2);
    Some(Date {
        year: i32::try_from(year).ok()?,
        month: u32::try_from(month).ok()?,
        day: u32::try_from(day).ok()?,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BoletoError {
    InvalidDate,
    InvalidBankCode,
    InvalidAmount,
    InvalidFreeField,
    InvalidBarcode,
    InvalidDigitLine,
    InvalidPayer,
    InvalidCedente,
    InvalidDocument,
    InvalidState,
    InvalidPostalCode,
    InvalidRecordField,
    InvalidCnabRecord,
    InvalidCnabOrder,
}
impl fmt::Display for BoletoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for BoletoError {}

/// Regra FEBRABAN vigente no snapshot ACBr: fator cíclico iniciado em 1000 em 03/07/2000.
pub fn fator_vencimento(date: Date) -> String {
    let base = Date {
        year: 2000,
        month: 7,
        day: 3,
    };
    format!(
        "{:04}",
        (date.days_since(base).rem_euclid(9000) + 1000).max(0)
    )
}
pub fn data_por_fator(factor: u32, ciclo_2025: bool) -> Result<Option<Date>, BoletoError> {
    if factor == 0 {
        return Ok(None);
    }
    let (base, offset) = if ciclo_2025 {
        (
            Date {
                year: 2025,
                month: 2,
                day: 22,
            },
            i64::from(factor) - 1000,
        )
    } else {
        (
            Date {
                year: 1997,
                month: 10,
                day: 7,
            },
            i64::from(factor),
        )
    };
    Ok(Some(base.add_days(offset)?))
}

pub fn modulo10(digits: &str) -> Result<u8, BoletoError> {
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err(BoletoError::InvalidBarcode);
    }
    let sum: u32 = digits
        .bytes()
        .rev()
        .enumerate()
        .map(|(i, b)| {
            let n = (b - b'0') as u32 * if i % 2 == 0 { 2 } else { 1 };
            n / 10 + n % 10
        })
        .sum();
    Ok(((10 - sum % 10) % 10) as u8)
}
pub fn modulo11_barcode(digits: &str) -> Result<u8, BoletoError> {
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err(BoletoError::InvalidBarcode);
    }
    let sum: u32 = digits
        .bytes()
        .rev()
        .enumerate()
        .map(|(i, b)| (b - b'0') as u32 * (2 + (i % 8) as u32))
        .sum();
    let dv = 11 - sum % 11;
    Ok(if dv == 0 || dv > 9 { 1 } else { dv as u8 })
}

#[derive(Debug, Clone, PartialEq)]
pub struct Boleto {
    pub bank_code: String,
    pub currency_code: char,
    pub due_date: Date,
    pub amount: f64,
    /// Os 25 dígitos são específicos do banco, carteira e convênio.
    pub free_field: String,
}
impl Boleto {
    pub fn barcode(&self) -> Result<String, BoletoError> {
        if self.bank_code.len() != 3 || !self.bank_code.bytes().all(|b| b.is_ascii_digit()) {
            return Err(BoletoError::InvalidBankCode);
        }
        if self.currency_code != '9' {
            return Err(BoletoError::InvalidBankCode);
        }
        if !self.amount.is_finite() || self.amount < 0.0 || self.amount > 99_999_999.99 {
            return Err(BoletoError::InvalidAmount);
        }
        if self.free_field.len() != 25 || !self.free_field.bytes().all(|b| b.is_ascii_digit()) {
            return Err(BoletoError::InvalidFreeField);
        }
        let cents = (self.amount * 100.0).round() as u64;
        let first = format!(
            "{}{}{}{:010}{}",
            self.bank_code,
            self.currency_code,
            fator_vencimento(self.due_date),
            cents,
            self.free_field
        );
        let dv = modulo11_barcode(&first)?;
        Ok(format!("{}{}{}", &first[..4], dv, &first[4..]))
    }
    pub fn linha_digitavel(&self) -> Result<String, BoletoError> {
        linha_digitavel(&self.barcode()?)
    }
}

pub fn linha_digitavel(barcode: &str) -> Result<String, BoletoError> {
    if barcode.len() != 44 || !barcode.bytes().all(|b| b.is_ascii_digit()) {
        return Err(BoletoError::InvalidBarcode);
    }
    let field1 = format!("{}{}", &barcode[..4], &barcode[19..24]);
    let field2 = &barcode[24..34];
    let field3 = &barcode[34..44];
    Ok(format!(
        "{}.{}{} {}.{}{} {}.{}{} {} {}",
        &field1[..5],
        &field1[5..],
        modulo10(&field1)?,
        &field2[..5],
        &field2[5..],
        modulo10(field2)?,
        &field3[..5],
        &field3[5..],
        modulo10(field3)?,
        &barcode[4..5],
        &barcode[5..19]
    ))
}
pub fn validar_codigo_barras(barcode: &str) -> Result<bool, BoletoError> {
    if barcode.len() != 44 || !barcode.bytes().all(|b| b.is_ascii_digit()) {
        return Ok(false);
    }
    let mut base = String::with_capacity(43);
    base.push_str(&barcode[..4]);
    base.push_str(&barcode[5..]);
    Ok(modulo11_barcode(&base)? == barcode.as_bytes()[4] - b'0')
}

/// Dados de cadastro do pagador para emissão e registros.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Pagador {
    pub nome: String,
    pub documento: String,
    pub endereco: String,
    pub bairro: String,
    pub cidade: String,
    pub uf: String,
    pub cep: String,
    pub email: String,
}
/// Dados comuns de um título, separados das particularidades de cada banco.
#[derive(Debug, Clone, PartialEq)]
pub struct Titulo {
    pub nosso_numero: String,
    pub numero_documento: String,
    pub especie: String,
    pub aceite: bool,
    pub data_documento: Option<Date>,
    pub data_processamento: Option<Date>,
    pub vencimento: Date,
    pub valor: f64,
    pub carteira: String,
    pub instrucoes: Vec<String>,
    pub pagador: Pagador,
}
impl Titulo {
    pub fn validar(&self) -> Result<(), BoletoError> {
        if !self.valor.is_finite() || self.valor < 0.0 || self.valor > 99_999_999.99 {
            return Err(BoletoError::InvalidAmount);
        }
        if self.pagador.nome.trim().is_empty() || self.pagador.documento.trim().is_empty() {
            return Err(BoletoError::InvalidPayer);
        }
        if self.pagador.uf.len() != 2 || !self.pagador.uf.bytes().all(|b| b.is_ascii_alphabetic()) {
            return Err(BoletoError::InvalidState);
        }
        if !self.pagador.cep.is_empty()
            && self
                .pagador
                .cep
                .chars()
                .filter(|c| c.is_ascii_digit())
                .count()
                != 8
        {
            return Err(BoletoError::InvalidPostalCode);
        }
        Ok(())
    }
}

/// Abstração explícita para layout bancário: cada instituição calcula seu próprio campo livre.
pub trait BankLayout {
    fn bank_code(&self) -> &str;
    fn free_field(&self, title: &Titulo) -> Result<String, BoletoError>;
    fn barcode(&self, title: &Titulo) -> Result<String, BoletoError> {
        Boleto {
            bank_code: self.bank_code().to_owned(),
            currency_code: '9',
            due_date: title.vencimento,
            amount: title.valor,
            free_field: self.free_field(title)?,
        }
        .barcode()
    }

    /// Valida o título e a cadeia completa: campo livre, código de barras e DV.
    fn validate_title(&self, title: &Titulo) -> Result<(), BoletoError> {
        title.validar()?;
        let free_field = self.free_field(title)?;
        if free_field.len() != 25
            || !free_field.is_ascii()
            || !free_field.bytes().all(|byte| byte.is_ascii_digit())
        {
            return Err(BoletoError::InvalidFreeField);
        }
        let barcode = self.barcode(title)?;
        if !validar_codigo_barras(&barcode)? {
            return Err(BoletoError::InvalidBarcode);
        }
        Ok(())
    }

    /// DV bancário quando o layout implementa esta regra; `None` significa
    /// que o port específico ainda não fornece o cálculo.
    fn calculate_nosso_numero_dv(&self, _title: &Titulo) -> Result<Option<String>, BoletoError> {
        Ok(None)
    }

    fn digit_line(&self, title: &Titulo) -> Result<String, BoletoError> {
        linha_digitavel(&self.barcode(title)?)
    }

    /// Monta o arquivo com registros já serializados pela regra do banco.
    /// A camada comum valida largura, ASCII e ordem dos registros.
    fn build_remittance_file(
        &self,
        width: CnabRecordWidth,
        header: &str,
        details: &[String],
        trailer: &str,
    ) -> Result<String, BoletoError> {
        let mut file = CnabFileBuilder::new(width);
        file.set_header(header)?;
        for detail in details {
            file.push_detail(detail)?;
        }
        file.set_trailer(trailer)?;
        file.finish()
    }

    /// Valida e separa registros de um retorno. A interpretação dos campos
    /// permanece específica de cada banco.
    fn parse_return_records(
        &self,
        width: CnabRecordWidth,
        contents: &str,
    ) -> Result<Vec<String>, BoletoError> {
        let normalized = contents.replace("\r\n", "\n");
        if normalized.contains('\r') {
            return Err(BoletoError::InvalidCnabRecord);
        }
        let records: Vec<String> = normalized
            .split_terminator('\n')
            .map(str::to_owned)
            .collect();
        if records.is_empty()
            || records
                .iter()
                .any(|record| record.len() != width.bytes() || !record.is_ascii())
        {
            return Err(BoletoError::InvalidCnabRecord);
        }
        Ok(records)
    }
}

fn numeric_field(value: &str, width: usize) -> Result<String, BoletoError> {
    if !value.bytes().all(|b| b.is_ascii_digit()) || value.len() > width {
        return Err(BoletoError::InvalidFreeField);
    }
    Ok(format!("{:0>width$}", value, width = width))
}
/// Campo livre do Itaú (341), conforme TACBrBancoItau.DefineCampoLivreCodigoBarras.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItauLayout {
    pub carteira: String,
    pub nosso_numero: String,
    pub nosso_numero_dv: String,
    pub agencia: String,
    pub conta: String,
    pub conta_dv: String,
}
impl BankLayout for ItauLayout {
    fn bank_code(&self) -> &str {
        "341"
    }
    fn free_field(&self, _title: &Titulo) -> Result<String, BoletoError> {
        let field = format!(
            "{}{}{}{}{}{}000",
            numeric_field(&self.carteira, 3)?,
            numeric_field(&self.nosso_numero, 8)?,
            numeric_field(&self.nosso_numero_dv, 1)?,
            numeric_field(&self.agencia, 4)?,
            numeric_field(&self.conta, 5)?,
            numeric_field(&self.conta_dv, 1)?
        );
        if field.len() == 25 {
            Ok(field)
        } else {
            Err(BoletoError::InvalidFreeField)
        }
    }

    fn calculate_nosso_numero_dv(&self, _title: &Titulo) -> Result<Option<String>, BoletoError> {
        const MODULO_10_ONLY_CARTEIRAS: [&str; 18] = [
            "116", "117", "119", "134", "135", "136", "104", "147", "105", "112", "212", "166",
            "113", "126", "131", "145", "150", "168",
        ];
        let nosso_numero = numeric_field(&self.nosso_numero, 8)?;
        let documento = if MODULO_10_ONLY_CARTEIRAS.contains(&self.carteira.as_str()) {
            format!("{}{}", self.carteira, nosso_numero)
        } else {
            format!(
                "{}{}{}{}",
                self.agencia, self.conta, self.carteira, nosso_numero
            )
        };
        Ok(Some(modulo10(&documento)?.to_string()))
    }
}
/// Campo livre do Bradesco (237), conforme TACBrBancoBradesco.DefineCampoLivreCodigoBarras.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BradescoLayout {
    pub agencia: String,
    pub carteira: String,
    pub nosso_numero: String,
    pub conta: String,
}
impl BankLayout for BradescoLayout {
    fn bank_code(&self) -> &str {
        "237"
    }
    fn free_field(&self, _title: &Titulo) -> Result<String, BoletoError> {
        let account: String = self.conta.chars().filter(char::is_ascii_digit).collect();
        let account = if account.len() > 7 {
            &account[account.len() - 7..]
        } else {
            &account
        };
        let field = format!(
            "{}{}{}{}0",
            numeric_field(&self.agencia, 4)?,
            numeric_field(&self.carteira, 2)?,
            numeric_field(&self.nosso_numero, 11)?,
            numeric_field(account, 7)?
        );
        if field.len() == 25 {
            Ok(field)
        } else {
            Err(BoletoError::InvalidFreeField)
        }
    }
}
/// Campo livre do Santander (033), conforme TACBrBancoSantander.DefineCampoLivreCodigoBarras.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SantanderLayout {
    pub codigo_cedente: String,
    pub nosso_numero_com_dv: String,
    pub modalidade: String,
}
impl BankLayout for SantanderLayout {
    fn bank_code(&self) -> &str {
        "033"
    }
    fn free_field(&self, _title: &Titulo) -> Result<String, BoletoError> {
        let field = format!(
            "9{}{}0{}",
            numeric_field(&self.codigo_cedente, 7)?,
            numeric_field(&self.nosso_numero_com_dv, 13)?,
            numeric_field(&self.modalidade, 3)?
        );
        if field.len() == 25 {
            Ok(field)
        } else {
            Err(BoletoError::InvalidFreeField)
        }
    }
}

/// Campo livre do Banco do Brasil (001), com o número já formatado pela regra de carteira/convênio.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BancoBrasilLayout {
    pub convenio: String,
    pub nosso_numero_formatado: String,
    pub agencia: String,
    pub conta: String,
    pub carteira: String,
}
impl BancoBrasilLayout {
    /// Formata o nosso número segundo o convênio e carteira da unit ACBrBancoBrasil.
    pub fn formatar_nosso_numero(
        convenio: &str,
        carteira: &str,
        nosso_numero: &str,
    ) -> Result<String, BoletoError> {
        if convenio.is_empty()
            || convenio.len() > 7
            || carteira.is_empty()
            || !convenio.bytes().all(|b| b.is_ascii_digit())
            || !carteira.bytes().all(|b| b.is_ascii_digit())
            || !nosso_numero.bytes().all(|b| b.is_ascii_digit())
        {
            return Err(BoletoError::InvalidFreeField);
        }
        if convenio.len() == 6 && matches!(carteira, "16" | "18") && nosso_numero.len() > 10 {
            return numeric_field(nosso_numero, 17);
        }
        match convenio.len() {
            1..=4 => Ok(format!(
                "{}{}",
                numeric_field(convenio, 4)?,
                numeric_field(nosso_numero, 7)?
            )),
            5..=6 => Ok(format!(
                "{}{}",
                numeric_field(convenio, 6)?,
                numeric_field(nosso_numero, 5)?
            )),
            7 => {
                let suffix = if nosso_numero.len() > 10 {
                    &nosso_numero[nosso_numero.len() - 10..]
                } else {
                    nosso_numero
                };
                Ok(format!(
                    "{}{}",
                    numeric_field(convenio, 7)?,
                    numeric_field(suffix, 10)?
                ))
            }
            _ => Err(BoletoError::InvalidFreeField),
        }
    }

    /// DV do nosso número do BB (módulo 11, pesos 2 a 9; 10/11 representados por X).
    pub fn digito_nosso_numero(numero_formatado: &str) -> Result<char, BoletoError> {
        if numero_formatado.is_empty() || !numero_formatado.bytes().all(|b| b.is_ascii_digit()) {
            return Err(BoletoError::InvalidFreeField);
        }
        let sum: u32 = numero_formatado
            .bytes()
            .rev()
            .enumerate()
            .map(|(i, b)| u32::from(b - b'0') * (2 + (i as u32 % 8)))
            .sum();
        let dv = 11 - sum % 11;
        Ok(if dv >= 10 {
            'X'
        } else {
            char::from(b'0' + dv as u8)
        })
    }
}
impl BankLayout for BancoBrasilLayout {
    fn bank_code(&self) -> &str {
        "001"
    }
    fn free_field(&self, _title: &Titulo) -> Result<String, BoletoError> {
        let nn = &self.nosso_numero_formatado;
        let field = if self.convenio.len() == 6
            && nn.len() == 17
            && matches!(self.carteira.as_str(), "16" | "18")
        {
            format!(
                "{}{}21",
                numeric_field(&self.convenio, 6)?,
                numeric_field(nn, 17)?
            )
        } else if self.convenio.len() == 7 {
            format!(
                "000000{}{}",
                numeric_field(nn, 17)?,
                numeric_field(&self.carteira, 2)?
            )
        } else {
            format!(
                "{}{}{}{}",
                numeric_field(nn, 11)?,
                numeric_field(&self.agencia, 4)?,
                numeric_field(&self.conta, 8)?,
                numeric_field(&self.carteira, 2)?
            )
        };
        if field.len() == 25 && field.bytes().all(|b| b.is_ascii_digit()) {
            Ok(field)
        } else {
            Err(BoletoError::InvalidFreeField)
        }
    }
}

/// Campo livre Banrisul (041), com chave ASBACE e DV duplo calculado conforme a unit ACBr.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BanrisulLayout {
    pub codigo_emissao: char,
    pub agencia: String,
    pub codigo_cedente: String,
    pub nosso_numero: String,
}
impl BankLayout for BanrisulLayout {
    fn bank_code(&self) -> &str {
        "041"
    }
    fn free_field(&self, _title: &Titulo) -> Result<String, BoletoError> {
        if !matches!(self.codigo_emissao, '1' | '2') {
            return Err(BoletoError::InvalidFreeField);
        }
        let base = format!(
            "{}1{}{}{}40",
            self.codigo_emissao,
            numeric_field(&self.agencia, 4)?,
            numeric_field(&self.codigo_cedente, 7)?,
            numeric_field(&self.nosso_numero, 8)?
        );
        let dv = digitos_asbace(&base)?;
        Ok(format!("{base}{dv}"))
    }
}
fn digitos_asbace(value: &str) -> Result<String, BoletoError> {
    if !value.bytes().all(|b| b.is_ascii_digit()) {
        return Err(BoletoError::InvalidFreeField);
    }
    let mut sum = 0u32;
    for (i, b) in value.bytes().rev().enumerate() {
        let n = (b - b'0') as u32 * if i % 2 == 0 { 2 } else { 1 };
        sum += n / 10 + n % 10;
    }
    let mut first = if sum % 10 == 0 { 0 } else { 10 - sum % 10 };
    let second = loop {
        let mut total = 0u32;
        let with_first = format!("{value}{first}");
        for (i, b) in with_first.bytes().rev().enumerate() {
            total += (b - b'0') as u32 * (2 + (i % 6) as u32);
        }
        let remainder = total % 11;
        if remainder == 1 {
            first = (first + 1) % 10;
            continue;
        }
        break if remainder > 1 {
            11 - remainder
        } else {
            remainder
        };
    };
    Ok(format!("{first}{second}"))
}

/// Erros dos métodos da unit `ACBrBancoAsaas.pas`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AsaasError {
    MetodoNaoImplementado(&'static str),
}
impl fmt::Display for AsaasError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MetodoNaoImplementado(method) => write!(
                f,
                "ESSE METODO TACBrBancoAsaas {method} NÃO ESTÁ IMPLEMENTADO NESSA CLASSE"
            ),
        }
    }
}
impl std::error::Error for AsaasError {}

/// Port da unit Asaas (461), incluindo os métodos de CNAB/retorno que a fonte
/// declara sem implementação.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AsaasLayout;
impl AsaasLayout {
    pub const NOME: &'static str = "ASAAS";
    pub const CODIGO_BANCO: &'static str = "461";
    pub const DIGITO_BANCO: u8 = 8;
    pub const TAMANHO_MAXIMO_NOSSO_NUMERO: usize = 9;
    pub const TAMANHO_CONTA: usize = 7;
    pub const TAMANHO_CARTEIRA: usize = 2;

    pub const fn nome(&self) -> &'static str {
        Self::NOME
    }
    pub const fn digito_banco(&self) -> u8 {
        Self::DIGITO_BANCO
    }
    pub const fn tamanho_maximo_nosso_numero(&self) -> usize {
        Self::TAMANHO_MAXIMO_NOSSO_NUMERO
    }
    pub const fn tamanho_conta(&self) -> usize {
        Self::TAMANHO_CONTA
    }
    pub const fn tamanho_carteira(&self) -> usize {
        Self::TAMANHO_CARTEIRA
    }

    /// `MontarCampoCodigoCedente`: Agência + ` / ` + conta sem zeros à esquerda + DV.
    pub fn montar_campo_codigo_cedente(
        &self,
        agencia: &str,
        conta: &str,
        conta_digito: &str,
    ) -> String {
        let sem_zeros = conta.trim_start_matches('0');
        let conta_formatada = if sem_zeros.is_empty() && !conta.is_empty() {
            &conta[conta.len() - 1..]
        } else {
            sem_zeros
        };
        format!("{} / {}-{}", agencia, conta_formatada, conta_digito)
    }

    /// `MontarCampoNossoNumero` devolve o número sem transformação.
    pub fn montar_campo_nosso_numero(&self, title: &Titulo) -> String {
        title.nosso_numero.clone()
    }

    /// Campo livre Asaas: prefixo 111, 11 posições reservadas, NN com 9 e carteira.
    pub fn campo_livre(&self, title: &Titulo) -> Result<String, BoletoError> {
        let nn = numeric_field(&title.nosso_numero, Self::TAMANHO_MAXIMO_NOSSO_NUMERO)?;
        let field = format!(
            "111{}{}{}",
            "0".repeat(20 - Self::TAMANHO_MAXIMO_NOSSO_NUMERO),
            nn,
            title.carteira,
        );
        if field.len() == 25 && field.bytes().all(|b| b.is_ascii_digit()) {
            Ok(field)
        } else {
            Err(BoletoError::InvalidFreeField)
        }
    }

    pub fn gerar_registro_header_240(&self, _numero_remessa: i32) -> Result<String, AsaasError> {
        Err(AsaasError::MetodoNaoImplementado("Remessa CNAB240"))
    }
    pub fn gerar_registro_header_400(
        &self,
        _numero_remessa: i32,
        _remessa: &mut Vec<String>,
    ) -> Result<(), AsaasError> {
        Err(AsaasError::MetodoNaoImplementado("Remessa CNAB400"))
    }
    pub fn ler_retorno_240(&self, _retorno: &[String]) -> Result<(), AsaasError> {
        Err(AsaasError::MetodoNaoImplementado("Retorno CNAB240"))
    }
    pub fn ler_retorno_400(&self, _retorno: &[String]) -> Result<(), AsaasError> {
        Err(AsaasError::MetodoNaoImplementado("Retorno CNAB400"))
    }

    /// O método Delphi removeu a validação de DV da agência; não há ação a executar.
    pub const fn eh_obrigatorio_agencia_dv(&self) -> bool {
        false
    }
}
impl BankLayout for AsaasLayout {
    fn bank_code(&self) -> &str {
        Self::CODIGO_BANCO
    }
    fn free_field(&self, title: &Titulo) -> Result<String, BoletoError> {
        self.campo_livre(title)
    }
}
/// Campo livre do BS2 (218), com número já formatado e DV, conforme a unit ACBr do banco.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bs2Layout {
    pub codigo_cedente: String,
    pub nosso_numero_com_dv: String,
}
impl BankLayout for Bs2Layout {
    fn bank_code(&self) -> &str {
        "218"
    }
    fn free_field(&self, _title: &Titulo) -> Result<String, BoletoError> {
        let field = format!(
            "001{}{}8",
            numeric_field(&self.codigo_cedente, 10)?,
            numeric_field(&self.nosso_numero_com_dv, 11)?
        );
        if field.len() == 25 {
            Ok(field)
        } else {
            Err(BoletoError::InvalidFreeField)
        }
    }
}
/// Campo livre do C6 Bank (336), com modo de emissão pré-classificado (3 banco / 4 cedente).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct C6Layout {
    pub codigo_cedente: String,
    pub nosso_numero: String,
    pub carteira: String,
    pub codigo_emissao: char,
}
impl BankLayout for C6Layout {
    fn bank_code(&self) -> &str {
        "336"
    }
    fn free_field(&self, _title: &Titulo) -> Result<String, BoletoError> {
        if !matches!(self.codigo_emissao, '3' | '4') {
            return Err(BoletoError::InvalidFreeField);
        }
        let field = format!(
            "{}{}{}{}",
            numeric_field(&self.codigo_cedente, 12)?,
            numeric_field(&self.nosso_numero, 10)?,
            numeric_field(&self.carteira, 2)?,
            self.codigo_emissao
        );
        if field.len() == 25 {
            Ok(field)
        } else {
            Err(BoletoError::InvalidFreeField)
        }
    }
}

/// Campo livre do ABC Brasil (246), com DV módulo 10 de agência + carteira + operação + nosso número.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AbcBrasilLayout {
    pub agencia: String,
    pub carteira: String,
    pub operacao: String,
    pub nosso_numero: String,
}
impl BankLayout for AbcBrasilLayout {
    fn bank_code(&self) -> &str {
        "246"
    }
    fn free_field(&self, _title: &Titulo) -> Result<String, BoletoError> {
        let body = format!(
            "{}{}{}{}",
            numeric_field(&self.agencia, 4)?,
            numeric_field(&self.carteira, 3)?,
            numeric_field(&self.operacao, 7)?,
            numeric_field(&self.nosso_numero, 10)?
        );
        let dv = modulo10(&body)?;
        Ok(format!("{body}{dv}"))
    }
}

/// Campo livre do Sicoob (756), para carteiras legadas 1/3 e nova carteira 9.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SicoobLayout {
    pub carteira: String,
    pub agencia: String,
    pub codigo_cedente: String,
    pub nosso_numero_com_dv: String,
    pub parcela: u32,
    pub modalidade: String,
    pub codigo_transmissao: String,
}
impl BankLayout for SicoobLayout {
    fn bank_code(&self) -> &str {
        "756"
    }
    fn free_field(&self, _title: &Titulo) -> Result<String, BoletoError> {
        let carteira = numeric_field(&self.carteira, 1)?;
        let agency = numeric_field(&self.agencia, 4)?;
        let field = match self.carteira.as_str() {
            "1" | "3" => format!(
                "{}{}{}{:03}",
                numeric_field(&self.modalidade, 2)?,
                numeric_field(&self.codigo_cedente, 7)?,
                numeric_field(&self.nosso_numero_com_dv, 8)?,
                self.parcela.max(1),
            ),
            "9" => {
                let tx = if self.codigo_transmissao.is_empty() {
                    &self.codigo_cedente
                } else {
                    &self.codigo_transmissao
                };
                format!(
                    "{}{}{}",
                    numeric_field(tx, 9)?,
                    numeric_field(&self.nosso_numero_com_dv, 9)?,
                    numeric_field(&self.modalidade, 2)?
                )
            }
            _ => return Err(BoletoError::InvalidFreeField),
        };
        let out = format!("{carteira}{agency}{field}");
        if out.len() == 25 {
            Ok(out)
        } else {
            Err(BoletoError::InvalidFreeField)
        }
    }

    fn calculate_nosso_numero_dv(&self, title: &Titulo) -> Result<Option<String>, BoletoError> {
        if !title.nosso_numero.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err(BoletoError::InvalidFreeField);
        }
        let digits = title.nosso_numero.as_str();
        let without_leading_zeroes = digits.trim_start_matches('0');
        if without_leading_zeroes.len() > 7 {
            return Err(BoletoError::InvalidFreeField);
        }
        let nosso_numero = format!("{:0>7}", without_leading_zeroes);
        let agency = numeric_field(&self.agencia, 4)?;
        let document = format!("{agency}{nosso_numero}");
        let weights = "319731973197319731973";
        let mut sum = 0u32;
        for (digit, weight) in document.bytes().zip(weights.bytes()) {
            if !digit.is_ascii_digit() {
                return Err(BoletoError::InvalidFreeField);
            }
            sum += u32::from(digit - b'0') * u32::from(weight - b'0');
        }
        let mut digit = 11 - (sum % 11);
        if digit > 9 {
            digit = 0;
        }
        Ok(Some(digit.to_string()))
    }
}

/// Campo livre da Caixa (104); recebe o nosso número já formatado com modalidade e 15 dígitos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaixaLayout {
    pub codigo_cedente_com_dv: String,
    pub nosso_numero_formatado: String,
}
impl BankLayout for CaixaLayout {
    fn bank_code(&self) -> &str {
        "104"
    }
    fn free_field(&self, _title: &Titulo) -> Result<String, BoletoError> {
        let cedente = numeric_field(&self.codigo_cedente_com_dv, 7)?;
        let nn = numeric_field(&self.nosso_numero_formatado, 17)?;
        let reordered = format!(
            "{}{}{}{}{}",
            &nn[2..5],
            &nn[0..1],
            &nn[5..8],
            &nn[1..2],
            &nn[8..17]
        );
        let base = format!("{cedente}{reordered}");
        let dv = modulo11_caixa(&base)?;
        Ok(format!("{base}{dv}"))
    }
}
fn modulo11_caixa(digits: &str) -> Result<u8, BoletoError> {
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err(BoletoError::InvalidFreeField);
    }
    let sum: u32 = digits
        .bytes()
        .rev()
        .enumerate()
        .map(|(i, b)| (b - b'0') as u32 * (9 - (i % 8) as u32))
        .sum();
    let dv = 11 - sum % 11;
    Ok(if dv > 9 { 0 } else { dv as u8 })
}

/// Construtor de registros posicionais com limites de largura e padding determinísticos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FixedWidthRecord {
    width: usize,
    fields: Vec<(usize, usize, String)>,
}
impl FixedWidthRecord {
    pub fn new(width: usize) -> Self {
        Self {
            width,
            fields: Vec::new(),
        }
    }
    pub fn set(
        &mut self,
        start: usize,
        length: usize,
        value: &str,
        align_right: bool,
        pad: char,
    ) -> Result<(), BoletoError> {
        let zero_start = start.saturating_sub(1);
        let end = zero_start.saturating_add(length);
        let overlaps = self
            .fields
            .iter()
            .any(|(old_start, old_len, _)| zero_start < old_start + old_len && *old_start < end);
        if start == 0
            || length == 0
            || end > self.width
            || value.chars().count() > length
            || !value.is_ascii()
            || !pad.is_ascii()
            || overlaps
        {
            return Err(BoletoError::InvalidRecordField);
        }
        self.fields.push((
            start - 1,
            length,
            format_field(value, length, align_right, pad),
        ));
        Ok(())
    }
    pub fn render(&self, fill: char) -> Result<String, BoletoError> {
        if !fill.is_ascii() {
            return Err(BoletoError::InvalidRecordField);
        }
        let mut out = vec![fill; self.width];
        for (start, length, value) in &self.fields {
            out[*start..*start + *length].copy_from_slice(&value.chars().collect::<Vec<_>>());
        }
        Ok(out.into_iter().collect())
    }
}

/// Montador estrutural de arquivos CNAB. O conteúdo dos registros é sempre específico do banco.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CnabRecordWidth {
    Cnab240,
    Cnab400,
}
impl CnabRecordWidth {
    pub fn bytes(self) -> usize {
        match self {
            Self::Cnab240 => 240,
            Self::Cnab400 => 400,
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CnabFileBuilder {
    width: CnabRecordWidth,
    header: Option<String>,
    details: Vec<String>,
    trailer: Option<String>,
}
impl CnabFileBuilder {
    pub fn new(width: CnabRecordWidth) -> Self {
        Self {
            width,
            header: None,
            details: Vec::new(),
            trailer: None,
        }
    }
    fn validate_record(&self, record: &str) -> Result<(), BoletoError> {
        if record.len() != self.width.bytes() || !record.is_ascii() {
            Err(BoletoError::InvalidCnabRecord)
        } else {
            Ok(())
        }
    }
    pub fn set_header(&mut self, record: &str) -> Result<(), BoletoError> {
        if self.header.is_some() || !self.details.is_empty() || self.trailer.is_some() {
            return Err(BoletoError::InvalidCnabOrder);
        }
        self.validate_record(record)?;
        self.header = Some(record.into());
        Ok(())
    }
    pub fn push_detail(&mut self, record: &str) -> Result<(), BoletoError> {
        if self.header.is_none() || self.trailer.is_some() {
            return Err(BoletoError::InvalidCnabOrder);
        }
        self.validate_record(record)?;
        self.details.push(record.into());
        Ok(())
    }
    pub fn set_trailer(&mut self, record: &str) -> Result<(), BoletoError> {
        if self.header.is_none() || self.trailer.is_some() {
            return Err(BoletoError::InvalidCnabOrder);
        }
        self.validate_record(record)?;
        self.trailer = Some(record.into());
        Ok(())
    }
    pub fn finish(self) -> Result<String, BoletoError> {
        let header = self.header.ok_or(BoletoError::InvalidCnabOrder)?;
        let trailer = self.trailer.ok_or(BoletoError::InvalidCnabOrder)?;
        let mut all = Vec::with_capacity(self.details.len() + 2);
        all.push(header);
        all.extend(self.details);
        all.push(trailer);
        Ok(all.join("\r\n") + "\r\n")
    }
    pub fn detail_count(&self) -> usize {
        self.details.len()
    }
}

fn format_field(value: &str, width: usize, right: bool, pad: char) -> String {
    let chars: Vec<char> = value.chars().collect();
    let gap = width - chars.len();
    if right {
        std::iter::repeat(pad).take(gap).chain(chars).collect()
    } else {
        chars
            .into_iter()
            .chain(std::iter::repeat(pad).take(gap))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn date_roundtrip_and_leap() {
        let d = Date::new(2024, 2, 29).unwrap();
        assert_eq!(d.add_days(1).unwrap(), Date::new(2024, 3, 1).unwrap());
        assert_eq!(Date::new(2023, 2, 29), Err(BoletoError::InvalidDate));
    }
    #[test]
    fn due_factor_cycle_matches_acbr_snapshot() {
        assert_eq!(fator_vencimento(Date::new(2025, 2, 21).unwrap()), "9999");
        assert_eq!(fator_vencimento(Date::new(2025, 2, 22).unwrap()), "1000");
        assert_eq!(
            data_por_fator(1000, true).unwrap(),
            Some(Date::new(2025, 2, 22).unwrap())
        );
    }
    #[test]
    fn modulo_checks_known_digits() {
        assert_eq!(modulo10("001905009"), Ok(5));
        assert_eq!(
            modulo11_barcode("0019373700000001000500940144816060680935031"),
            Ok(3)
        );
        assert!(validar_codigo_barras("00193373700000001000500940144816060680935031").unwrap());
    }
    #[test]
    fn creates_valid_44_digit_barcode_and_linha() {
        let b = Boleto {
            bank_code: "001".into(),
            currency_code: '9',
            due_date: Date::new(2025, 2, 22).unwrap(),
            amount: 123.45,
            free_field: "1234567890123456789012345".into(),
        };
        let barcode = b.barcode().unwrap();
        assert_eq!(barcode.len(), 44);
        assert!(validar_codigo_barras(&barcode).unwrap());
        assert_eq!(
            b.linha_digitavel()
                .unwrap()
                .replace(" ", "")
                .replace(".", "")
                .len(),
            47
        );
    }
    #[test]
    fn validates_required_data() {
        let b = Boleto {
            bank_code: "1".into(),
            currency_code: '9',
            due_date: Date::new(2025, 1, 1).unwrap(),
            amount: 1.0,
            free_field: "0".repeat(25),
        };
        assert_eq!(b.barcode(), Err(BoletoError::InvalidBankCode));
    }
    #[test]
    fn fixed_width_records_pad_and_reject_overflow() {
        let mut record = FixedWidthRecord::new(10);
        record.set(1, 3, "001", true, '0').unwrap();
        record.set(4, 7, "ACBR", false, ' ').unwrap();
        assert_eq!(record.render(' ').unwrap(), "001ACBR   ");
        assert_eq!(
            record.set(2, 2, "XX", false, ' '),
            Err(BoletoError::InvalidRecordField)
        );
        assert_eq!(
            record.set(1, 1, "é", false, ' '),
            Err(BoletoError::InvalidRecordField)
        );
        assert_eq!(record.render('é'), Err(BoletoError::InvalidRecordField));
        assert_eq!(
            record.set(9, 4, "FAIL", false, ' '),
            Err(BoletoError::InvalidRecordField)
        );
    }
    #[test]
    fn assembles_cnab_240_with_order_and_fixed_record_width() {
        let mut file = CnabFileBuilder::new(CnabRecordWidth::Cnab240);
        let detail = "D".repeat(240);
        assert_eq!(
            file.push_detail(&detail),
            Err(BoletoError::InvalidCnabOrder)
        );
        file.set_header(&"H".repeat(240)).unwrap();
        file.push_detail(&detail).unwrap();
        assert_eq!(file.detail_count(), 1);
        file.set_trailer(&"T".repeat(240)).unwrap();
        let output = file.finish().unwrap();
        assert_eq!(output.matches("\r\n").count(), 3);
        assert_eq!(output.lines().count(), 3);
    }
    #[test]
    fn banco_brasil_formats_our_number_and_free_field_by_agreement() {
        assert_eq!(
            BancoBrasilLayout::formatar_nosso_numero("1234", "17", "98765").unwrap(),
            "12340098765"
        );
        assert_eq!(
            BancoBrasilLayout::formatar_nosso_numero("12345", "11", "12345").unwrap(),
            "01234512345"
        );
        assert_eq!(
            BancoBrasilLayout::formatar_nosso_numero("1234567", "17", "123456789012").unwrap(),
            "12345673456789012"
        );
        assert_eq!(
            BancoBrasilLayout::formatar_nosso_numero("123456", "18", "12345678901234567").unwrap(),
            "12345678901234567"
        );
        assert_eq!(
            BancoBrasilLayout::digito_nosso_numero("12345678901").unwrap(),
            'X'
        );
        let special = BancoBrasilLayout {
            convenio: "123456".into(),
            nosso_numero_formatado: "12345678901234567".into(),
            agencia: "1234".into(),
            conta: "12345678".into(),
            carteira: "18".into(),
        };
        let title_for_special = Titulo {
            nosso_numero: String::new(),
            numero_documento: String::new(),
            especie: String::new(),
            aceite: false,
            data_documento: None,
            data_processamento: None,
            vencimento: Date::new(2025, 2, 22).unwrap(),
            valor: 1.0,
            carteira: "18".into(),
            instrucoes: vec![],
            pagador: Pagador::default(),
        };
        assert_eq!(
            special.free_field(&title_for_special).unwrap(),
            "1234561234567890123456721"
        );

        let title = Titulo {
            nosso_numero: String::new(),
            numero_documento: String::new(),
            especie: String::new(),
            aceite: false,
            data_documento: None,
            data_processamento: None,
            vencimento: Date::new(2025, 2, 22).unwrap(),
            valor: 1.0,
            carteira: "17".into(),
            instrucoes: vec![],
            pagador: Pagador::default(),
        };
        let regular = BancoBrasilLayout {
            convenio: "1234".into(),
            nosso_numero_formatado: "12340098765".into(),
            agencia: "1234".into(),
            conta: "12345678".into(),
            carteira: "17".into(),
        };
        assert_eq!(
            regular.free_field(&title).unwrap(),
            "1234009876512341234567817"
        );
        let convenio7 = BancoBrasilLayout {
            convenio: "1234567".into(),
            nosso_numero_formatado: "12345673456789012".into(),
            agencia: "1234".into(),
            conta: "12345678".into(),
            carteira: "17".into(),
        };
        assert_eq!(
            convenio7.free_field(&title).unwrap(),
            "0000001234567345678901217"
        );
    }

    #[test]
    fn builds_major_bank_free_fields() {
        let title = Titulo {
            nosso_numero: String::new(),
            numero_documento: String::new(),
            especie: String::new(),
            aceite: false,
            data_documento: None,
            data_processamento: None,
            vencimento: Date::new(2025, 2, 22).unwrap(),
            valor: 1.0,
            carteira: String::new(),
            instrucoes: vec![],
            pagador: Pagador::default(),
        };
        let itau = ItauLayout {
            carteira: "109".into(),
            nosso_numero: "12345678".into(),
            nosso_numero_dv: "5".into(),
            agencia: "1234".into(),
            conta: "12345".into(),
            conta_dv: "6".into(),
        };
        assert_eq!(
            itau.free_field(&title).unwrap(),
            "1091234567851234123456000"
        );
        let bradesco = BradescoLayout {
            agencia: "1234".into(),
            carteira: "09".into(),
            nosso_numero: "12345678901".into(),
            conta: "12345678".into(),
        };
        assert_eq!(
            bradesco.free_field(&title).unwrap(),
            "1234091234567890123456780"
        );
        let santander = SantanderLayout {
            codigo_cedente: "1234567".into(),
            nosso_numero_com_dv: "1234567890123".into(),
            modalidade: "001".into(),
        };
        assert_eq!(
            santander.free_field(&title).unwrap(),
            "9123456712345678901230001"
        );
        let banrisul = BanrisulLayout {
            codigo_emissao: '2',
            agencia: "1234".into(),
            codigo_cedente: "1234567".into(),
            nosso_numero: "12345678".into(),
        };
        let banrisul_field = banrisul.free_field(&title).unwrap();
        assert_eq!(banrisul_field.len(), 25);
        assert!(banrisul_field.bytes().all(|b| b.is_ascii_digit()));
        let abc = AbcBrasilLayout {
            agencia: "1234".into(),
            carteira: "17".into(),
            operacao: "7654321".into(),
            nosso_numero: "1234567890".into(),
        };
        assert_eq!(abc.free_field(&title).unwrap().len(), 25);
        let asaas = AsaasLayout;
        let mut asaas_title = title.clone();
        asaas_title.nosso_numero = "123456789".into();
        asaas_title.carteira = "01".into();
        assert_eq!(
            asaas.free_field(&asaas_title).unwrap(),
            "1110000000000012345678901"
        );
        let bs2 = Bs2Layout {
            codigo_cedente: "1234567890".into(),
            nosso_numero_com_dv: "12345678901".into(),
        };
        assert_eq!(bs2.free_field(&title).unwrap(), "0011234567890123456789018");
        let c6 = C6Layout {
            codigo_cedente: "123456789012".into(),
            nosso_numero: "1234567890".into(),
            carteira: "01".into(),
            codigo_emissao: '4',
        };
        assert_eq!(c6.free_field(&title).unwrap(), "1234567890121234567890014");
        let bb = BancoBrasilLayout {
            convenio: "123456".into(),
            nosso_numero_formatado: "12345678901".into(),
            agencia: "1234".into(),
            conta: "12345678".into(),
            carteira: "17".into(),
        };
        assert_eq!(bb.free_field(&title).unwrap(), "1234567890112341234567817");
        let sicoob = SicoobLayout {
            carteira: "1".into(),
            agencia: "1234".into(),
            codigo_cedente: "1234567".into(),
            nosso_numero_com_dv: "12345678".into(),
            parcela: 2,
            modalidade: "01".into(),
            codigo_transmissao: String::new(),
        };
        assert_eq!(
            sicoob.free_field(&title).unwrap(),
            "1123401123456712345678002"
        );
        let caixa = CaixaLayout {
            codigo_cedente_com_dv: "1234567".into(),
            nosso_numero_formatado: "14123456789012345".into(),
        };
        let field = caixa.free_field(&title).unwrap();
        assert_eq!(field.len(), 25);
        assert!(field.bytes().all(|b| b.is_ascii_digit()));
    }
    #[test]
    fn title_validation_checks_payer_and_cep() {
        let title = Titulo {
            nosso_numero: "123".into(),
            numero_documento: "NF-1".into(),
            especie: "DM".into(),
            aceite: false,
            data_documento: None,
            data_processamento: None,
            vencimento: Date::new(2025, 2, 22).unwrap(),
            valor: 10.0,
            carteira: "17".into(),
            instrucoes: vec![],
            pagador: Pagador {
                nome: "Pessoa".into(),
                documento: "12345678901".into(),
                uf: "SC".into(),
                cep: "89801000".into(),
                ..Default::default()
            },
        };
        assert_eq!(title.validar(), Ok(()));
    }
}

#[cfg(test)]
mod asaas_unit_tests {
    use super::*;

    fn title() -> Titulo {
        Titulo {
            nosso_numero: "123456789".into(),
            numero_documento: "DOC-1".into(),
            especie: "DM".into(),
            aceite: false,
            data_documento: None,
            data_processamento: None,
            vencimento: Date::new(2026, 12, 1).unwrap(),
            valor: 123.45,
            carteira: "01".into(),
            instrucoes: vec![],
            pagador: Pagador {
                nome: "Pagador".into(),
                documento: "12345678901".into(),
                ..Default::default()
            },
        }
    }

    #[test]
    fn all_asaas_unit_methods_and_constructor_metadata_are_ported() {
        let layout = AsaasLayout;
        let title = title();
        assert_eq!(layout.nome(), "ASAAS");
        assert_eq!(layout.bank_code(), "461");
        assert_eq!(layout.digito_banco(), 8);
        assert_eq!(layout.tamanho_maximo_nosso_numero(), 9);
        assert_eq!(layout.tamanho_conta(), 7);
        assert_eq!(layout.tamanho_carteira(), 2);
        assert!(!layout.eh_obrigatorio_agencia_dv());
        assert_eq!(layout.montar_campo_nosso_numero(&title), "123456789");
        assert_eq!(
            layout.montar_campo_codigo_cedente("0001", "000123", "4"),
            "0001 / 123-4"
        );
        assert_eq!(
            layout.montar_campo_codigo_cedente("0001", "0000", "0"),
            "0001 / 0-0"
        );
        assert_eq!(
            layout.campo_livre(&title).unwrap(),
            "1110000000000012345678901"
        );
        assert_eq!(layout.barcode(&title).unwrap().len(), 44);

        let cases = [
            (
                layout.gerar_registro_header_240(1).unwrap_err(),
                "Remessa CNAB240",
            ),
            (
                layout
                    .gerar_registro_header_400(1, &mut Vec::new())
                    .unwrap_err(),
                "Remessa CNAB400",
            ),
            (layout.ler_retorno_240(&[]).unwrap_err(), "Retorno CNAB240"),
            (layout.ler_retorno_400(&[]).unwrap_err(), "Retorno CNAB400"),
        ];
        for (error, operation) in cases {
            assert_eq!(
                error.to_string(),
                format!(
                    "ESSE METODO TACBrBancoAsaas {operation} NÃO ESTÁ IMPLEMENTADO NESSA CLASSE"
                )
            );
        }
    }
}
