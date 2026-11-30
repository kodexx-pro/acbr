//! Registro da cobertura bancária no espelho ACBr `trunk2`.
//!
//! `BankUnitStatus` descreve o port específico declarado por cada unit. Não
//! implica paridade das classes-base herdadas nem homologação bancária.

use crate::{
    BancoBrasilLayout, BankLayout, BradescoLayout, CaixaLayout, ItauLayout, PenseBankLayout,
    SantanderLayout, SicoobLayout, UnicredRsLayout, UnicredScLayout,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BankUnitStatus {
    UnitPorted,
    Partial,
    NotStarted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BankUnitDefinition {
    pub unit: &'static str,
    pub bank_code: Option<&'static str>,
    pub name: &'static str,
    pub status: BankUnitStatus,
}

macro_rules! unit {
    ($unit:literal, $code:literal, $name:literal, $status:ident) => {
        BankUnitDefinition {
            unit: $unit,
            bank_code: Some($code),
            name: $name,
            status: BankUnitStatus::$status,
        }
    };
    ($unit:literal, ?, $name:literal, $status:ident) => {
        BankUnitDefinition {
            unit: $unit,
            bank_code: None,
            name: $name,
            status: BankUnitStatus::$status,
        }
    };
}

/// As 62 units bancárias presentes em `Fontes/ACBrBoleto` no snapshot trunk2.
pub const BANK_UNITS: [BankUnitDefinition; 62] = [
    unit!("ACBrBancoABCBrasil", "246", "ABC Brasil", Partial),
    unit!("ACBrBancoAilos", "085", "Ailos", NotStarted),
    unit!("ACBrBancoAlfa", "025", "Banco Alfa", Partial),
    unit!("ACBrBancoAmazonia", "003", "Banco da Amazonia", NotStarted),
    unit!("ACBrBancoAsaas", "461", "Asaas", UnitPorted),
    unit!(
        "ACBrBancoAthenaBradesco",
        "237",
        "Athena Bradesco",
        UnitPorted
    ),
    unit!("ACBrBancoBRB", "070", "BRB", NotStarted),
    unit!("ACBrBancoBS2", "218", "Banco BS2", Partial),
    unit!("ACBrBancoBTGPactual", "208", "BTG Pactual", Partial),
    unit!("ACBrBancoBanese", "047", "Banese", NotStarted),
    unit!("ACBrBancoBanestes", "021", "Banestes", NotStarted),
    unit!("ACBrBancoBanrisul", "041", "Banrisul", Partial),
    unit!("ACBrBancoBic", "237", "Bradesco BIC", NotStarted),
    unit!("ACBrBancoBocomBBM", "237", "BoCom BBM", NotStarted),
    unit!("ACBrBancoBradesco", "237", "Bradesco", Partial),
    unit!("ACBrBancoBradescoMoneyPlus", "274", "MoneyPlus", NotStarted),
    unit!(
        "ACBrBancoBradescoSICOOB",
        "237",
        "Bradesco Sicoob",
        NotStarted
    ),
    unit!("ACBrBancoBrasil", "001", "Banco do Brasil", Partial),
    unit!(
        "ACBrBancoBrasilSicoob",
        "001",
        "Banco do Brasil Sicoob",
        NotStarted
    ),
    unit!("ACBrBancoC6", "336", "C6 Bank", Partial),
    unit!("ACBrBancoCaixa", "104", "Caixa Economica Federal", Partial),
    unit!("ACBrBancoCaixaSICOB", "104", "Caixa SICOB", NotStarted),
    unit!("ACBrBancoCitiBank", "745", "Citibank", NotStarted),
    unit!("ACBrBancoCora", "403", "Cora", UnitPorted),
    unit!("ACBrBancoCredisan", "089", "Credisan", Partial),
    unit!("ACBrBancoCredisis", "097", "CrediSIS", NotStarted),
    unit!("ACBrBancoCresol", "133", "Cresol", NotStarted),
    unit!("ACBrBancoCresolSCRS", "237", "Cresol SCRS", NotStarted),
    unit!("ACBrBancoDaycoval", "707", "Banco Daycoval", NotStarted),
    unit!("ACBrBancoFibra", "224", "Fibra", Partial),
    unit!("ACBrBancoHSBC", "399", "HSBC", NotStarted),
    unit!(
        "ACBrBancoIndustrialBrasil",
        "604",
        "Banco Industrial do Brasil",
        Partial
    ),
    unit!("ACBrBancoInter", "077", "Inter", NotStarted),
    unit!("ACBrBancoItau", "341", "Banco Itau", Partial),
    unit!("ACBrBancoMercantil", "389", "Banco Mercantil", NotStarted),
    unit!(
        "ACBrBancoMultiplicaBradesco",
        "237",
        "Multiplica Bradesco",
        UnitPorted
    ),
    unit!("ACBrBancoNordeste", "004", "Banco do Nordeste", NotStarted),
    unit!("ACBrBancoOriginal", "212", "Banco Original", NotStarted),
    unit!("ACBrBancoPefisa", "174", "Pefisa", Partial),
    unit!("ACBrBancoPenseBank", "001", "Pense Bank", UnitPorted),
    unit!(
        "ACBrBancoPetraBradesco",
        "237",
        "Petra Bradesco",
        UnitPorted
    ),
    unit!("ACBrBancoPine", "643", "Pine", NotStarted),
    unit!("ACBrBancoPineBradesco", "237", "Pine Bradesco", UnitPorted),
    unit!("ACBrBancoQITech", "329", "QI Tech", UnitPorted),
    unit!("ACBrBancoRendimento", "633", "Banco Rendimento", NotStarted),
    unit!("ACBrBancoSafra", "422", "Banco Safra", NotStarted),
    unit!(
        "ACBrBancoSafraBradesco",
        "237",
        "Safra Bradesco",
        NotStarted
    ),
    unit!("ACBrBancoSantander", "033", "Banco Santander", Partial),
    unit!("ACBrBancoSicoob", "756", "Sicoob", Partial),
    unit!("ACBrBancoSicredi", "748", "Sicredi", Partial),
    unit!("ACBrBancoSisprime", "084", "Sisprime", NotStarted),
    unit!("ACBrBancoSofisa", "637", "Banco Sofisa", NotStarted),
    unit!("ACBrBancoSofisaItau", ?, "Sofisa Itaú", NotStarted),
    unit!(
        "ACBrBancoSofisaSantander",
        "033",
        "Sofisa Santander",
        NotStarted
    ),
    unit!("ACBrBancoSulcredi", "322", "Sulcredi", NotStarted),
    unit!("ACBrBancoUY3", "457", "UY3", UnitPorted),
    unit!("ACBrBancoUnicredES", "136", "Unicred ES", NotStarted),
    unit!("ACBrBancoUnicredRS", "091", "Unicred RS", Partial),
    unit!("ACBrBancoUnicredSC", "237", "Unicred SC", UnitPorted),
    unit!("ACBrBancoUniprime", "099", "Uniprime", NotStarted),
    unit!("ACBrBancoVortx", "310", "Vortx", Partial),
    unit!("ACBrBancoVotorantim", "655", "Banco Votorantim", NotStarted),
];

pub fn bank_units() -> &'static [BankUnitDefinition; 62] {
    &BANK_UNITS
}

pub fn bank_unit(unit: &str) -> Option<&'static BankUnitDefinition> {
    BANK_UNITS
        .iter()
        .find(|entry| entry.unit.eq_ignore_ascii_case(unit))
}

pub fn bank_units_by_code(code: &str) -> Vec<&'static BankUnitDefinition> {
    let normalized = match code.trim().parse::<u16>() {
        Ok(value) => format!("{value:03}"),
        Err(_) => return Vec::new(),
    };
    BANK_UNITS
        .iter()
        .filter(|entry| entry.bank_code == Some(normalized.as_str()))
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BankFactoryError {
    UnknownUnit,
    UnsupportedLayout,
    MissingUnitForSharedCode,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BankParameters {
    pub carteira: String,
    pub nosso_numero: String,
    pub nosso_numero_dv: String,
    pub nosso_numero_com_dv: String,
    pub nosso_numero_formatado: String,
    pub agencia: String,
    pub conta: String,
    pub conta_dv: String,
    pub codigo_cedente: String,
    pub codigo_cedente_com_dv: String,
    pub convenio: String,
    pub codigo_emissao: String,
    pub modalidade: String,
    pub codigo_geracao: String,
    pub digito_agencia: String,
    pub emissao_banco: bool,
    pub parcela: u32,
    pub codigo_transmissao: String,
}

pub struct BankFactory;

impl BankFactory {
    /// Cria os layouts de campo livre já existentes para os bancos prioritários.
    /// Units variantes com o mesmo código devem ser selecionadas por nome.
    pub fn create_by_unit(
        unit: &str,
        parameters: BankParameters,
    ) -> Result<Box<dyn BankLayout>, BankFactoryError> {
        let definition = bank_unit(unit).ok_or(BankFactoryError::UnknownUnit)?;
        let layout: Box<dyn BankLayout> = match definition.unit {
            "ACBrBancoItau" => Box::new(ItauLayout {
                carteira: parameters.carteira,
                nosso_numero: parameters.nosso_numero,
                nosso_numero_dv: parameters.nosso_numero_dv,
                agencia: parameters.agencia,
                conta: parameters.conta,
                conta_dv: parameters.conta_dv,
            }),
            "ACBrBancoCaixa" => Box::new(CaixaLayout {
                codigo_cedente_com_dv: parameters.codigo_cedente_com_dv,
                nosso_numero_formatado: parameters.nosso_numero_formatado,
            }),
            "ACBrBancoSantander" => Box::new(SantanderLayout {
                codigo_cedente: parameters.codigo_cedente,
                nosso_numero_com_dv: parameters.nosso_numero_com_dv,
                modalidade: parameters.modalidade,
            }),
            "ACBrBancoSicoob" => Box::new(SicoobLayout {
                carteira: parameters.carteira,
                agencia: parameters.agencia,
                codigo_cedente: parameters.codigo_cedente,
                nosso_numero_com_dv: parameters.nosso_numero_com_dv,
                parcela: parameters.parcela,
                modalidade: parameters.modalidade,
                codigo_transmissao: parameters.codigo_transmissao,
            }),
            "ACBrBancoSicredi" => Box::new(crate::SicrediLayout {
                modalidade: parameters.modalidade,
                codigo_geracao: parameters.codigo_geracao,
                agencia: parameters.agencia,
                digito_agencia: parameters.digito_agencia,
                codigo_cedente: parameters.codigo_cedente,
                emissao_banco: parameters.emissao_banco,
            }),
            "ACBrBancoBrasil" => Box::new(BancoBrasilLayout {
                convenio: parameters.convenio,
                nosso_numero_formatado: parameters.nosso_numero_formatado,
                agencia: parameters.agencia,
                conta: parameters.conta,
                carteira: parameters.carteira,
            }),
            "ACBrBancoBradesco" => Box::new(BradescoLayout {
                agencia: parameters.agencia,
                carteira: parameters.carteira,
                nosso_numero: parameters.nosso_numero,
                conta: parameters.conta,
            }),
            "ACBrBancoPenseBank" => Box::new(PenseBankLayout {
                convenio: parameters.convenio,
                agencia: parameters.agencia,
                conta: parameters.conta,
                carteira: parameters.carteira,
            }),
            "ACBrBancoUnicredRS" => Box::new(UnicredRsLayout {
                agencia: parameters.agencia,
                conta: parameters.conta,
                conta_dv: parameters.conta_dv,
                nosso_numero: parameters.nosso_numero,
                digito_nosso_numero: parameters.nosso_numero_dv,
            }),
            "ACBrBancoUnicredSC" => Box::new(UnicredScLayout {
                agencia: parameters.agencia,
                carteira: parameters.carteira,
                nosso_numero: parameters.nosso_numero,
                conta: parameters.conta,
            }),
            _ => return Err(BankFactoryError::UnsupportedLayout),
        };
        Ok(layout)
    }

    pub fn create_by_code(
        code: &str,
        parameters: BankParameters,
    ) -> Result<Box<dyn BankLayout>, BankFactoryError> {
        let matches = bank_units_by_code(code);
        if matches.is_empty() {
            return Err(BankFactoryError::UnknownUnit);
        }
        let canonical = match code.trim().parse::<u16>() {
            Ok(1) => "ACBrBancoBrasil",
            Ok(33) => "ACBrBancoSantander",
            Ok(41) => "ACBrBancoBanrisul",
            Ok(104) => "ACBrBancoCaixa",
            Ok(237) => "ACBrBancoBradesco",
            Ok(246) => "ACBrBancoABCBrasil",
            Ok(341) => "ACBrBancoItau",
            Ok(748) => "ACBrBancoSicredi",
            Ok(756) => "ACBrBancoSicoob",
            Ok(91) => "ACBrBancoUnicredRS",
            _ => return Err(BankFactoryError::UnsupportedLayout),
        };
        Self::create_by_unit(canonical, parameters)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Date, Pagador, Titulo};

    fn title() -> Titulo {
        Titulo {
            nosso_numero: "12345678".into(),
            numero_documento: "DOC-1".into(),
            especie: "DM".into(),
            aceite: false,
            data_documento: None,
            data_processamento: None,
            vencimento: Date::new(2026, 12, 1).unwrap(),
            valor: 123.45,
            carteira: "109".into(),
            instrucoes: Vec::new(),
            pagador: Pagador {
                nome: "Pagador".into(),
                documento: "12345678901".into(),
                uf: "SP".into(),
                cep: "01001000".into(),
                ..Default::default()
            },
        }
    }

    fn itau() -> Box<dyn BankLayout> {
        BankFactory::create_by_unit(
            "ACBrBancoItau",
            BankParameters {
                carteira: "109".into(),
                nosso_numero: "12345678".into(),
                nosso_numero_dv: "0".into(),
                agencia: "1234".into(),
                conta: "12345".into(),
                conta_dv: "6".into(),
                ..Default::default()
            },
        )
        .unwrap()
    }

    #[test]
    fn registry_contains_62_units_and_unique_unit_names() {
        assert_eq!(bank_units().len(), 62);
        let mut names: Vec<_> = bank_units().iter().map(|entry| entry.unit).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), 62);
        assert_eq!(
            bank_units()
                .iter()
                .filter(|entry| entry.status == BankUnitStatus::UnitPorted)
                .count(),
            10
        );
        assert_eq!(
            bank_units()
                .iter()
                .filter(|entry| entry.status == BankUnitStatus::Partial)
                .count(),
            19
        );
    }

    #[test]
    fn registry_preserves_duplicates_and_factory_selects_canonical_banks() {
        assert!(bank_units_by_code("237").len() > 1);
        assert_eq!(
            bank_unit("acbrbancosicredi").unwrap().bank_code,
            Some("748")
        );
        assert_eq!(
            BankFactory::create_by_code("341", BankParameters::default())
                .unwrap()
                .bank_code(),
            "341"
        );
        assert!(matches!(
            BankFactory::create_by_unit("ACBrBancoAilos", BankParameters::default()),
            Err(BankFactoryError::UnsupportedLayout)
        ));

        for (unit, code) in [
            ("ACBrBancoItau", "341"),
            ("ACBrBancoCaixa", "104"),
            ("ACBrBancoSantander", "033"),
            ("ACBrBancoSicoob", "756"),
            ("ACBrBancoSicredi", "748"),
            ("ACBrBancoBrasil", "001"),
            ("ACBrBancoBradesco", "237"),
            ("ACBrBancoPenseBank", "001"),
            ("ACBrBancoUnicredRS", "091"),
            ("ACBrBancoUnicredSC", "237"),
        ] {
            assert_eq!(
                BankFactory::create_by_unit(unit, BankParameters::default())
                    .unwrap()
                    .bank_code(),
                code
            );
        }
    }

    #[test]
    fn unified_bank_contract_validates_free_field_barcode_and_digit_line() {
        let layout = itau();
        let title = title();
        assert_eq!(layout.free_field(&title).unwrap().len(), 25);
        assert!(layout.validate_title(&title).is_ok());
        assert_eq!(layout.digit_line(&title).unwrap().len(), 54);
        assert_eq!(
            layout.calculate_nosso_numero_dv(&title).unwrap(),
            Some("4".into())
        );

        let invalid = BankFactory::create_by_unit(
            "ACBrBancoItau",
            BankParameters {
                carteira: "1234".into(),
                nosso_numero: "12345678".into(),
                nosso_numero_dv: "0".into(),
                agencia: "1234".into(),
                conta: "12345".into(),
                conta_dv: "6".into(),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(
            invalid.validate_title(&title),
            Err(crate::BoletoError::InvalidFreeField)
        );
    }

    #[test]
    fn itau_and_sicoob_bank_specific_dv_rules_are_available_through_trait() {
        let sicoob = BankFactory::create_by_unit(
            "ACBrBancoSicoob",
            BankParameters {
                agencia: "1234".into(),
                ..Default::default()
            },
        )
        .unwrap();
        let mut title = title();
        title.nosso_numero = "123456".into();
        assert_eq!(
            sicoob.calculate_nosso_numero_dv(&title).unwrap(),
            Some("5".into())
        );
        title.nosso_numero = "12345678".into();
        assert_eq!(
            sicoob.calculate_nosso_numero_dv(&title),
            Err(crate::BoletoError::InvalidFreeField)
        );
        title.nosso_numero = "12A456".into();
        assert_eq!(
            sicoob.calculate_nosso_numero_dv(&title),
            Err(crate::BoletoError::InvalidFreeField)
        );
    }

    #[test]
    fn unified_cnab_contract_builds_and_checks_240_position_records() {
        let layout = itau();
        for width in [
            crate::CnabRecordWidth::Cnab240,
            crate::CnabRecordWidth::Cnab400,
        ] {
            let header = "H".repeat(width.bytes());
            let detail = "D".repeat(width.bytes());
            let trailer = "T".repeat(width.bytes());
            let contents = layout
                .build_remittance_file(width, &header, std::slice::from_ref(&detail), &trailer)
                .unwrap();
            let parsed = layout.parse_return_records(width, &contents).unwrap();
            assert_eq!(parsed, vec![header, detail, trailer]);
        }

        let contents = layout
            .build_remittance_file(
                crate::CnabRecordWidth::Cnab240,
                &"H".repeat(240),
                &[],
                &"T".repeat(240),
            )
            .unwrap();
        assert_eq!(
            layout.parse_return_records(crate::CnabRecordWidth::Cnab400, &contents),
            Err(crate::BoletoError::InvalidCnabRecord)
        );
    }
}
