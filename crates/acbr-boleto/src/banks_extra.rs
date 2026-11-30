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

/// Banco UY3 (457), cuja unit Delphi herda o layout, CNAB e regras do Bradesco.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Uy3Layout {
    pub agencia: String,
    pub carteira: String,
    pub nosso_numero: String,
    pub conta: String,
}
impl BankLayout for Uy3Layout {
    fn bank_code(&self) -> &str {
        "457"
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

/// QI Tech SCD (329), com cálculo de campo livre herdado do Bradesco.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QiTechLayout {
    pub agencia: String,
    pub carteira: String,
    pub nosso_numero: String,
    pub conta: String,
}
impl QiTechLayout {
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
        assert_eq!(qi.bank_code(), "329");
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
