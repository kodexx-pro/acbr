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
