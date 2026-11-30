// SPDX-License-Identifier: LGPL-2.1-or-later
//! Cálculos e mensagens padrão compartilhados de TACBrBoleto.

use crate::conversion::{CodigoJuros, TipoDiasInstrucao};
use crate::{BoletoError, Date};

/// Datas e quantidade de dias sincronizadas para protesto ou negativação.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PrazoInstrucao {
    vencimento: Date,
    tipo_dias: TipoDiasInstrucao,
    data: Option<Date>,
    dias: i32,
}

impl PrazoInstrucao {
    pub fn new(vencimento: Date, tipo_dias: TipoDiasInstrucao) -> Self {
        Self {
            vencimento,
            tipo_dias,
            data: None,
            dias: 0,
        }
    }
    pub fn vencimento(&self) -> Date {
        self.vencimento
    }
    pub fn tipo_dias(&self) -> TipoDiasInstrucao {
        self.tipo_dias
    }
    pub fn data(&self) -> Option<Date> {
        self.data
    }
    pub fn dias(&self) -> i32 {
        self.dias
    }

    pub fn set_vencimento(&mut self, value: Date) -> Result<(), BoletoError> {
        self.vencimento = value;
        self.atualizar()
    }

    pub fn set_tipo_dias(&mut self, value: TipoDiasInstrucao) -> Result<(), BoletoError> {
        if self.tipo_dias == value {
            return Ok(());
        }
        self.tipo_dias = value;
        if self.dias > 0 {
            self.data = None;
        }
        self.atualizar()
    }

    pub fn set_data(&mut self, value: Option<Date>) -> Result<(), BoletoError> {
        if self.data == value {
            return Ok(());
        }
        self.data = match (value, self.tipo_dias) {
            (Some(date), TipoDiasInstrucao::Uteis) => Some(next_workday(date)?),
            (other, _) => other,
        };
        self.dias = 0;
        self.atualizar()
    }

    pub fn set_dias(&mut self, value: i32) -> Result<(), BoletoError> {
        if self.dias == value {
            return Ok(());
        }
        self.dias = value;
        self.data = None;
        self.atualizar()
    }

    fn atualizar(&mut self) -> Result<(), BoletoError> {
        if let Some(date) = self.data {
            self.dias = match self.tipo_dias {
                TipoDiasInstrucao::Corridos => date.days_since(self.vencimento).abs() as i32,
                TipoDiasInstrucao::Uteis => working_days_between(self.vencimento, date)? as i32,
            };
        } else if self.dias > 0 {
            self.data = Some(match self.tipo_dias {
                TipoDiasInstrucao::Corridos => self.vencimento.add_days(i64::from(self.dias))?,
                TipoDiasInstrucao::Uteis => add_working_days(self.vencimento, self.dias)?,
            });
        }
        Ok(())
    }
}

fn weekday(date: Date) -> i64 {
    // 1970-01-01 foi quinta-feira; domingo=0 e sábado=6.
    (date.days_since(Date {
        year: 1970,
        month: 1,
        day: 1,
    }) + 4)
        .rem_euclid(7)
}
fn is_workday(date: Date) -> bool {
    !matches!(weekday(date), 0 | 6)
}
fn next_workday(mut date: Date) -> Result<Date, BoletoError> {
    while !is_workday(date) {
        date = date.add_days(1)?;
    }
    Ok(date)
}
fn working_days_between(start: Date, end: Date) -> Result<i64, BoletoError> {
    if end.days_since(start) <= 0 {
        return Ok(0);
    }
    let mut current = start;
    let mut count = 0;
    while current.days_since(end) < 0 {
        current = current.add_days(1)?;
        if is_workday(current) {
            count += 1;
        }
    }
    Ok(count)
}
fn add_working_days(start: Date, days: i32) -> Result<Date, BoletoError> {
    let mut current = start;
    let mut remaining = days;
    while remaining > 0 {
        current = current.add_days(1)?;
        if is_workday(current) {
            remaining -= 1;
        }
    }
    Ok(current)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TipoDesconto {
    NaoConcederDesconto,
    ValorFixoAteData,
    PercentualAteData,
    ValorAntecipacaoDiaCorrido,
    ValorAntecipacaoDiaUtil,
    PercentualSobreValorNominalDiaCorrido,
    PercentualSobreValorNominalDiaUtil,
    CancelamentoDesconto,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DadosTituloMensagens {
    pub vencimento: Date,
    pub valor_documento: f64,
    pub tipo_desconto: TipoDesconto,
    pub valor_desconto: f64,
    pub data_desconto: Option<Date>,
    pub valor_abatimento: f64,
    pub data_abatimento: Option<Date>,
    pub data_limite_pagamento: Option<Date>,
    pub codigo_mora: String,
    pub codigo_juros: CodigoJuros,
    pub valor_mora_juros: f64,
    pub data_mora_juros: Option<Date>,
    pub multa_valor_fixo: bool,
    pub percentual_multa: f64,
    pub data_multa: Option<Date>,
    pub tipo_dias_negativacao: TipoDiasInstrucao,
    pub data_negativacao: Option<Date>,
    pub dias_negativacao: i32,
    pub tipo_dias_protesto: TipoDiasInstrucao,
    pub data_protesto: Option<Date>,
    pub dias_protesto: i32,
}

impl DadosTituloMensagens {
    pub fn calcular_percentual_valor(
        percentual: f64,
        valor_documento: f64,
    ) -> Result<f64, BoletoError> {
        check_money(percentual)?;
        check_money(valor_documento)?;
        Ok(round_abnt((percentual / 100.0) * valor_documento, 2))
    }

    pub fn calcular_valor_desconto(
        valor_documento: f64,
        valor_desconto: f64,
        tipo: TipoDesconto,
    ) -> Result<f64, BoletoError> {
        check_money(valor_documento)?;
        check_money(valor_desconto)?;
        match tipo {
            TipoDesconto::ValorFixoAteData
            | TipoDesconto::ValorAntecipacaoDiaCorrido
            | TipoDesconto::ValorAntecipacaoDiaUtil => Ok(valor_desconto),
            TipoDesconto::PercentualAteData
            | TipoDesconto::PercentualSobreValorNominalDiaCorrido
            | TipoDesconto::PercentualSobreValorNominalDiaUtil => {
                Self::calcular_percentual_valor(valor_desconto, valor_documento)
            }
            TipoDesconto::NaoConcederDesconto | TipoDesconto::CancelamentoDesconto => Ok(0.0),
        }
    }

    pub fn mensagem_abatimento(&self) -> Result<String, BoletoError> {
        let amount = brl(self.valor_abatimento)?;
        Ok(match self.data_abatimento {
            Some(date) => format!(
                "Conceder abatimento de {amount} para pagamento ate {}",
                date_br(date)
            ),
            None => format!("Conceder abatimento de {amount}"),
        })
    }

    pub fn mensagem_limite_pagamento(&self) -> String {
        match self.data_limite_pagamento {
            Some(date) if date.days_since(self.vencimento) > 0 => format!(
                "Não Receber após {} dias do vencimento.",
                date.days_since(self.vencimento)
            ),
            _ => "Não Receber após o Vencimento.".to_owned(),
        }
    }

    pub fn mensagem_desconto(&self) -> Result<String, BoletoError> {
        let calculated = match self.tipo_desconto {
            TipoDesconto::PercentualAteData
            | TipoDesconto::PercentualSobreValorNominalDiaCorrido
            | TipoDesconto::PercentualSobreValorNominalDiaUtil => {
                Self::calcular_percentual_valor(self.valor_desconto, self.valor_documento)?
            }
            _ => {
                check_money(self.valor_desconto)?;
                self.valor_desconto
            }
        };
        let amount = brl(calculated)?;
        Ok(match self.tipo_desconto {
            TipoDesconto::ValorFixoAteData | TipoDesconto::PercentualAteData => self
                .data_desconto
                .map(|date| {
                    format!(
                        "Conceder desconto de {amount} para pagamento até {}",
                        date_br(date)
                    )
                })
                .unwrap_or_default(),
            TipoDesconto::ValorAntecipacaoDiaCorrido
            | TipoDesconto::PercentualSobreValorNominalDiaCorrido => {
                format!("Conceder desconto de {amount} por dia de antecipação corrido.")
            }
            TipoDesconto::ValorAntecipacaoDiaUtil
            | TipoDesconto::PercentualSobreValorNominalDiaUtil => {
                format!("Conceder desconto de {amount} por dia de antecipação útil.")
            }
            TipoDesconto::NaoConcederDesconto => {
                if let Some(date) = self.data_desconto {
                    format!(
                        "Conceder desconto de {amount} para pagamento até {}",
                        date_br(date)
                    )
                } else if calculated > 0.0 {
                    format!("Conceder desconto de {amount} por dia de antecipação corrido.")
                } else {
                    String::new()
                }
            }
            TipoDesconto::CancelamentoDesconto => String::new(),
        })
    }

    pub fn mensagem_juros(&self) -> Result<String, BoletoError> {
        check_money(self.valor_mora_juros)?;
        let kind = if self.codigo_juros == CodigoJuros::Isento && self.valor_mora_juros > 0.0 {
            match self.codigo_mora.as_str() {
                "1" | "A" => CodigoJuros::ValorDia,
                "B" => CodigoJuros::TaxaDiaria,
                "2" | "C" => CodigoJuros::TaxaMensal,
                _ => CodigoJuros::Isento,
            }
        } else {
            self.codigo_juros
        };
        let rendered = match kind {
            CodigoJuros::TaxaMensal => format!("{} ao mês", percent(self.valor_mora_juros)?),
            CodigoJuros::TaxaDiaria => format!("{} ao dia", percent(self.valor_mora_juros)?),
            CodigoJuros::ValorMensal => format!("{} por mês", brl(self.valor_mora_juros)?),
            CodigoJuros::ValorDia => format!("{} por dia", brl(self.valor_mora_juros)?),
            CodigoJuros::Isento => String::new(),
        };
        let when = match self.data_mora_juros {
            Some(date) if date == self.vencimento => "após o vencimento".to_owned(),
            Some(date) => format!("a partir de {}", date_br(date)),
            None => String::new(),
        };
        Ok(format!(
            "Cobrar juros de {rendered} de atraso para pagamento {when}."
        ))
    }

    pub fn mensagem_multa(&self) -> Result<String, BoletoError> {
        check_money(self.percentual_multa)?;
        let when = match self.data_multa {
            Some(date) if date.days_since(self.vencimento) > 0 => {
                format!("a partir de {}", date_br(date))
            }
            _ => "após o vencimento".to_owned(),
        };
        if self.multa_valor_fixo {
            Ok(format!(
                "Cobrar multa de R$ {} para pagamento {when}.",
                brl_number(self.percentual_multa)?
            ))
        } else {
            Ok(format!(
                "Cobrar multa de {}%  para pagamento {when}.",
                decimal_br(self.percentual_multa, 2)?
            ))
        }
    }

    pub fn mensagem_negativacao(&self) -> String {
        match self.tipo_dias_negativacao {
            TipoDiasInstrucao::Corridos => format!(
                "Negativar em {} dias corridos após o vencimento",
                self.data_negativacao
                    .map(|date| date.days_since(self.vencimento).abs())
                    .unwrap_or(0)
            ),
            TipoDiasInstrucao::Uteis => format!(
                "Negativar no {}º dia útil após o vencimento",
                self.dias_negativacao.max(1)
            ),
        }
    }

    pub fn mensagem_protesto(&self) -> String {
        match self.tipo_dias_protesto {
            TipoDiasInstrucao::Corridos => format!(
                "Protestar em {} dias corridos após o vencimento",
                self.data_protesto
                    .map(|date| date.days_since(self.vencimento).abs())
                    .unwrap_or(0)
            ),
            TipoDiasInstrucao::Uteis => format!(
                "Protestar no {}º dia útil após o vencimento",
                self.dias_protesto.max(1)
            ),
        }
    }
}

fn check_money(value: f64) -> Result<(), BoletoError> {
    if !value.is_finite() || value < 0.0 || value > 99_999_999_999.99 {
        Err(BoletoError::InvalidAmount)
    } else {
        Ok(())
    }
}

fn round_abnt(value: f64, decimals: u32) -> f64 {
    let factor = 10_f64.powi(decimals as i32);
    let scaled = value * factor;
    let lower = scaled.floor();
    let fraction = scaled - lower;
    let rounded = if (fraction - 0.5).abs() < f64::EPSILON * scaled.abs().max(1.0) {
        if (lower as u64) % 2 == 0 {
            lower
        } else {
            lower + 1.0
        }
    } else {
        scaled.round()
    };
    rounded / factor
}

fn date_br(date: Date) -> String {
    format!("{:02}/{:02}/{:04}", date.day, date.month, date.year)
}

fn brl(value: f64) -> Result<String, BoletoError> {
    check_money(value)?;
    Ok(format!("R$ {}", decimal_br(value, 2)?))
}

fn brl_number(value: f64) -> Result<String, BoletoError> {
    check_money(value)?;
    decimal_br(value, 2)
}

fn percent(value: f64) -> Result<String, BoletoError> {
    check_money(value)?;
    Ok(format!("{}%", decimal_br(value * 100.0, 2)?))
}

fn decimal_br(value: f64, decimals: usize) -> Result<String, BoletoError> {
    check_money(value)?;
    let rounded = round_abnt(value, decimals as u32);
    let cents_factor = 10_u64.pow(decimals as u32);
    let scaled = (rounded * cents_factor as f64).round() as u64;
    let whole = scaled / cents_factor;
    let fraction = scaled % cents_factor;
    let digits = whole.to_string();
    let mut grouped = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, ch) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index) % 3 == 0 {
            grouped.push('.');
        }
        grouped.push(ch);
    }
    Ok(format!("{grouped},{fraction:0width$}", width = decimals))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> DadosTituloMensagens {
        DadosTituloMensagens {
            vencimento: Date::new(2026, 11, 30).unwrap(),
            valor_documento: 123.45,
            tipo_desconto: TipoDesconto::NaoConcederDesconto,
            valor_desconto: 0.0,
            data_desconto: None,
            valor_abatimento: 10.0,
            data_abatimento: Some(Date::new(2026, 11, 25).unwrap()),
            data_limite_pagamento: Some(Date::new(2026, 12, 5).unwrap()),
            codigo_mora: String::new(),
            codigo_juros: CodigoJuros::ValorDia,
            valor_mora_juros: 1.5,
            data_mora_juros: Some(Date::new(2026, 11, 30).unwrap()),
            multa_valor_fixo: false,
            percentual_multa: 2.0,
            data_multa: None,
            tipo_dias_negativacao: TipoDiasInstrucao::Uteis,
            data_negativacao: None,
            dias_negativacao: 3,
            tipo_dias_protesto: TipoDiasInstrucao::Corridos,
            data_protesto: Some(Date::new(2026, 12, 3).unwrap()),
            dias_protesto: 0,
        }
    }

    #[test]
    fn protest_and_negative_deadlines_keep_date_and_day_count_in_sync() {
        let due = Date::new(2026, 11, 27).unwrap(); // sexta-feira
        let mut deadline = PrazoInstrucao::new(due, TipoDiasInstrucao::Uteis);
        deadline.set_dias(1).unwrap();
        assert_eq!(deadline.data(), Some(Date::new(2026, 11, 30).unwrap()));
        assert_eq!(deadline.dias(), 1);

        deadline
            .set_data(Some(Date::new(2026, 12, 2).unwrap()))
            .unwrap();
        assert_eq!(deadline.dias(), 3);
        deadline
            .set_vencimento(Date::new(2026, 11, 26).unwrap())
            .unwrap();
        assert_eq!(deadline.dias(), 4);
        deadline
            .set_data(Some(Date::new(2026, 11, 25).unwrap()))
            .unwrap();
        assert_eq!(deadline.dias(), 0);
        deadline
            .set_data(Some(Date::new(2026, 12, 2).unwrap()))
            .unwrap();

        deadline.set_tipo_dias(TipoDiasInstrucao::Corridos).unwrap();
        assert_eq!(deadline.data(), Some(Date::new(2026, 11, 30).unwrap()));
        assert_eq!(deadline.dias(), 4);
    }

    #[test]
    fn percentage_rounding_uses_abnt_ties_to_even() {
        assert_eq!(
            DadosTituloMensagens::calcular_percentual_valor(10.0, 123.45),
            Ok(12.34)
        );
        assert_eq!(
            DadosTituloMensagens::calcular_percentual_valor(10.0, 123.55),
            Ok(12.36)
        );
        assert_eq!(
            DadosTituloMensagens::calcular_valor_desconto(
                123.45,
                5.0,
                TipoDesconto::ValorFixoAteData
            ),
            Ok(5.0)
        );
        assert_eq!(
            DadosTituloMensagens::calcular_valor_desconto(
                123.45,
                5.0,
                TipoDesconto::CancelamentoDesconto
            ),
            Ok(0.0)
        );
    }

    #[test]
    fn standard_messages_format_values_and_dates() {
        let mut t = sample();
        assert_eq!(
            t.mensagem_abatimento().unwrap(),
            "Conceder abatimento de R$ 10,00 para pagamento ate 25/11/2026"
        );
        assert_eq!(
            t.mensagem_limite_pagamento(),
            "Não Receber após 5 dias do vencimento."
        );
        assert_eq!(
            t.mensagem_juros().unwrap(),
            "Cobrar juros de R$ 1,50 por dia de atraso para pagamento após o vencimento."
        );
        assert_eq!(
            t.mensagem_multa().unwrap(),
            "Cobrar multa de 2,00%  para pagamento após o vencimento."
        );
        assert_eq!(
            t.mensagem_negativacao(),
            "Negativar no 3º dia útil após o vencimento"
        );
        assert_eq!(
            t.mensagem_protesto(),
            "Protestar em 3 dias corridos após o vencimento"
        );

        t.tipo_desconto = TipoDesconto::PercentualAteData;
        t.valor_desconto = 2.0;
        t.data_desconto = Some(Date::new(2026, 11, 20).unwrap());
        assert_eq!(
            t.mensagem_desconto().unwrap(),
            "Conceder desconto de R$ 2,47 para pagamento até 20/11/2026"
        );
    }

    #[test]
    fn message_rules_cover_interest_codes_fixed_penalty_and_early_payment() {
        let mut t = sample();
        t.codigo_juros = CodigoJuros::Isento;
        t.codigo_mora = "C".into();
        t.valor_mora_juros = 0.02;
        t.data_mora_juros = Some(Date::new(2026, 12, 2).unwrap());
        assert_eq!(
            t.mensagem_juros().unwrap(),
            "Cobrar juros de 2,00% ao mês de atraso para pagamento a partir de 02/12/2026."
        );

        t.multa_valor_fixo = true;
        t.percentual_multa = 5.25;
        t.data_multa = Some(Date::new(2026, 12, 1).unwrap());
        assert_eq!(
            t.mensagem_multa().unwrap(),
            "Cobrar multa de R$ 5,25 para pagamento a partir de 01/12/2026."
        );

        t.tipo_desconto = TipoDesconto::ValorAntecipacaoDiaCorrido;
        t.valor_desconto = 3.0;
        assert_eq!(
            t.mensagem_desconto().unwrap(),
            "Conceder desconto de R$ 3,00 por dia de antecipação corrido."
        );
    }

    #[test]
    fn date_dependent_discount_without_date_is_empty_like_delphi() {
        let mut t = sample();
        t.tipo_desconto = TipoDesconto::ValorFixoAteData;
        t.valor_desconto = 3.0;
        assert_eq!(t.mensagem_desconto().unwrap(), "");
    }
}
