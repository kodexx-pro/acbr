// SPDX-License-Identifier: LGPL-2.1-or-later
//! Fluxo comum de emissão, conectando cedente, título, regra bancária e representação FEBRABAN.

use crate::{validar_codigo_barras, BankLayout, BoletoError, Titulo};

/// Cadastro mínimo do beneficiário (cedente) necessário para emitir um título.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Cedente {
    pub nome: String,
    /// CPF/CNPJ com ou sem pontuação.
    pub documento: String,
    pub endereco: String,
    pub bairro: String,
    pub cidade: String,
    pub uf: String,
    pub cep: String,
}

/// Resultado consistente de uma emissão: dados de origem e representações derivadas.
#[derive(Debug, Clone, PartialEq)]
pub struct BoletoEmitido {
    pub cedente: Cedente,
    pub titulo: Titulo,
    pub banco: String,
    pub codigo_barras: String,
    pub linha_digitavel: String,
}

/// Emissor reutilizável para um cedente e um layout bancário.
#[derive(Debug, Clone)]
pub struct EmissorBoleto<L> {
    cedente: Cedente,
    layout: L,
}

impl<L: BankLayout> EmissorBoleto<L> {
    pub fn new(cedente: Cedente, layout: L) -> Self {
        Self { cedente, layout }
    }

    pub fn cedente(&self) -> &Cedente {
        &self.cedente
    }

    pub fn layout(&self) -> &L {
        &self.layout
    }

    /// Emite em memória o boleto completo do núcleo comum, a partir do título e regra do banco.
    pub fn emitir(&self, titulo: &Titulo) -> Result<BoletoEmitido, BoletoError> {
        validar_cedente(&self.cedente)?;
        titulo.validar()?;
        let codigo_barras = self.layout.barcode(titulo)?;
        if !validar_codigo_barras(&codigo_barras)? {
            return Err(BoletoError::InvalidBarcode);
        }
        let linha_digitavel = crate::linha_digitavel(&codigo_barras)?;
        Ok(BoletoEmitido {
            cedente: self.cedente.clone(),
            titulo: titulo.clone(),
            banco: self.layout.bank_code().to_owned(),
            codigo_barras,
            linha_digitavel,
        })
    }

    /// Emite um lote em ordem. Em caso de erro, nenhuma lista parcial é retornada.
    pub fn emitir_lote(&self, titulos: &[Titulo]) -> Result<Vec<BoletoEmitido>, BoletoError> {
        titulos.iter().map(|titulo| self.emitir(titulo)).collect()
    }
}

fn validar_cedente(cedente: &Cedente) -> Result<(), BoletoError> {
    if cedente.nome.trim().is_empty() {
        return Err(BoletoError::InvalidCedente);
    }
    let digits: String = cedente
        .documento
        .chars()
        .filter(|c| c.is_ascii_digit())
        .collect();
    if !matches!(digits.len(), 11 | 14) {
        return Err(BoletoError::InvalidDocument);
    }
    if !cedente.cep.is_empty() && cedente.cep.chars().filter(|c| c.is_ascii_digit()).count() != 8 {
        return Err(BoletoError::InvalidPostalCode);
    }
    if !cedente.uf.is_empty()
        && (cedente.uf.len() != 2 || !cedente.uf.bytes().all(|b| b.is_ascii_alphabetic()))
    {
        return Err(BoletoError::InvalidState);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Date, ItauLayout, Pagador};

    fn cedente() -> Cedente {
        Cedente {
            nome: "Kodexx Sistemas".into(),
            documento: "12.345.678/0001-90".into(),
            endereco: "Rua das Flores, 10".into(),
            bairro: "Centro".into(),
            cidade: "Chapecó".into(),
            uf: "SC".into(),
            cep: "89801-000".into(),
        }
    }

    fn titulo() -> Titulo {
        Titulo {
            nosso_numero: "12345678".into(),
            numero_documento: "NF-42".into(),
            especie: "DM".into(),
            aceite: false,
            data_documento: Some(Date::new(2026, 11, 30).unwrap()),
            data_processamento: Some(Date::new(2026, 11, 30).unwrap()),
            vencimento: Date::new(2026, 12, 30).unwrap(),
            valor: 123.45,
            carteira: "109".into(),
            instrucoes: vec!["Não receber após o vencimento".into()],
            pagador: Pagador {
                nome: "Cliente Teste".into(),
                documento: "12345678901".into(),
                endereco: "Rua A, 1".into(),
                bairro: "Centro".into(),
                cidade: "Chapecó".into(),
                uf: "SC".into(),
                cep: "89801000".into(),
                email: "cliente@example.test".into(),
            },
        }
    }

    fn layout() -> ItauLayout {
        ItauLayout {
            carteira: "109".into(),
            nosso_numero: "12345678".into(),
            nosso_numero_dv: "0".into(),
            agencia: "1234".into(),
            conta: "12345".into(),
            conta_dv: "6".into(),
        }
    }

    #[test]
    fn emite_boleto_integrado_a_partir_de_cedente_titulo_e_banco() {
        let service = EmissorBoleto::new(cedente(), layout());
        let emitted = service.emitir(&titulo()).unwrap();
        assert_eq!(emitted.banco, "341");
        assert_eq!(emitted.codigo_barras.len(), 44);
        assert_eq!(emitted.linha_digitavel.len(), 54);
        assert_eq!(emitted.titulo.numero_documento, "NF-42");
        assert_eq!(emitted.cedente.nome, "Kodexx Sistemas");
        assert!(validar_codigo_barras(&emitted.codigo_barras).unwrap());
    }

    #[test]
    fn lote_emite_todos_os_titulos_na_ordem() {
        let service = EmissorBoleto::new(cedente(), layout());
        let titles = vec![titulo(), titulo()];
        let emitted = service.emitir_lote(&titles).unwrap();
        assert_eq!(emitted.len(), 2);
        assert_eq!(emitted[0].titulo.numero_documento, "NF-42");
        assert_eq!(emitted[1].linha_digitavel, emitted[0].linha_digitavel);
    }

    #[test]
    fn valida_cedente_antes_de_emitir() {
        let mut invalid = cedente();
        invalid.documento = "123".into();
        let service = EmissorBoleto::new(invalid, layout());
        assert_eq!(service.emitir(&titulo()), Err(BoletoError::InvalidDocument));
    }
}
