// SPDX-License-Identifier: LGPL-2.1-or-later
use super::*;

fn digits(value: &str) -> String {
    value.chars().filter(|c| c.is_ascii_digit()).collect()
}

fn tail_field(value: &str, width: usize) -> Result<String, BoletoError> {
    let value = digits(value);
    let suffix = if value.len() > width {
        &value[value.len() - width..]
    } else {
        &value
    };
    numeric_field(suffix, width)
}

fn exact_field(value: &str, width: usize) -> Result<String, BoletoError> {
    numeric_field(value.trim(), width)
}

fn round_ties_even_positive(value: f64) -> f64 {
    let lower = value.floor();
    let fraction = value - lower;
    if (fraction - 0.5).abs() < 1e-9 {
        if (lower as u64) % 2 == 0 {
            lower
        } else {
            lower + 1.0
        }
    } else {
        value.round()
    }
}

/// Campo livre Banco Alfa (025).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlfaLayout {
    pub agencia: String,
    pub carteira: String,
    pub nosso_numero: String,
    pub digito_nosso_numero: String,
    pub conta: String,
    pub conta_dv: String,
}
impl BankLayout for AlfaLayout {
    fn bank_code(&self) -> &str {
        "025"
    }
    fn free_field(&self, _title: &Titulo) -> Result<String, BoletoError> {
        let field = format!(
            "{}{}{}{}{}0",
            exact_field(&self.agencia, 4)?,
            exact_field(&self.carteira, 2)?,
            exact_field(&self.nosso_numero, 10)?,
            exact_field(&self.digito_nosso_numero, 1)?,
            tail_field(&format!("{}{}", self.conta, self.conta_dv), 7)?,
        );
        check_free_field(field)
    }
}

/// Campo livre BTG Pactual (208).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BtgPactualLayout {
    pub agencia: String,
    pub carteira: String,
    pub nosso_numero: String,
    pub conta: String,
}
impl BankLayout for BtgPactualLayout {
    fn bank_code(&self) -> &str {
        "208"
    }
    fn free_field(&self, _title: &Titulo) -> Result<String, BoletoError> {
        let field = format!(
            "{}{}{}{}0",
            exact_field(&self.agencia, 4)?,
            exact_field(&self.carteira, 2)?,
            exact_field(&self.nosso_numero, 11)?,
            tail_field(&self.conta, 7)?,
        );
        check_free_field(field)
    }
}

/// Campo livre Credisan (089), com número de parcela no sufixo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CredisanLayout {
    pub carteira: String,
    pub agencia: String,
    pub modalidade: String,
    pub conta: String,
    pub nosso_numero: String,
    pub parcela: u16,
}
impl BankLayout for CredisanLayout {
    fn bank_code(&self) -> &str {
        "089"
    }
    fn free_field(&self, _title: &Titulo) -> Result<String, BoletoError> {
        if self.parcela > 999 {
            return Err(BoletoError::InvalidFreeField);
        }
        let field = format!(
            "{}{}{}{}{}{:03}",
            exact_field(&self.carteira, 1)?,
            exact_field(&self.agencia, 4)?,
            exact_field(&self.modalidade, 2)?,
            exact_field(&self.conta, 7)?,
            exact_field(&self.nosso_numero, 8)?,
            self.parcela,
        );
        check_free_field(field)
    }
}

/// Campo livre Banco Fibra (224).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FibraLayout {
    pub agencia: String,
    /// Carteira ACBr; D vira 110 e 6 vira 121.
    pub carteira: String,
    pub operacao: String,
    pub nosso_numero: String,
}
impl BankLayout for FibraLayout {
    fn bank_code(&self) -> &str {
        "224"
    }
    fn free_field(&self, _title: &Titulo) -> Result<String, BoletoError> {
        let wallet = match self.carteira.as_str() {
            "D" => "110",
            "6" => "121",
            other => other,
        };
        let body = format!(
            "{}{}{}{}",
            exact_field(&self.agencia, 4)?,
            exact_field(wallet, 3)?,
            // A operação não participa do DV do Fibra, mas faz parte do campo livre.
            exact_field(&self.operacao, 7)?,
            exact_field(&self.nosso_numero, 10)?,
        );
        let dv_base = format!(
            "{}{}{}",
            exact_field(&self.agencia, 4)?,
            exact_field(wallet, 3)?,
            exact_field(&self.nosso_numero, 10)?,
        );
        let dv = modulo10(&dv_base)?.to_string();
        check_free_field(format!("{}{}", body, dv))
    }
}

/// Campo livre Banco Industrial do Brasil (604).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndustrialBrasilLayout {
    pub agencia: String,
    pub carteira: String,
    pub operacao: String,
    pub nosso_numero: String,
}
impl BankLayout for IndustrialBrasilLayout {
    fn bank_code(&self) -> &str {
        "604"
    }
    fn free_field(&self, _title: &Titulo) -> Result<String, BoletoError> {
        let wallet = match self.carteira.as_str() {
            "D" | "4" => "110",
            "6" => "121",
            other => other,
        };
        let body = format!(
            "{}{}{}{}",
            exact_field(&self.agencia, 4)?,
            exact_field(wallet, 3)?,
            exact_field(&self.operacao, 7)?,
            exact_field(&self.nosso_numero, 10)?,
        );
        if !self.agencia.bytes().all(|b| b.is_ascii_digit())
            || !self.carteira.bytes().all(|b| b.is_ascii_digit())
        {
            return Err(BoletoError::InvalidFreeField);
        }
        let dv_base = format!(
            "{}{}{}",
            self.agencia,
            self.carteira,
            exact_field(&self.nosso_numero, 10)?,
        );
        let dv = modulo10(&dv_base)?.to_string();
        check_free_field(format!("{}{}", body, dv))
    }
}

/// Campo livre Pefisa (174); emissão pelo banco usa 3, pelo cedente usa 4.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PefisaLayout {
    pub codigo_cedente: String,
    pub nosso_numero: String,
    pub carteira: String,
    pub emissao_pelo_banco: bool,
}
impl BankLayout for PefisaLayout {
    fn bank_code(&self) -> &str {
        "174"
    }
    fn free_field(&self, _title: &Titulo) -> Result<String, BoletoError> {
        let emission = if self.emissao_pelo_banco { "3" } else { "4" };
        check_free_field(format!(
            "{}{}{}{}",
            exact_field(&self.codigo_cedente, 12)?,
            exact_field(&self.nosso_numero, 10)?,
            exact_field(&self.carteira, 2)?,
            emission,
        ))
    }
}

/// Campo livre Unicred RS (091).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnicredRsLayout {
    pub agencia: String,
    pub conta: String,
    pub conta_dv: String,
    pub nosso_numero: String,
    pub digito_nosso_numero: String,
}
impl BankLayout for UnicredRsLayout {
    fn bank_code(&self) -> &str {
        "091"
    }
    fn free_field(&self, _title: &Titulo) -> Result<String, BoletoError> {
        check_free_field(format!(
            "{}{}{}{}",
            exact_field(&self.agencia, 4)?,
            tail_field(&format!("{}{}", self.conta, self.conta_dv), 10)?,
            exact_field(&self.nosso_numero, 10)?,
            exact_field(&self.digito_nosso_numero, 1)?,
        ))
    }
}

/// Recorte do Unicred SC que herda as regras Unicred RS e altera o campo livre/especie.
/// A unit Pascal declara código bancário 237 para esta variação.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnicredScLayout {
    pub agencia: String,
    /// Carteira completa usada pelo ACBr; o campo livre leva os caracteres 2 e 3.
    pub carteira: String,
    pub nosso_numero: String,
    pub conta: String,
}
impl UnicredScLayout {
    pub fn especie_documento(especie: &str) -> String {
        match especie.trim() {
            "DM" => "01",
            "NP" => "02",
            "NS" => "03",
            "CS" => "04",
            "REC" => "05",
            "LC" => "10",
            "ND" => "11",
            "DS" => "12",
            "OU" => "99",
            other => other,
        }
        .to_owned()
    }
}
impl BankLayout for UnicredScLayout {
    fn bank_code(&self) -> &str {
        "237"
    }
    fn free_field(&self, _title: &Titulo) -> Result<String, BoletoError> {
        let wallet: String = self.carteira.chars().skip(1).take(2).collect();
        let account = digits(&self.conta);
        let account = if account.len() > 7 {
            &account[account.len() - 7..]
        } else {
            &account
        };
        check_free_field(format!(
            "{}{}{}{}0",
            exact_field(&self.agencia, 4)?,
            exact_field(&wallet, 2)?,
            exact_field(&self.nosso_numero, 11)?,
            exact_field(account, 7)?
        ))
    }
}

/// Erros declarados pela unit TACBrBancoCora.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoraError {
    MetodoNaoImplementado(&'static str),
}
impl std::fmt::Display for CoraError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::MetodoNaoImplementado(method) => write!(
                f,
                "ESSE METODO TACBrBancoCora {method} NÃO ESTÁ IMPLEMENTADO NESSA CLASSE"
            ),
        }
    }
}
impl std::error::Error for CoraError {}

/// Port completo da unit `ACBrBancoCora.pas`, incluindo os métodos que a fonte
/// original declara explicitamente como não implementados.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoraLayout {
    pub documento_cedente: String,
    pub agencia: String,
}
impl CoraLayout {
    pub const fn nome(&self) -> &'static str {
        "CORA"
    }
    pub const fn numero_banco(&self) -> u16 {
        403
    }
    pub const fn digito_banco(&self) -> u8 {
        9
    }
    pub const fn tamanho_maximo_nosso_numero(&self) -> usize {
        10
    }
    pub const fn tamanho_carteira(&self) -> usize {
        2
    }

    /// Equivalente a `MontarCampoCodigoCedente` da unit Pascal.
    pub fn campo_codigo_cedente(&self) -> &str {
        &self.agencia
    }

    /// `OnlyCPFCNPJAlphaNum` seguido por `Copy(..., 1, 8)` e pelo nosso número.
    pub fn campo_nosso_numero(&self, title: &Titulo) -> String {
        let doc: String = self
            .documento_cedente
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .collect();
        format!(
            "{}{}",
            doc.chars().take(8).collect::<String>(),
            title.nosso_numero
        )
    }

    /// Campo livre usado pelo código de barras: cinco zeros, campo do nosso número e carteira.
    pub fn campo_livre(&self, title: &Titulo) -> Result<String, BoletoError> {
        let campo_nosso_numero = self.campo_nosso_numero(title);
        if campo_nosso_numero.len() != 18 || !campo_nosso_numero.bytes().all(|b| b.is_ascii_digit())
        {
            return Err(BoletoError::InvalidFreeField);
        }
        check_free_field(format!(
            "00000{}{}{}",
            &campo_nosso_numero[..8],
            numeric_field(&title.nosso_numero, 10)?,
            numeric_field(&title.carteira, 2)?,
        ))
    }

    /// Remessa 240 não existe na unit original; retorna o erro Delphi equivalente.
    pub fn gerar_registro_header_240(&self, _numero_remessa: i32) -> Result<String, CoraError> {
        Err(CoraError::MetodoNaoImplementado("Remessa 240"))
    }
    /// Remessa 400 não existe na unit original; retorna o erro Delphi equivalente.
    pub fn gerar_registro_header_400(
        &self,
        _numero_remessa: i32,
        _remessa: &mut Vec<String>,
    ) -> Result<(), CoraError> {
        Err(CoraError::MetodoNaoImplementado("Remessa 400"))
    }
    /// Leitura de retorno 240 não existe na unit original.
    pub fn ler_retorno_240(&self, _retorno: &[String]) -> Result<(), CoraError> {
        Err(CoraError::MetodoNaoImplementado("Retorno 240"))
    }
    /// Leitura de retorno 400 não existe na unit original.
    pub fn ler_retorno_400(&self, _retorno: &[String]) -> Result<(), CoraError> {
        Err(CoraError::MetodoNaoImplementado("Retorno 400"))
    }
}
impl BankLayout for CoraLayout {
    fn bank_code(&self) -> &str {
        "403"
    }
    fn free_field(&self, title: &Titulo) -> Result<String, BoletoError> {
        self.campo_livre(title)
    }
    fn barcode(&self, title: &Titulo) -> Result<String, BoletoError> {
        if !title.valor.is_finite() || title.valor < 0.0 || title.valor > 99_999_999.99 {
            return Err(BoletoError::InvalidAmount);
        }
        let centavos = round_ties_even_positive(title.valor * 100.0);
        crate::Boleto {
            bank_code: "403".into(),
            currency_code: '9',
            due_date: title.vencimento,
            amount: centavos / 100.0,
            free_field: self.campo_livre(title)?,
        }
        .barcode()
    }
}

/// Variantes de remessa CNAB 400 que substituem o cabeçalho e as colunas 21–37 do detalhe Bradesco.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bradesco400Variant {
    Athena,
    Petra,
    Multiplica,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bradesco400HeaderFields {
    pub codigo_cedente: String,
    pub nome_cedente: String,
    pub parametro_movimento: String,
    pub numero_remessa: i32,
    pub data_geracao: crate::Date,
}

impl Bradesco400Variant {
    /// Gera o detalhe Bradesco e aplica a substituição específica da instituição.
    pub fn gerar_detalhe_400(
        self,
        title: &crate::BradescoCnab400Titulo,
    ) -> Result<String, BoletoError> {
        self.gerar_transacao_400(&title.gerar_detalhe()?)
    }

    /// Gera o registro de transação da variante, que no ACBr adiciona somente o detalhe principal.
    pub fn gerar_registro_transacao_400(
        self,
        title: &crate::BradescoCnab400Titulo,
        registros_anteriores: usize,
    ) -> Result<String, BoletoError> {
        if registros_anteriores >= 999_999 {
            return Err(BoletoError::InvalidCnabRecord);
        }
        let mut title = title.clone();
        title.sequencial = registros_anteriores + 1;
        self.gerar_detalhe_400(&title)
    }

    fn nome_banco(self) -> &'static str {
        match self {
            Self::Athena => "ATHENABANCO",
            Self::Petra => "PETRABANCO",
            Self::Multiplica => "MULTIPLICABANCO",
        }
    }

    pub fn gerar_header_400(self, fields: &Bradesco400HeaderFields) -> Result<String, BoletoError> {
        let date = format!(
            "{:02}{:02}{:02}",
            fields.data_geracao.day,
            fields.data_geracao.month,
            fields.data_geracao.year.rem_euclid(100)
        );
        let header = format!(
            "01REMESSA01{}{}{}237{}{}       {}{:07}{}000001",
            pad_right_chars("COBRANCA", 15, ' '),
            pad_left_chars(&fields.codigo_cedente, 20, '0'),
            pad_right_chars(&fields.nome_cedente, 30, ' '),
            pad_right_chars(self.nome_banco(), 15, ' '),
            date,
            pad_left_chars(&fields.parametro_movimento, 3, ' '),
            fields.numero_remessa,
            " ".repeat(277),
        );
        if header.chars().count() == 400 {
            Ok(header.to_uppercase())
        } else {
            Err(BoletoError::InvalidRecordField)
        }
    }

    pub fn gerar_transacao_400(self, linha_bradesco: &str) -> Result<String, BoletoError> {
        let chars: Vec<char> = linha_bradesco.chars().collect();
        if !linha_bradesco.is_ascii() || !matches!(chars.len(), 400 | 444) {
            return Err(BoletoError::InvalidRecordField);
        }
        let mut result: String = chars[..20].iter().collect();
        result.push_str(&"0".repeat(17));
        result.extend(chars[37..].iter());
        Ok(result.to_uppercase())
    }
}

fn pad_left_chars(value: &str, width: usize, fill: char) -> String {
    let len = value.chars().count();
    if len >= width {
        value.chars().take(width).collect()
    } else {
        format!("{}{}", fill.to_string().repeat(width - len), value)
    }
}
fn pad_right_chars(value: &str, width: usize, fill: char) -> String {
    let len = value.chars().count();
    if len >= width {
        value.chars().take(width).collect()
    } else {
        format!("{}{}", value, fill.to_string().repeat(width - len))
    }
}

/// Banco Pine Bradesco: substitui a identificação do correspondente, a carteira,
/// leitura de retorno, DV e campos do boleto na classe TACBrBancoPine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PineBradescoLayout {
    pub agencia: String,
    pub agencia_digito: String,
    pub conta: String,
    pub conta_digito: String,
    /// `true` quando o cedente emite o título; falso quando o banco emite.
    pub emissao_pelo_cliente: bool,
}
impl PineBradescoLayout {
    pub const NOME: &'static str = "Bradesco";
    pub const CODIGO_BANCO: &'static str = "237";
    pub const DIGITO_BANCO: u8 = 2;
    pub const TAMANHO_MAXIMO_NOSSO_NUMERO: usize = 11;
    pub const TAMANHO_AGENCIA: usize = 4;
    pub const TAMANHO_CONTA: usize = 6;
    pub const TAMANHO_CARTEIRA: usize = 2;
    pub const NUMERO_CORRESPONDENTE: u16 = 643;

    pub fn calcular_carteira(&self) -> &'static str {
        if self.emissao_pelo_cliente {
            "4"
        } else {
            "7"
        }
    }

    /// Equivale ao método herdado e sobrescrito: bloco fixo de 11 zeros,
    /// Nosso Número + DV em 13 posições (quando emissão é do cliente) e 3 espaços.
    pub fn calcular_nosso_numero(
        &self,
        carteira: &str,
        nosso_numero: &str,
    ) -> Result<String, BoletoError> {
        let dv = if self.emissao_pelo_cliente {
            self.calcular_digito_verificador(carteira, nosso_numero)?
        } else {
            '0'
        };
        let body = if self.emissao_pelo_cliente {
            format!("{nosso_numero}{dv}")
        } else {
            String::new()
        };
        Ok(format!("{}{:0>13}   ", "0".repeat(11), body))
    }

    /// O DV usa `ModuloFinal`: resto 1 vira P; nos demais casos retorna DigitoFinal.
    pub fn calcular_digito_verificador(
        &self,
        carteira: &str,
        nosso_numero: &str,
    ) -> Result<char, BoletoError> {
        let value = format!("{carteira}{nosso_numero}");
        if value.is_empty() || !value.bytes().all(|b| b.is_ascii_digit()) {
            return Err(BoletoError::InvalidFreeField);
        }
        let sum: u32 = value
            .bytes()
            .rev()
            .enumerate()
            .map(|(i, b)| u32::from(b - b'0') * (2 + (i as u32 % 6)))
            .sum();
        let remainder = sum % 11;
        if remainder == 1 {
            Ok('P')
        } else {
            let digit = if remainder < 2 { 0 } else { 11 - remainder };
            Ok(char::from(b'0' + digit as u8))
        }
    }

    pub fn montar_campo_nosso_numero(
        &self,
        carteira: &str,
        nosso_numero: &str,
    ) -> Result<String, BoletoError> {
        Ok(format!(
            "{carteira}/{nosso_numero}-{}",
            self.calcular_digito_verificador(carteira, nosso_numero)?
        ))
    }

    pub fn montar_campo_codigo_cedente(&self) -> String {
        format!(
            "{}-{}/{}-{}",
            self.agencia, self.agencia_digito, self.conta, self.conta_digito
        )
    }

    /// Pine lê o número nas colunas 63–72 e, para o Bradesco, também o
    /// correspondente nas colunas 95–105.
    pub fn ler_nosso_numero(&self, linha: &str) -> (String, String) {
        (
            copy_pascal_bytes(linha, 62, 10),
            copy_pascal_bytes(linha, 94, Self::TAMANHO_MAXIMO_NOSSO_NUMERO),
        )
    }

    fn campo_livre(&self, title: &Titulo) -> Result<String, BoletoError> {
        let agencia: String = self.agencia.chars().filter(char::is_ascii_digit).collect();
        let conta: String = self.conta.chars().filter(char::is_ascii_digit).collect();
        let conta_suffix = if conta.len() > 7 {
            &conta[conta.len() - 7..]
        } else {
            &conta
        };
        let field = format!(
            "{}{}{}{}0",
            numeric_field(&agencia, Self::TAMANHO_AGENCIA)?,
            title.carteira,
            title.nosso_numero,
            numeric_field(conta_suffix, 7)?
        );
        if field.len() == 25 && field.bytes().all(|b| b.is_ascii_digit()) {
            Ok(field)
        } else {
            Err(BoletoError::InvalidFreeField)
        }
    }

    pub fn montar_codigo_barras(&self, title: &Titulo) -> Result<String, BoletoError> {
        if !title.valor.is_finite() || title.valor < 0.0 || title.valor > 99_999_999.99 {
            return Err(BoletoError::InvalidAmount);
        }
        let free = self.campo_livre(title)?;
        let cents = round_ties_even_positive(title.valor * 100.0) as u64;
        let first = format!(
            "{}9{}{:010}{}",
            Self::CODIGO_BANCO,
            fator_vencimento(title.vencimento),
            cents,
            free
        );
        let dv = super::modulo11_barcode(&first)?;
        Ok(format!(
            "{}{}{}",
            &first[..4],
            char::from(b'0' + dv),
            &first[4..]
        ))
    }
}
impl BankLayout for PineBradescoLayout {
    fn bank_code(&self) -> &str {
        Self::CODIGO_BANCO
    }
    fn free_field(&self, title: &Titulo) -> Result<String, BoletoError> {
        self.campo_livre(title)
    }
    fn barcode(&self, title: &Titulo) -> Result<String, BoletoError> {
        self.montar_codigo_barras(title)
    }
}

fn copy_pascal_bytes(value: &str, start: usize, length: usize) -> String {
    let bytes = value.as_bytes();
    if start >= bytes.len() {
        return String::new();
    }
    let end = start.saturating_add(length).min(bytes.len());
    String::from_utf8_lossy(&bytes[start..end]).into_owned()
}

/// Banco UY3 (457), cuja unit Delphi herda o layout, CNAB e regras do Bradesco.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Uy3Layout {
    pub agencia: String,
    pub carteira: String,
    pub nosso_numero: String,
    pub conta: String,
}
impl Uy3Layout {
    pub const DIGITO: u8 = 2;
    pub const NOME: &'static str = "UY3";
    pub const CODIGO_BANCO: &'static str = "457";
    pub const TAMANHO_MAXIMO_NOSSO_NUMERO: usize = 11;

    /// Os métodos operacionais da classe Delphi são herdados de TACBrBancoBradesco.
    pub fn campo_livre(&self, title: &Titulo) -> Result<String, BoletoError> {
        BradescoLayout {
            agencia: self.agencia.clone(),
            carteira: self.carteira.clone(),
            nosso_numero: self.nosso_numero.clone(),
            conta: self.conta.clone(),
        }
        .free_field(title)
    }
}
impl BankLayout for Uy3Layout {
    fn bank_code(&self) -> &str {
        Self::CODIGO_BANCO
    }
    fn free_field(&self, title: &Titulo) -> Result<String, BoletoError> {
        self.campo_livre(title)
    }
}

/// QI Tech SCD (329), com cálculo de campo livre herdado do Bradesco.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QiTechLayout {
    pub agencia: String,
    pub carteira: String,
    pub nosso_numero: String,
    pub conta: String,
}
impl QiTechLayout {
    pub const NOME: &'static str = "QI SCD";
    pub const TAMANHO_MAXIMO_NOSSO_NUMERO: usize = 11;

    pub const fn nome(&self) -> &'static str {
        Self::NOME
    }
    pub const fn tamanho_maximo_nosso_numero(&self) -> usize {
        Self::TAMANHO_MAXIMO_NOSSO_NUMERO
    }
    pub const fn digito_banco(&self) -> u8 {
        2
    }
    pub const fn tamanho_agencia(&self) -> usize {
        4
    }
    pub const fn tamanho_conta(&self) -> usize {
        7
    }
    pub const fn tamanho_carteira(&self) -> usize {
        2
    }
    pub const fn faixa_multiplicador_dv(&self) -> (u8, u8) {
        (0, 7)
    }
    pub const fn codigo_parametro_movimento(&self) -> &'static str {
        "MX"
    }
    pub const fn local_pagamento(&self) -> &'static str {
        "Pagável preferencialmente na QI SCD"
    }

    /// Aplica as substituições de marca feitas pela unit após consultar os motivos herdados.
    pub fn ajustar_descricao_rejeicao(descricao: &str) -> String {
        replace_ascii_case_insensitive(
            &replace_ascii_case_insensitive(descricao, "Bradesco Expresso", "QI Tech"),
            "Bradesco",
            "QI Tech",
        )
    }
}
impl BankLayout for QiTechLayout {
    fn bank_code(&self) -> &str {
        "329"
    }
    fn free_field(&self, title: &Titulo) -> Result<String, BoletoError> {
        BradescoLayout {
            agencia: self.agencia.clone(),
            carteira: self.carteira.clone(),
            nosso_numero: self.nosso_numero.clone(),
            conta: self.conta.clone(),
        }
        .free_field(title)
    }
}

fn replace_ascii_case_insensitive(input: &str, pattern: &str, replacement: &str) -> String {
    let lower = input.to_ascii_lowercase();
    let pattern_lower = pattern.to_ascii_lowercase();
    let mut output = String::with_capacity(input.len());
    let mut cursor = 0;
    while let Some(offset) = lower[cursor..].find(&pattern_lower) {
        let start = cursor + offset;
        let end = start + pattern.len();
        output.push_str(&input[cursor..start]);
        output.push_str(replacement);
        cursor = end;
    }
    output.push_str(&input[cursor..]);
    output
}

/// Campo livre Vórtx (310); o dígito calculado pela unit não integra o campo de 25 posições.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VortxLayout {
    pub agencia: String,
    pub conta: String,
    pub conta_dv: String,
    pub nosso_numero: String,
}
impl BankLayout for VortxLayout {
    fn bank_code(&self) -> &str {
        "310"
    }
    fn free_field(&self, _title: &Titulo) -> Result<String, BoletoError> {
        check_free_field(format!(
            "{}{}{}",
            exact_field(&self.agencia, 4)?,
            exact_field(&format!("{}{}", self.conta, self.conta_dv), 10)?,
            exact_field(&self.nosso_numero, 11)?,
        ))
    }
}

fn check_free_field(field: String) -> Result<String, BoletoError> {
    if field.len() == 25 && field.bytes().all(|b| b.is_ascii_digit()) {
        Ok(field)
    } else {
        Err(BoletoError::InvalidFreeField)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn title() -> Titulo {
        Titulo {
            nosso_numero: String::new(),
            numero_documento: String::new(),
            especie: String::new(),
            aceite: false,
            data_documento: None,
            data_processamento: None,
            vencimento: Date::new(2026, 1, 1).unwrap(),
            valor: 1.0,
            carteira: String::new(),
            instrucoes: vec![],
            pagador: Pagador::default(),
        }
    }

    #[test]
    fn unicred_sc_uses_bradesco_code_and_overrides_species_mapping() {
        let t = title();
        let layout = UnicredScLayout {
            agencia: "1234".into(),
            carteira: "123".into(),
            nosso_numero: "12345678901".into(),
            conta: "12345678".into(),
        };
        assert_eq!(layout.bank_code(), "237");
        assert_eq!(layout.free_field(&t).unwrap(), "1234231234567890123456780");
        assert_eq!(UnicredScLayout::especie_documento("DM"), "01");
        assert_eq!(UnicredScLayout::especie_documento(" ou "), "ou");
        assert_eq!(UnicredScLayout::especie_documento("XX"), "XX");
        assert_eq!(UnicredScLayout::especie_documento(""), "");
    }

    #[test]
    fn bradesco_derivatives_keep_bank_identity_and_qi_metadata() {
        let title = title();
        let params = ("1234", "17", "12345678901", "1234567");
        let bradesco = BradescoLayout {
            agencia: params.0.into(),
            carteira: params.1.into(),
            nosso_numero: params.2.into(),
            conta: params.3.into(),
        };
        let uy3 = Uy3Layout {
            agencia: params.0.into(),
            carteira: params.1.into(),
            nosso_numero: params.2.into(),
            conta: params.3.into(),
        };
        let qi = QiTechLayout {
            agencia: params.0.into(),
            carteira: params.1.into(),
            nosso_numero: params.2.into(),
            conta: params.3.into(),
        };
        assert_eq!(
            bradesco.free_field(&title).unwrap(),
            uy3.free_field(&title).unwrap()
        );
        assert_eq!(
            bradesco.free_field(&title).unwrap(),
            qi.free_field(&title).unwrap()
        );
        assert_eq!(uy3.bank_code(), "457");
        assert_eq!(Uy3Layout::DIGITO, 2);
        assert_eq!(Uy3Layout::NOME, "UY3");
        assert_eq!(Uy3Layout::TAMANHO_MAXIMO_NOSSO_NUMERO, 11);
        assert_eq!(qi.bank_code(), "329");
        assert_eq!(qi.nome(), "QI SCD");
        assert_eq!(qi.tamanho_maximo_nosso_numero(), 11);
        assert_eq!(qi.digito_banco(), 2);
        assert_eq!(qi.tamanho_agencia(), 4);
        assert_eq!(qi.tamanho_conta(), 7);
        assert_eq!(qi.tamanho_carteira(), 2);
        assert_eq!(qi.faixa_multiplicador_dv(), (0, 7));
        assert_eq!(qi.codigo_parametro_movimento(), "MX");
        assert_eq!(qi.local_pagamento(), "Pagável preferencialmente na QI SCD");
        assert_eq!(
            QiTechLayout::ajustar_descricao_rejeicao("Bradesco Expresso / BRADESCO"),
            "QI Tech / QI Tech"
        );
    }

    #[test]
    fn ports_cora_unit_methods_and_declared_unsupported_operations() {
        let mut t = title();
        t.nosso_numero = "1234567890".into();
        t.carteira = "17".into();
        let layout = CoraLayout {
            documento_cedente: "12.345.678/0001-90".into(),
            agencia: "0001".into(),
        };
        assert_eq!(layout.nome(), "CORA");
        assert_eq!(layout.bank_code(), "403");
        assert_eq!(layout.numero_banco(), 403);
        assert_eq!(layout.digito_banco(), 9);
        assert_eq!(layout.tamanho_maximo_nosso_numero(), 10);
        assert_eq!(layout.tamanho_carteira(), 2);
        assert_eq!(layout.campo_codigo_cedente(), "0001");
        assert_eq!(layout.campo_nosso_numero(&t), "123456781234567890");
        assert_eq!(layout.campo_livre(&t).unwrap(), "0000012345678123456789017");
        assert_eq!(
            layout.free_field(&t).unwrap(),
            layout.campo_livre(&t).unwrap()
        );
        assert_eq!(layout.barcode(&t).unwrap().len(), 44);
        t.valor = 1.005;
        let tied_barcode = layout.barcode(&t).unwrap();
        assert_eq!(&tied_barcode[9..19], "0000000100");
        t.valor = 1.015;
        let tied_barcode = layout.barcode(&t).unwrap();
        assert_eq!(&tied_barcode[9..19], "0000000102");
        t.valor = 123.45;

        let alpha_doc = CoraLayout {
            documento_cedente: "AB.123.456/0001-90".into(),
            agencia: "A1".into(),
        };
        assert_eq!(alpha_doc.campo_nosso_numero(&t), "AB1234561234567890");
        assert_eq!(
            alpha_doc.campo_livre(&t),
            Err(BoletoError::InvalidFreeField)
        );

        let mut remessa = Vec::new();
        let expected = [
            (
                layout.gerar_registro_header_240(1).unwrap_err(),
                "Remessa 240",
            ),
            (
                layout
                    .gerar_registro_header_400(1, &mut remessa)
                    .unwrap_err(),
                "Remessa 400",
            ),
            (layout.ler_retorno_240(&[]).unwrap_err(), "Retorno 240"),
            (layout.ler_retorno_400(&[]).unwrap_err(), "Retorno 400"),
        ];
        for (error, operation) in expected {
            assert_eq!(error, CoraError::MetodoNaoImplementado(operation));
            assert_eq!(
                error.to_string(),
                format!(
                    "ESSE METODO TACBrBancoCora {operation} NÃO ESTÁ IMPLEMENTADO NESSA CLASSE"
                )
            );
        }
    }

    #[test]
    fn builds_eight_additional_bank_free_fields_from_acbr_formulas() {
        let t = title();
        let layouts: Vec<Box<dyn BankLayout>> = vec![
            Box::new(AlfaLayout {
                agencia: "1234".into(),
                carteira: "17".into(),
                nosso_numero: "1234567890".into(),
                digito_nosso_numero: "5".into(),
                conta: "123456".into(),
                conta_dv: "7".into(),
            }),
            Box::new(BtgPactualLayout {
                agencia: "1234".into(),
                carteira: "17".into(),
                nosso_numero: "12345678901".into(),
                conta: "12345678".into(),
            }),
            Box::new(CredisanLayout {
                carteira: "1".into(),
                agencia: "1234".into(),
                modalidade: "12".into(),
                conta: "1234567".into(),
                nosso_numero: "12345678".into(),
                parcela: 9,
            }),
            Box::new(FibraLayout {
                agencia: "1234".into(),
                carteira: "D".into(),
                operacao: "1234567".into(),
                nosso_numero: "1234567890".into(),
            }),
            Box::new(IndustrialBrasilLayout {
                agencia: "1234".into(),
                carteira: "110".into(),
                operacao: "1234567".into(),
                nosso_numero: "1234567890".into(),
            }),
            Box::new(PefisaLayout {
                codigo_cedente: "123456789012".into(),
                nosso_numero: "1234567890".into(),
                carteira: "17".into(),
                emissao_pelo_banco: true,
            }),
            Box::new(UnicredRsLayout {
                agencia: "1234".into(),
                conta: "123456789".into(),
                conta_dv: "0".into(),
                nosso_numero: "1234567890".into(),
                digito_nosso_numero: "5".into(),
            }),
            Box::new(VortxLayout {
                agencia: "1234".into(),
                conta: "123456789".into(),
                conta_dv: "0".into(),
                nosso_numero: "12345678901".into(),
            }),
        ];
        for layout in layouts {
            assert_eq!(layout.free_field(&t).unwrap().len(), 25);
        }
        assert_eq!(
            AlfaLayout {
                agencia: "1234".into(),
                carteira: "17".into(),
                nosso_numero: "1234567890".into(),
                digito_nosso_numero: "5".into(),
                conta: "123456".into(),
                conta_dv: "7".into()
            }
            .free_field(&t)
            .unwrap(),
            "1234171234567890512345670"
        );
        assert_eq!(
            CredisanLayout {
                carteira: "1".into(),
                agencia: "1234".into(),
                modalidade: "12".into(),
                conta: "1234567".into(),
                nosso_numero: "12345678".into(),
                parcela: 9
            }
            .free_field(&t)
            .unwrap(),
            "1123412123456712345678009"
        );
        assert_eq!(
            PefisaLayout {
                codigo_cedente: "123456789012".into(),
                nosso_numero: "1234567890".into(),
                carteira: "17".into(),
                emissao_pelo_banco: true
            }
            .free_field(&t)
            .unwrap(),
            "1234567890121234567890173"
        );
    }
}

/// Banco Pense Bank (001), conforme ACBrBancoPenseBank, que herda as regras
/// de convênio/nosso número do Banco do Brasil e substitui os campos impressos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PenseBankLayout {
    pub convenio: String,
    pub agencia: String,
    pub conta: String,
    pub carteira: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PenseBankError {
    MissingAgreement,
    MissingWallet,
    InvalidAmount,
    InvalidFreeField,
    InvalidBarcode,
}

impl fmt::Display for PenseBankError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for PenseBankError {}

impl PenseBankLayout {
    pub const DIGITO: u8 = 9;
    pub const NOME: &'static str = "Pense Bank";
    pub const CODIGO_BANCO: &'static str = "001";
    pub const TAMANHO_MAXIMO_NOSSO_NUMERO: usize = 0;
    pub const TAMANHO_CONTA: usize = 12;
    pub const TAMANHO_AGENCIA: usize = 4;
    pub const TAMANHO_CARTEIRA: usize = 2;
    pub const CODIGOS_MORA_ACEITOS: &'static str = "0123";

    /// Equivale a `CalcularTamMaximoNossoNumero` herdado de `ACBrBancoBrasil`.
    pub fn tamanho_maximo_nosso_numero(
        &self,
        carteira: &str,
        nosso_numero: &str,
    ) -> Result<usize, PenseBankError> {
        let convenio = self.convenio.trim();
        let carteira = carteira.trim();
        if convenio.is_empty() {
            return Err(PenseBankError::MissingAgreement);
        }
        if carteira.is_empty() {
            return Err(PenseBankError::MissingWallet);
        }
        let convenio_len = convenio.len();
        if nosso_numero.trim().len() > 10
            && ((convenio_len == 6 && matches!(carteira, "16" | "18"))
                || (convenio_len == 7 && matches!(carteira, "17" | "18")))
        {
            Ok(17)
        } else if convenio_len <= 4 {
            Ok(7)
        } else if (convenio_len > 4 && convenio_len < 6)
            || (convenio_len == 6 && matches!(carteira, "12" | "15" | "17" | "18"))
        {
            Ok(5)
        } else if convenio_len == 6 {
            Ok(11)
        } else if convenio_len == 7 {
            Ok(10)
        } else {
            Ok(10)
        }
    }

    /// Equivale ao `FormataNossoNumero` do BB, com o prefixo adicional `000` do Pense.
    pub fn formatar_nosso_numero(
        &self,
        carteira: &str,
        nosso_numero: &str,
    ) -> Result<String, PenseBankError> {
        let convenio = self.convenio.as_str();
        let max = self.tamanho_maximo_nosso_numero(carteira, nosso_numero)?;
        let formatted = if matches!(carteira, "16" | "18") && convenio.len() == 6 && max == 17 {
            pad_left(nosso_numero, 17)
        } else if convenio.len() <= 4 {
            format!("{}{}", pad_left(convenio, 4), pad_left(nosso_numero, 7))
        } else if convenio.len() <= 6 {
            format!("{}{}", pad_left(convenio, 6), pad_left(nosso_numero, 5))
        } else {
            let suffix = if nosso_numero.len() > 10 {
                &nosso_numero[nosso_numero.len() - 10..]
            } else {
                nosso_numero
            };
            format!("{}{}", pad_left(convenio, 7), suffix)
        };
        Ok(format!("000{formatted}"))
    }

    /// DV módulo 11 do nosso número, herdado do Banco do Brasil.
    pub fn digito_nosso_numero(
        &self,
        carteira: &str,
        nosso_numero: &str,
    ) -> Result<char, PenseBankError> {
        let formatted = self.formatar_nosso_numero(carteira, nosso_numero)?;
        let sum: u32 = formatted
            .bytes()
            .rev()
            .enumerate()
            .map(|(i, b)| {
                let weight = 2 + (i % 8) as u32;
                u32::from(b.saturating_sub(b'0')) * weight
            })
            .sum();
        // TACBrBancoBrasil devolve Modulo.ModuloFinal (o resto), não DigitoFinal.
        let remainder = sum % 11;
        Ok(if remainder >= 10 {
            'X'
        } else {
            char::from(b'0' + remainder as u8)
        })
    }

    /// Campo impresso do nosso número (`000` + campo BB, incluindo DV quando aplicável).
    pub fn montar_campo_nosso_numero(
        &self,
        carteira: &str,
        nosso_numero: &str,
    ) -> Result<String, PenseBankError> {
        let formatted = self.formatar_nosso_numero(carteira, nosso_numero)?;
        let max = self.tamanho_maximo_nosso_numero(carteira, nosso_numero)?;
        if (self.convenio.len() == 6 && max == 17) || self.convenio.len() == 7 {
            Ok(formatted)
        } else {
            Ok(format!(
                "{formatted}-{}",
                self.digito_nosso_numero(carteira, nosso_numero)?
            ))
        }
    }

    pub fn montar_campo_carteira(&self) -> &str {
        &self.carteira
    }

    /// Repete `Trim(Agencia) + '/' + IntToStr(StrToIntDef(Conta, 0))` da unit Delphi.
    pub fn montar_campo_codigo_cedente(&self) -> String {
        let conta = self.conta.trim().parse::<i32>().unwrap_or(0);
        format!("{}/{}", self.agencia.trim(), conta)
    }

    fn free_field_for(&self, title: &Titulo) -> Result<String, PenseBankError> {
        let formatted = self.formatar_nosso_numero(&title.carteira, &title.nosso_numero)?;
        let nn = &formatted[3..]; // `Copy(ANossoNumero, 4, ...)` do Pascal.
        let max = self.tamanho_maximo_nosso_numero(&title.carteira, &title.nosso_numero)?;
        let field = if matches!(title.carteira.as_str(), "16" | "18")
            && self.convenio.len() == 6
            && max == 17
        {
            format!("{}{}21", self.convenio, nn)
        } else {
            format!(
                "{}{}{}{}{}",
                if self.convenio.len() == 7 {
                    "000000"
                } else {
                    ""
                },
                nn,
                if self.convenio.len() < 7 {
                    numeric_field(&digits(&self.agencia), 4)
                        .map_err(|_| PenseBankError::InvalidFreeField)?
                } else {
                    String::new()
                },
                if self.convenio.len() < 7 {
                    let account = digits(&self.conta).parse::<i32>().unwrap_or(0);
                    format!("{account:08}")
                } else {
                    String::new()
                },
                title.carteira,
            )
        };
        if field.len() != 25 || !field.bytes().all(|b| b.is_ascii_digit()) {
            return Err(PenseBankError::InvalidFreeField);
        }
        Ok(field)
    }

    /// Código de barras com DV FEBRABAN, arredondando centavos como `Math.Round` do Delphi.
    pub fn montar_codigo_barras(&self, title: &Titulo) -> Result<String, PenseBankError> {
        if !title.valor.is_finite() || title.valor < 0.0 || title.valor > 99_999_999.99 {
            return Err(PenseBankError::InvalidAmount);
        }
        let free = self.free_field_for(title)?;
        let cents = round_ties_even_positive(title.valor * 100.0) as u64;
        if cents > 9_999_999_999 {
            return Err(PenseBankError::InvalidAmount);
        }
        let first = format!(
            "{}9{}{:010}{}",
            Self::CODIGO_BANCO,
            fator_vencimento(title.vencimento),
            cents,
            free
        );
        let dv = super::modulo11_barcode(&first).map_err(|_| PenseBankError::InvalidBarcode)?;
        Ok(format!(
            "{}{}{}",
            &first[..4],
            char::from(b'0' + dv),
            &first[4..]
        ))
    }
}

impl BankLayout for PenseBankLayout {
    fn bank_code(&self) -> &str {
        Self::CODIGO_BANCO
    }
    fn free_field(&self, title: &Titulo) -> Result<String, BoletoError> {
        self.free_field_for(title)
            .map_err(|_| BoletoError::InvalidFreeField)
    }
    fn barcode(&self, title: &Titulo) -> Result<String, BoletoError> {
        self.montar_codigo_barras(title)
            .map_err(|error| match error {
                PenseBankError::InvalidBarcode => BoletoError::InvalidBarcode,
                _ => BoletoError::InvalidFreeField,
            })
    }
}

fn pad_left(value: &str, width: usize) -> String {
    if value.len() >= width {
        value.to_owned()
    } else {
        format!("{:0>width$}", value, width = width)
    }
}

#[cfg(test)]
mod pense_bank_tests {
    use super::*;
    use crate::{Date, Pagador};

    fn layout(convenio: &str, carteira: &str) -> PenseBankLayout {
        PenseBankLayout {
            convenio: convenio.into(),
            agencia: "1234".into(),
            conta: "00123456".into(),
            carteira: carteira.into(),
        }
    }
    fn title(carteira: &str, nn: &str) -> Titulo {
        Titulo {
            nosso_numero: nn.into(),
            numero_documento: "DOC-1".into(),
            especie: "DM".into(),
            aceite: false,
            data_documento: None,
            data_processamento: None,
            vencimento: Date::new(2026, 12, 1).unwrap(),
            valor: 123.455,
            carteira: carteira.into(),
            instrucoes: vec![],
            pagador: Pagador {
                nome: "Pagador".into(),
                documento: "12345678901".into(),
                ..Default::default()
            },
        }
    }

    #[test]
    fn metadata_and_printed_fields_match_source_unit() {
        let l = layout("123", "17");
        assert_eq!(l.bank_code(), "001");
        assert_eq!(l.montar_campo_carteira(), "17");
        assert_eq!(l.montar_campo_codigo_cedente(), "1234/123456");
        assert_eq!(
            l.montar_campo_nosso_numero("17", "42").unwrap(),
            "00001230000042-6"
        );
    }

    #[test]
    fn all_agreement_width_rules_format_and_build_44_digit_barcode() {
        for (agreement, wallet, nn) in [
            ("1234", "17", "8"),
            ("12345", "12", "8"),
            ("123456", "11", "8"),
            ("1234567", "17", "1234567890"),
        ] {
            let l = layout(agreement, wallet);
            let title = title(wallet, nn);
            assert_eq!(
                l.formatar_nosso_numero(wallet, nn).unwrap().len(),
                3 + if agreement.len() <= 4 {
                    11
                } else if agreement.len() <= 6 {
                    11
                } else {
                    17
                }
            );
            assert_eq!(l.montar_codigo_barras(&title).unwrap().len(), 44);
        }
    }

    #[test]
    fn special_long_number_wallets_16_and_18_use_17_digit_free_field() {
        for wallet in ["16", "18"] {
            let l = layout("123456", wallet);
            let title = title(wallet, "1234567890123");
            assert_eq!(
                l.tamanho_maximo_nosso_numero(wallet, &title.nosso_numero),
                Ok(17)
            );
            assert_eq!(l.montar_codigo_barras(&title).unwrap().len(), 44);
        }
    }

    #[test]
    fn inherited_bb_dv_returns_modulo_remainder_and_x_for_ten() {
        let l = layout("1", "17");
        assert_eq!(l.digito_nosso_numero("17", "42"), Ok('3'));
        assert_eq!(l.digito_nosso_numero("17", "6"), Ok('X'));
    }

    #[test]
    fn amount_rounding_matches_delphi_bankers_rounding() {
        let l = layout("1234", "17");
        let mut t = title("17", "8");
        t.valor = 123.445;
        let barcode = l.montar_codigo_barras(&t).unwrap();
        assert_eq!(&barcode[9..19], "0000012344");
        assert!(crate::validar_codigo_barras(&barcode).unwrap());
    }

    #[test]
    fn constructor_metadata_matches_pense_bank_unit() {
        assert_eq!(PenseBankLayout::DIGITO, 9);
        assert_eq!(PenseBankLayout::NOME, "Pense Bank");
        assert_eq!(PenseBankLayout::TAMANHO_MAXIMO_NOSSO_NUMERO, 0);
        assert_eq!(PenseBankLayout::TAMANHO_CONTA, 12);
        assert_eq!(PenseBankLayout::TAMANHO_AGENCIA, 4);
        assert_eq!(PenseBankLayout::TAMANHO_CARTEIRA, 2);
        assert_eq!(PenseBankLayout::CODIGOS_MORA_ACEITOS, "0123");
    }

    #[test]
    fn agreement_and_wallet_requirements_are_reported() {
        assert_eq!(
            layout("", "17").tamanho_maximo_nosso_numero("17", "1"),
            Err(PenseBankError::MissingAgreement)
        );
        assert_eq!(
            layout("1234", "").tamanho_maximo_nosso_numero("", "1"),
            Err(PenseBankError::MissingWallet)
        );
    }
}

#[cfg(test)]
mod pine_bradesco_tests {
    use super::*;
    use crate::{Date, Pagador};

    fn layout(client_emits: bool) -> PineBradescoLayout {
        PineBradescoLayout {
            agencia: "1234".into(),
            agencia_digito: "5".into(),
            conta: "123456".into(),
            conta_digito: "7".into(),
            emissao_pelo_cliente: client_emits,
        }
    }
    fn title(carteira: &str, nosso_numero: &str) -> Titulo {
        Titulo {
            nosso_numero: nosso_numero.into(),
            numero_documento: "DOC-1".into(),
            especie: "DM".into(),
            aceite: false,
            data_documento: None,
            data_processamento: None,
            vencimento: Date::new(2026, 12, 1).unwrap(),
            valor: 123.45,
            carteira: carteira.into(),
            instrucoes: vec![],
            pagador: Pagador {
                nome: "Pagador".into(),
                documento: "12345678901".into(),
                ..Default::default()
            },
        }
    }

    #[test]
    fn pine_bradesco_constructor_and_fields_match_source_unit() {
        let bank = layout(true);
        assert_eq!(PineBradescoLayout::NOME, "Bradesco");
        assert_eq!(bank.bank_code(), "237");
        assert_eq!(PineBradescoLayout::DIGITO_BANCO, 2);
        assert_eq!(PineBradescoLayout::TAMANHO_MAXIMO_NOSSO_NUMERO, 11);
        assert_eq!(PineBradescoLayout::TAMANHO_AGENCIA, 4);
        assert_eq!(PineBradescoLayout::TAMANHO_CONTA, 6);
        assert_eq!(PineBradescoLayout::TAMANHO_CARTEIRA, 2);
        assert_eq!(PineBradescoLayout::NUMERO_CORRESPONDENTE, 643);
        assert_eq!(bank.calcular_carteira(), "4");
        assert_eq!(layout(false).calcular_carteira(), "7");
        assert_eq!(bank.montar_campo_codigo_cedente(), "1234-5/123456-7");
        let formatted = bank
            .calcular_nosso_numero(bank.calcular_carteira(), "12345678901")
            .unwrap();
        assert_eq!(formatted.len(), 27);
        assert!(formatted.starts_with("00000000000"));
        assert!(formatted.ends_with("   "));
    }

    #[test]
    fn pine_bradesco_dv_fields_barcode_and_correspondent_return_match_source() {
        let bank = layout(true);
        let title = title("04", "12345678901");
        assert_eq!(
            bank.montar_campo_nosso_numero("04", "12345678901").unwrap(),
            format!(
                "04/12345678901-{}",
                bank.calcular_digito_verificador("04", "12345678901")
                    .unwrap()
            )
        );
        let barcode = bank.montar_codigo_barras(&title).unwrap();
        assert_eq!(barcode.len(), 44);
        assert!(crate::validar_codigo_barras(&barcode).unwrap());
        assert_eq!(bank.free_field(&title).unwrap().len(), 25);

        let mut line = vec![b' '; 110];
        line[62..72].copy_from_slice(b"0123456789");
        line[94..105].copy_from_slice(b"98765432101");
        let line = String::from_utf8(line).unwrap();
        assert_eq!(
            bank.ler_nosso_numero(&line),
            ("0123456789".into(), "98765432101".into())
        );
    }

    #[test]
    fn pine_bradesco_dv_returns_p_when_modulo_remainder_is_one() {
        let bank = layout(true);
        let nosso_numero = (0..10000)
            .map(|i| format!("{i}"))
            .find(|nn| bank.calcular_digito_verificador("04", nn) == Ok('P'))
            .unwrap();
        assert_eq!(
            bank.calcular_digito_verificador("04", &nosso_numero),
            Ok('P')
        );
    }
}

#[cfg(test)]
mod bradesco_400_variant_tests {
    use super::*;
    use crate::Date;

    #[test]
    fn variant_headers_are_complete_400_character_records() {
        let fields = Bradesco400HeaderFields {
            codigo_cedente: "12345".into(),
            nome_cedente: "Empresa".into(),
            parametro_movimento: "MX".into(),
            numero_remessa: 42,
            data_geracao: Date::new(2026, 11, 30).unwrap(),
        };
        let cases = [
            (Bradesco400Variant::Athena, "ATHENABANCO"),
            (Bradesco400Variant::Petra, "PETRABANCO"),
            (Bradesco400Variant::Multiplica, "MULTIPLICABANCO"),
        ];
        for (variant, bank_name) in cases {
            let header = variant.gerar_header_400(&fields).unwrap();
            assert_eq!(header.len(), 400);
            assert!(header.starts_with("01REMESSA01COBRANCA"));
            assert!(header.contains(bank_name));
            assert!(header.contains("301126"));
            assert!(header.ends_with("000001"));
        }
    }

    #[test]
    fn variant_detail_replaces_exactly_columns_21_through_37() {
        let source = "x".repeat(444);
        for variant in [
            Bradesco400Variant::Athena,
            Bradesco400Variant::Petra,
            Bradesco400Variant::Multiplica,
        ] {
            let row = variant.gerar_transacao_400(&source).unwrap();
            assert_eq!(row.len(), source.len());
            assert_eq!(&row[..20], &"X".repeat(20));
            assert_eq!(&row[20..37], &"0".repeat(17));
            assert_eq!(&row[37..], &"X".repeat(444 - 37));
        }
        assert_eq!(
            Bradesco400Variant::Athena.gerar_transacao_400("short"),
            Err(BoletoError::InvalidRecordField)
        );
    }
}
