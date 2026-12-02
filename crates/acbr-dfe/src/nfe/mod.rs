//! Tipos e serialização da NF-e modelo 55, leiaute 4.00.

use alloc::{
    format,
    string::{String, ToString},
    vec::Vec,
};
use core::fmt::Write as _;

use crate::util::{gerar_chave_acesso, validar_chave};

#[cfg(feature = "std")]
pub mod catalog;
#[cfg(feature = "std")]
pub mod sefaz;
#[cfg(feature = "std")]
mod signature;
#[cfg(feature = "std")]
pub use signature::canonicalize_xml;

pub const NFE_NAMESPACE: &str = "http://www.portalfiscal.inf.br/nfe";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NfeError {
    InvalidField(&'static str),
    InvalidAccessKey,
    EmptyItems,
    InvalidItemSequence,
    InvalidPrivateKey,
    InvalidCertificate,
    CertificateKeyMismatch,
    XmlCanonicalization,
    SignatureFailure,
    InvalidPkcs12,
    UnsafeCertificateFile,
    CertificateFileTooLarge,
    InvalidSefazEndpoint,
    InvalidSefazRequest,
    SefazClientConfiguration,
    SefazTransport,
    SefazResponseTooLarge,
    InvalidSefazResponse,
    SefazEnvironmentMismatch,
    UnsupportedSefazEndpoint,
}

impl core::fmt::Display for NfeError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::InvalidField(field) => write!(f, "campo NF-e inválido: {field}"),
            Self::InvalidAccessKey => f.write_str("chave de acesso NF-e inválida"),
            Self::EmptyItems => f.write_str("NF-e precisa conter ao menos um item"),
            Self::InvalidItemSequence => f.write_str("sequência de itens NF-e inválida"),
            Self::InvalidPrivateKey => f.write_str("chave privada RSA inválida"),
            Self::InvalidCertificate => f.write_str("certificado X.509 inválido"),
            Self::CertificateKeyMismatch => {
                f.write_str("chave privada não corresponde ao certificado")
            }
            Self::XmlCanonicalization => f.write_str("falha na canonicalização XML C14N"),
            Self::SignatureFailure => f.write_str("falha ao assinar o XML NF-e"),
            Self::InvalidPkcs12 => f.write_str("contêiner PKCS#12 inválido ou senha incorreta"),
            Self::UnsafeCertificateFile => {
                f.write_str("arquivo de certificado inseguro ou inválido")
            }
            Self::CertificateFileTooLarge => {
                f.write_str("arquivo de certificado excede o limite permitido")
            }
            Self::InvalidSefazEndpoint => {
                f.write_str("endpoint SEFAZ inválido; informe explicitamente uma URL HTTPS")
            }
            Self::InvalidSefazRequest => f.write_str("requisição SOAP NF-e inválida"),
            Self::SefazClientConfiguration => {
                f.write_str("não foi possível configurar o cliente mTLS da SEFAZ")
            }
            Self::SefazTransport => f.write_str("falha de transporte SOAP para a SEFAZ"),
            Self::SefazResponseTooLarge => f.write_str("resposta SOAP excede o limite permitido"),
            Self::InvalidSefazResponse => f.write_str("resposta SOAP NF-e inválida"),
            Self::SefazEnvironmentMismatch => {
                f.write_str("ambiente informado pela SEFAZ diverge do ambiente configurado")
            }
            Self::UnsupportedSefazEndpoint => f.write_str(
                "endpoint SEFAZ não suportado ou não confirmado no catálogo oficial para a seleção informada",
            ),
        }
    }
}

#[cfg(feature = "std")]
impl std::error::Error for NfeError {}

/// Decimal exato, representado por mantissa e escala; evita `f64` em valores fiscais.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Decimal {
    pub mantissa: i128,
    pub scale: u8,
}

impl Decimal {
    pub const fn new(mantissa: i128, scale: u8) -> Self {
        Self { mantissa, scale }
    }

    fn format(self, output_scale: u8) -> Result<String, NfeError> {
        if self.scale > output_scale || output_scale > 10 {
            return Err(NfeError::InvalidField("decimal scale"));
        }
        if self.mantissa < 0 {
            return Err(NfeError::InvalidField("negative fiscal decimal"));
        }
        let factor = 10_i128.pow(u32::from(output_scale - self.scale));
        let scaled = self
            .mantissa
            .checked_mul(factor)
            .ok_or(NfeError::InvalidField("decimal overflow"))?;
        let negative = scaled < 0;
        let digits = scaled.unsigned_abs().to_string();
        if output_scale == 0 {
            return Ok(format!("{}{digits}", if negative { "-" } else { "" }));
        }
        let width = usize::from(output_scale) + 1;
        let digits = format!("{digits:0>width$}");
        let split = digits.len() - usize::from(output_scale);
        Ok(format!(
            "{}{}.{}",
            if negative { "-" } else { "" },
            &digits[..split],
            &digits[split..]
        ))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmissionDateTime {
    pub year: u16,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
    /// Offset ISO 8601, e.g. `-03:00`.
    pub offset: String,
}

impl EmissionDateTime {
    fn xml(&self) -> Result<String, NfeError> {
        let leap_year = self.year % 4 == 0 && (self.year % 100 != 0 || self.year % 400 == 0);
        let days_in_month = match self.month {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            2 if leap_year => 29,
            2 => 28,
            _ => 0,
        };
        if !(1..=12).contains(&self.month)
            || self.day == 0
            || self.day > days_in_month
            || !(2000..=9999).contains(&self.year)
            || self.hour > 23
            || self.minute > 59
            || self.second > 59
            || !valid_offset(&self.offset)
        {
            return Err(NfeError::InvalidField("dhEmi"));
        }
        Ok(format!(
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}{}",
            self.year, self.month, self.day, self.hour, self.minute, self.second, self.offset
        ))
    }
}

fn valid_offset(offset: &str) -> bool {
    let bytes = offset.as_bytes();
    bytes.len() == 6
        && matches!(bytes[0], b'+' | b'-')
        && bytes[1..3].iter().all(u8::is_ascii_digit)
        && bytes[3] == b':'
        && bytes[4..6].iter().all(u8::is_ascii_digit)
        && bytes[1..3].iter().fold(0u8, |n, b| n * 10 + (b - b'0')) <= 14
        && bytes[4..6].iter().fold(0u8, |n, b| n * 10 + (b - b'0')) <= 59
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NfeIde {
    pub c_uf: u8,
    /// Código numérico de oito posições que integra a chave de acesso.
    pub c_nf: String,
    pub natureza_operacao: String,
    pub serie: u16,
    pub numero: u32,
    pub data_emissao: EmissionDateTime,
    pub tipo_operacao: u8,
    pub destino_operacao: u8,
    pub municipio_fato_gerador: String,
    pub tipo_impressao: u8,
    pub tipo_emissao: u8,
    pub finalidade: u8,
    pub consumidor_final: u8,
    pub presenca_comprador: u8,
    pub processo_emissao: u8,
    pub versao_processo: String,
    pub ambiente: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Address {
    pub logradouro: String,
    pub numero: String,
    pub complemento: Option<String>,
    pub bairro: String,
    pub codigo_municipio: String,
    pub municipio: String,
    pub uf: String,
    pub cep: String,
    pub codigo_pais: String,
    pub pais: String,
    pub telefone: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NfeEmitter {
    pub cnpj: String,
    pub nome: String,
    pub nome_fantasia: Option<String>,
    pub endereco: Address,
    pub inscricao_estadual: String,
    pub regime_tributario: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NfeRecipient {
    /// CPF ou CNPJ, sem pontuação.
    pub documento: String,
    pub nome: String,
    pub endereco: Address,
    pub indicador_ie: u8,
    pub inscricao_estadual: Option<String>,
    pub email: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NfeProduct {
    pub codigo: String,
    pub gtin: Option<String>,
    pub descricao: String,
    pub ncm: String,
    pub cfop: String,
    pub unidade_comercial: String,
    pub quantidade: Decimal,
    pub valor_unitario: Decimal,
    pub valor_produto: Decimal,
    pub unidade_tributavel: String,
    pub quantidade_tributavel: Decimal,
    pub valor_unitario_tributavel: Decimal,
    pub indicador_total: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IcmsTax {
    Icms00 {
        origem: u8,
        modalidade_bc: u8,
        base: Decimal,
        aliquota: Decimal,
        valor: Decimal,
    },
    Icms40 {
        origem: u8,
        cst: String,
    },
    IcmsSn102 {
        origem: u8,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PisTax {
    Aliquota {
        cst: String,
        base: Decimal,
        aliquota: Decimal,
        valor: Decimal,
    },
    NaoTributado {
        cst: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CofinsTax {
    Aliquota {
        cst: String,
        base: Decimal,
        aliquota: Decimal,
        valor: Decimal,
    },
    NaoTributado {
        cst: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NfeTax {
    pub icms: IcmsTax,
    pub pis: PisTax,
    pub cofins: CofinsTax,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NfeItem {
    pub numero: u16,
    pub produto: NfeProduct,
    pub imposto: NfeTax,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct NfeIcmsTotal {
    pub base_icms: Decimal,
    pub valor_icms: Decimal,
    pub valor_icms_desonerado: Decimal,
    pub valor_fcp: Decimal,
    pub base_icms_st: Decimal,
    pub valor_icms_st: Decimal,
    pub valor_fcp_st: Decimal,
    pub valor_fcp_st_retido: Decimal,
    pub valor_produtos: Decimal,
    pub valor_frete: Decimal,
    pub valor_seguro: Decimal,
    pub valor_desconto: Decimal,
    pub valor_ii: Decimal,
    pub valor_ipi: Decimal,
    pub valor_ipi_devolvido: Decimal,
    pub valor_pis: Decimal,
    pub valor_cofins: Decimal,
    pub valor_outras_despesas: Decimal,
    pub valor_nota: Decimal,
    pub valor_total_tributos: Decimal,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NfeCarrier {
    pub documento: Option<String>,
    pub nome: String,
    pub inscricao_estadual: Option<String>,
    pub endereco: Option<String>,
    pub municipio: Option<String>,
    pub uf: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NfeVolume {
    pub quantidade: u32,
    pub especie: Option<String>,
    pub marca: Option<String>,
    pub numeracao: Option<String>,
    pub peso_liquido: Decimal,
    pub peso_bruto: Decimal,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NfeTransport {
    pub modalidade_frete: u8,
    pub transportador: Option<NfeCarrier>,
    pub volumes: Vec<NfeVolume>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NfePaymentDetail {
    pub indicador_pagamento: Option<u8>,
    pub meio_pagamento: String,
    pub valor: Decimal,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NfePayment {
    pub detalhes: Vec<NfePaymentDetail>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NfeInvoiceBilling {
    pub numero_fatura: String,
    pub valor_original: Decimal,
    pub valor_desconto: Decimal,
    pub valor_liquido: Decimal,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NfeInstallment {
    pub numero: String,
    /// Data de vencimento no formato `AAAA-MM-DD`.
    pub vencimento: String,
    pub valor: Decimal,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NfeBilling {
    pub fatura: Option<NfeInvoiceBilling>,
    pub duplicatas: Vec<NfeInstallment>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NfeAdditionalInfo {
    pub contribuinte: Option<String>,
    pub fisco: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Nfe {
    pub ide: NfeIde,
    pub emitente: NfeEmitter,
    pub destinatario: NfeRecipient,
    pub itens: Vec<NfeItem>,
    pub total: NfeIcmsTotal,
    pub transporte: NfeTransport,
    pub pagamento: NfePayment,
    pub cobranca: Option<NfeBilling>,
    pub informacoes_adicionais: Option<NfeAdditionalInfo>,
}

/// Alias explícito para o conteúdo serializado dentro de `<infNFe>`.
pub type InfNFe = Nfe;

fn escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for c in value.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(c),
        }
    }
    out
}

fn tag(xml: &mut String, name: &str, value: impl AsRef<str>) {
    let value = escape(value.as_ref());
    let _ = write!(xml, "<{name}>{value}</{name}>");
}

fn optional_tag(xml: &mut String, name: &str, value: &Option<String>) {
    if let Some(value) = value.as_deref().filter(|v| !v.is_empty()) {
        tag(xml, name, value);
    }
}

fn validate_doc(value: &str, field: &'static str, lengths: &[usize]) -> Result<(), NfeError> {
    if !lengths.contains(&value.len()) || !value.bytes().all(|b| b.is_ascii_digit()) {
        return Err(NfeError::InvalidField(field));
    }
    Ok(())
}

fn write_address(xml: &mut String, node: &str, address: &Address) {
    let _ = write!(xml, "<{node}>");
    tag(xml, "xLgr", &address.logradouro);
    tag(xml, "nro", &address.numero);
    optional_tag(xml, "xCpl", &address.complemento);
    tag(xml, "xBairro", &address.bairro);
    tag(xml, "cMun", &address.codigo_municipio);
    tag(xml, "xMun", &address.municipio);
    tag(xml, "UF", &address.uf);
    tag(xml, "CEP", &address.cep);
    tag(xml, "cPais", &address.codigo_pais);
    tag(xml, "xPais", &address.pais);
    optional_tag(xml, "fone", &address.telefone);
    let _ = write!(xml, "</{node}>");
}

fn write_tax(xml: &mut String, tax: &NfeTax) -> Result<(), NfeError> {
    xml.push_str("<imposto><ICMS>");
    match &tax.icms {
        IcmsTax::Icms00 {
            origem,
            modalidade_bc,
            base,
            aliquota,
            valor,
        } => {
            xml.push_str("<ICMS00>");
            tag(xml, "orig", origem.to_string());
            tag(xml, "CST", "00");
            tag(xml, "modBC", modalidade_bc.to_string());
            tag(xml, "vBC", base.format(2)?);
            tag(xml, "pICMS", aliquota.format(4)?);
            tag(xml, "vICMS", valor.format(2)?);
            xml.push_str("</ICMS00>");
        }
        IcmsTax::Icms40 { origem, cst } => {
            xml.push_str("<ICMS40>");
            tag(xml, "orig", origem.to_string());
            tag(xml, "CST", cst);
            xml.push_str("</ICMS40>");
        }
        IcmsTax::IcmsSn102 { origem } => {
            xml.push_str("<ICMSSN102>");
            tag(xml, "orig", origem.to_string());
            tag(xml, "CSOSN", "102");
            xml.push_str("</ICMSSN102>");
        }
    }
    xml.push_str("</ICMS><PIS>");
    write_contribution(xml, "PISAliq", "PISNT", &tax.pis)?;
    xml.push_str("</PIS><COFINS>");
    write_cofins(xml, &tax.cofins)?;
    xml.push_str("</COFINS></imposto>");
    Ok(())
}

fn write_contribution(
    xml: &mut String,
    aliquot_tag: &str,
    nt_tag: &str,
    tax: &PisTax,
) -> Result<(), NfeError> {
    match tax {
        PisTax::Aliquota {
            cst,
            base,
            aliquota,
            valor,
        } => {
            let _ = write!(xml, "<{aliquot_tag}>");
            tag(xml, "CST", cst);
            tag(xml, "vBC", base.format(2)?);
            tag(xml, "pPIS", aliquota.format(4)?);
            tag(xml, "vPIS", valor.format(2)?);
            let _ = write!(xml, "</{aliquot_tag}>");
        }
        PisTax::NaoTributado { cst } => {
            let _ = write!(xml, "<{nt_tag}>");
            tag(xml, "CST", cst);
            let _ = write!(xml, "</{nt_tag}>");
        }
    }
    Ok(())
}

fn write_cofins(xml: &mut String, tax: &CofinsTax) -> Result<(), NfeError> {
    match tax {
        CofinsTax::Aliquota {
            cst,
            base,
            aliquota,
            valor,
        } => {
            xml.push_str("<COFINSAliq>");
            tag(xml, "CST", cst);
            tag(xml, "vBC", base.format(2)?);
            tag(xml, "pCOFINS", aliquota.format(4)?);
            tag(xml, "vCOFINS", valor.format(2)?);
            xml.push_str("</COFINSAliq>");
        }
        CofinsTax::NaoTributado { cst } => {
            xml.push_str("<COFINSNT>");
            tag(xml, "CST", cst);
            xml.push_str("</COFINSNT>");
        }
    }
    Ok(())
}

impl Nfe {
    /// Chave NF-e calculada pelos dados do IDE e pelo gerador de chave já existente em `util`.
    pub fn access_key(&self) -> Result<String, NfeError> {
        let ide = &self.ide;
        if ide.c_nf.len() != 8 || !ide.c_nf.bytes().all(|b| b.is_ascii_digit()) {
            return Err(NfeError::InvalidField("cNF"));
        }
        validate_doc(&self.emitente.cnpj, "CNPJ emitente", &[14])?;
        let aamm = format!(
            "{:02}{:02}",
            ide.data_emissao.year % 100,
            ide.data_emissao.month
        );
        let numeric_code = if ide.c_nf == "00000000" {
            -2 // util usa -2 para preservar código cNF igual a zero, sem gerar outro valor.
        } else {
            ide.c_nf
                .parse::<i64>()
                .map_err(|_| NfeError::InvalidField("cNF"))?
        };
        let key = gerar_chave_acesso(
            i32::from(ide.c_uf),
            &aamm,
            &self.emitente.cnpj,
            55,
            i32::from(ide.serie),
            i64::from(ide.numero),
            i32::from(ide.tipo_emissao),
            numeric_code,
            None,
        )
        .ok_or(NfeError::InvalidAccessKey)?;
        if !validar_chave(&key) {
            return Err(NfeError::InvalidAccessKey);
        }
        Ok(key)
    }

    /// Serializa XML UTF-8 determinístico em ordem de elementos do leiaute NF-e 4.00.
    pub fn to_xml(&self) -> Result<String, NfeError> {
        if self.itens.is_empty() {
            return Err(NfeError::EmptyItems);
        }
        if self.ide.serie > 999 || self.ide.numero > 999_999_999 || self.ide.tipo_emissao > 9 {
            return Err(NfeError::InvalidField("serie/nNF/tpEmis"));
        }
        if self.ide.tipo_operacao > 1
            || !(1..=3).contains(&self.ide.destino_operacao)
            || !(1..=4).contains(&self.ide.finalidade)
            || self.ide.consumidor_final > 1
            || self.ide.ambiente == 0
            || self.ide.ambiente > 2
            || self.ide.municipio_fato_gerador.len() != 7
            || !self
                .ide
                .municipio_fato_gerador
                .bytes()
                .all(|b| b.is_ascii_digit())
            || self.ide.versao_processo.is_empty()
        {
            return Err(NfeError::InvalidField("ide"));
        }
        if !(1..=3).contains(&self.emitente.regime_tributario) {
            return Err(NfeError::InvalidField("CRT"));
        }
        if !match self.destinatario.documento.len() {
            11 => crate::util::validar_cpf_dfe(&self.destinatario.documento),
            14 => crate::util::validar_cnpj_dfe(&self.destinatario.documento),
            _ => false,
        } {
            return Err(NfeError::InvalidField("documento destinatário"));
        }
        if self.pagamento.detalhes.is_empty() {
            return Err(NfeError::InvalidField("pag.detPag"));
        }
        let key = self.access_key()?;
        let mut xml = String::from(
            "<NFe xmlns=\"http://www.portalfiscal.inf.br/nfe\"><infNFe versao=\"4.00\" Id=\"NFe",
        );
        xml.push_str(&key);
        xml.push_str("\">");
        xml.push_str("<ide>");
        tag(&mut xml, "cUF", format!("{:02}", self.ide.c_uf));
        tag(&mut xml, "cNF", &self.ide.c_nf);
        tag(&mut xml, "natOp", &self.ide.natureza_operacao);
        tag(&mut xml, "mod", "55");
        tag(&mut xml, "serie", self.ide.serie.to_string());
        tag(&mut xml, "nNF", self.ide.numero.to_string());
        tag(&mut xml, "dhEmi", self.ide.data_emissao.xml()?);
        tag(&mut xml, "tpNF", self.ide.tipo_operacao.to_string());
        tag(&mut xml, "idDest", self.ide.destino_operacao.to_string());
        tag(&mut xml, "cMunFG", &self.ide.municipio_fato_gerador);
        tag(&mut xml, "tpImp", self.ide.tipo_impressao.to_string());
        tag(&mut xml, "tpEmis", self.ide.tipo_emissao.to_string());
        tag(&mut xml, "cDV", key[43..].to_string());
        tag(&mut xml, "tpAmb", self.ide.ambiente.to_string());
        tag(&mut xml, "finNFe", self.ide.finalidade.to_string());
        tag(&mut xml, "indFinal", self.ide.consumidor_final.to_string());
        tag(&mut xml, "indPres", self.ide.presenca_comprador.to_string());
        tag(&mut xml, "procEmi", self.ide.processo_emissao.to_string());
        tag(&mut xml, "verProc", &self.ide.versao_processo);
        xml.push_str("</ide><emit>");
        tag(&mut xml, "CNPJ", &self.emitente.cnpj);
        tag(&mut xml, "xNome", &self.emitente.nome);
        optional_tag(&mut xml, "xFant", &self.emitente.nome_fantasia);
        write_address(&mut xml, "enderEmit", &self.emitente.endereco);
        tag(&mut xml, "IE", &self.emitente.inscricao_estadual);
        tag(&mut xml, "CRT", self.emitente.regime_tributario.to_string());
        xml.push_str("</emit><dest>");
        validate_doc(
            &self.destinatario.documento,
            "documento destinatário",
            &[11, 14],
        )?;
        tag(
            &mut xml,
            if self.destinatario.documento.len() == 11 {
                "CPF"
            } else {
                "CNPJ"
            },
            &self.destinatario.documento,
        );
        tag(&mut xml, "xNome", &self.destinatario.nome);
        write_address(&mut xml, "enderDest", &self.destinatario.endereco);
        tag(
            &mut xml,
            "indIEDest",
            self.destinatario.indicador_ie.to_string(),
        );
        optional_tag(&mut xml, "IE", &self.destinatario.inscricao_estadual);
        optional_tag(&mut xml, "email", &self.destinatario.email);
        xml.push_str("</dest>");
        let mut expected_item = 1u16;
        for item in &self.itens {
            if item.numero != expected_item {
                return Err(NfeError::InvalidItemSequence);
            }
            if item.produto.ncm.len() != 8
                || !item.produto.ncm.bytes().all(|b| b.is_ascii_digit())
                || item.produto.cfop.len() != 4
                || !item.produto.cfop.bytes().all(|b| b.is_ascii_digit())
                || item.produto.codigo.is_empty()
                || item.produto.unidade_comercial.is_empty()
                || item.produto.unidade_tributavel.is_empty()
            {
                return Err(NfeError::InvalidField("det.prod"));
            }
            expected_item = expected_item
                .checked_add(1)
                .ok_or(NfeError::InvalidItemSequence)?;
            xml.push_str("<det nItem=\"");
            let _ = write!(xml, "{}\">", item.numero);
            xml.push_str("<prod>");
            tag(&mut xml, "cProd", &item.produto.codigo);
            tag(
                &mut xml,
                "cEAN",
                item.produto.gtin.as_deref().unwrap_or("SEM GTIN"),
            );
            tag(&mut xml, "xProd", &item.produto.descricao);
            tag(&mut xml, "NCM", &item.produto.ncm);
            tag(&mut xml, "CFOP", &item.produto.cfop);
            tag(&mut xml, "uCom", &item.produto.unidade_comercial);
            tag(&mut xml, "qCom", item.produto.quantidade.format(4)?);
            tag(&mut xml, "vUnCom", item.produto.valor_unitario.format(10)?);
            tag(&mut xml, "vProd", item.produto.valor_produto.format(2)?);
            tag(
                &mut xml,
                "cEANTrib",
                item.produto.gtin.as_deref().unwrap_or("SEM GTIN"),
            );
            tag(&mut xml, "uTrib", &item.produto.unidade_tributavel);
            tag(
                &mut xml,
                "qTrib",
                item.produto.quantidade_tributavel.format(4)?,
            );
            tag(
                &mut xml,
                "vUnTrib",
                item.produto.valor_unitario_tributavel.format(10)?,
            );
            tag(&mut xml, "indTot", item.produto.indicador_total.to_string());
            xml.push_str("</prod>");
            write_tax(&mut xml, &item.imposto)?;
            xml.push_str("</det>");
        }
        xml.push_str("<total><ICMSTot>");
        for (name, value) in [
            ("vBC", self.total.base_icms),
            ("vICMS", self.total.valor_icms),
            ("vICMSDeson", self.total.valor_icms_desonerado),
            ("vFCP", self.total.valor_fcp),
            ("vBCST", self.total.base_icms_st),
            ("vST", self.total.valor_icms_st),
            ("vFCPST", self.total.valor_fcp_st),
            ("vFCPSTRet", self.total.valor_fcp_st_retido),
            ("vProd", self.total.valor_produtos),
            ("vFrete", self.total.valor_frete),
            ("vSeg", self.total.valor_seguro),
            ("vDesc", self.total.valor_desconto),
            ("vII", self.total.valor_ii),
            ("vIPI", self.total.valor_ipi),
            ("vIPIDevol", self.total.valor_ipi_devolvido),
            ("vPIS", self.total.valor_pis),
            ("vCOFINS", self.total.valor_cofins),
            ("vOutro", self.total.valor_outras_despesas),
            ("vNF", self.total.valor_nota),
            ("vTotTrib", self.total.valor_total_tributos),
        ] {
            tag(&mut xml, name, value.format(2)?);
        }
        xml.push_str("</ICMSTot></total><transp>");
        tag(
            &mut xml,
            "modFrete",
            self.transporte.modalidade_frete.to_string(),
        );
        if let Some(carrier) = &self.transporte.transportador {
            xml.push_str("<transporta>");
            if let Some(doc) = &carrier.documento {
                validate_doc(doc, "documento transportador", &[11, 14])?;
                tag(&mut xml, if doc.len() == 11 { "CPF" } else { "CNPJ" }, doc);
            }
            tag(&mut xml, "xNome", &carrier.nome);
            optional_tag(&mut xml, "IE", &carrier.inscricao_estadual);
            optional_tag(&mut xml, "xEnder", &carrier.endereco);
            optional_tag(&mut xml, "xMun", &carrier.municipio);
            optional_tag(&mut xml, "UF", &carrier.uf);
            xml.push_str("</transporta>");
        }
        for volume in &self.transporte.volumes {
            xml.push_str("<vol>");
            tag(&mut xml, "qVol", volume.quantidade.to_string());
            optional_tag(&mut xml, "esp", &volume.especie);
            optional_tag(&mut xml, "marca", &volume.marca);
            optional_tag(&mut xml, "nVol", &volume.numeracao);
            tag(&mut xml, "pesoL", volume.peso_liquido.format(3)?);
            tag(&mut xml, "pesoB", volume.peso_bruto.format(3)?);
            xml.push_str("</vol>");
        }
        xml.push_str("</transp>");
        if let Some(billing) = &self.cobranca {
            xml.push_str("<cobr>");
            if let Some(invoice) = &billing.fatura {
                xml.push_str("<fat>");
                tag(&mut xml, "nFat", &invoice.numero_fatura);
                tag(&mut xml, "vOrig", invoice.valor_original.format(2)?);
                tag(&mut xml, "vDesc", invoice.valor_desconto.format(2)?);
                tag(&mut xml, "vLiq", invoice.valor_liquido.format(2)?);
                xml.push_str("</fat>");
            }
            let mut previous_number: Option<&str> = None;
            for installment in &billing.duplicatas {
                if installment.numero.is_empty()
                    || installment.numero.len() > 60
                    || !valid_iso_date(&installment.vencimento)
                    || previous_number.is_some_and(|last| last >= installment.numero.as_str())
                {
                    return Err(NfeError::InvalidField("cobr.dup"));
                }
                previous_number = Some(&installment.numero);
                xml.push_str("<dup>");
                tag(&mut xml, "nDup", &installment.numero);
                tag(&mut xml, "dVenc", &installment.vencimento);
                tag(&mut xml, "vDup", installment.valor.format(2)?);
                xml.push_str("</dup>");
            }
            xml.push_str("</cobr>");
        }
        xml.push_str("<pag>");
        for payment in &self.pagamento.detalhes {
            if payment.meio_pagamento.len() != 2
                || !payment.meio_pagamento.bytes().all(|b| b.is_ascii_digit())
                || payment
                    .indicador_pagamento
                    .is_some_and(|indicator| indicator > 1)
            {
                return Err(NfeError::InvalidField("detPag"));
            }
            xml.push_str("<detPag>");
            if let Some(ind) = payment.indicador_pagamento {
                tag(&mut xml, "indPag", ind.to_string());
            }
            tag(&mut xml, "tPag", &payment.meio_pagamento);
            tag(&mut xml, "vPag", payment.valor.format(2)?);
            xml.push_str("</detPag>");
        }
        xml.push_str("</pag>");
        if let Some(additional) = &self.informacoes_adicionais {
            if additional.contribuinte.is_some() || additional.fisco.is_some() {
                xml.push_str("<infAdic>");
                optional_tag(&mut xml, "infAdFisco", &additional.fisco);
                optional_tag(&mut xml, "infCpl", &additional.contribuinte);
                xml.push_str("</infAdic>");
            }
        }
        xml.push_str("</infNFe></NFe>");
        Ok(xml)
    }

    /// Assina a NF-e com RSA-SHA1 conforme o perfil XMLDSig usado pelo leiaute NF-e.
    /// `private_key_pem` aceita chave RSA PKCS#8/PKCS#1 sem senha; `certificate_der`
    /// deve conter o certificado X.509 DER correspondente à chave privada.
    #[cfg(feature = "std")]
    pub fn to_xml_signed(
        &self,
        private_key_pem: &str,
        certificate_der: &[u8],
    ) -> Result<String, NfeError> {
        signature::sign_nfe(self, private_key_pem, certificate_der)
    }
    /// Assina usando a chave e o certificado mantidos em memória por `A1Identity`.
    #[cfg(feature = "std")]
    pub fn to_xml_signed_with_a1(&self, identity: &sefaz::A1Identity) -> Result<String, NfeError> {
        identity.sign_nfe(self)
    }
}

fn valid_iso_date(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return false;
    }
    if !bytes[..4].iter().all(u8::is_ascii_digit)
        || !bytes[5..7].iter().all(u8::is_ascii_digit)
        || !bytes[8..10].iter().all(u8::is_ascii_digit)
    {
        return false;
    }
    let (Ok(year), Ok(month), Ok(day)) = (
        value[0..4].parse::<u16>(),
        value[5..7].parse::<u8>(),
        value[8..10].parse::<u8>(),
    ) else {
        return false;
    };
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    (1..=days).contains(&day)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn address() -> Address {
        Address {
            logradouro: "Rua <A> & B".into(),
            numero: "100".into(),
            complemento: None,
            bairro: "Centro".into(),
            codigo_municipio: "3550308".into(),
            municipio: "São Paulo".into(),
            uf: "SP".into(),
            cep: "01001000".into(),
            codigo_pais: "1058".into(),
            pais: "BRASIL".into(),
            telefone: None,
        }
    }

    pub(crate) fn valid_invoice() -> Nfe {
        let date = EmissionDateTime {
            year: 2026,
            month: 11,
            day: 30,
            hour: 12,
            minute: 30,
            second: 0,
            offset: "-03:00".into(),
        };
        let amount = Decimal::new(1250, 2);
        Nfe {
            ide: NfeIde {
                c_uf: 35,
                c_nf: "12345678".into(),
                natureza_operacao: "VENDA DE MERCADORIA".into(),
                serie: 1,
                numero: 25,
                data_emissao: date,
                tipo_operacao: 1,
                destino_operacao: 1,
                municipio_fato_gerador: "3550308".into(),
                tipo_impressao: 1,
                tipo_emissao: 1,
                finalidade: 1,
                consumidor_final: 1,
                presenca_comprador: 1,
                processo_emissao: 0,
                versao_processo: "acbr-rust 0.1".into(),
                ambiente: 2,
            },
            emitente: NfeEmitter {
                cnpj: "11222333000181".into(),
                nome: "Emitente & Cia".into(),
                nome_fantasia: None,
                endereco: address(),
                inscricao_estadual: "110042490114".into(),
                regime_tributario: 3,
            },
            destinatario: NfeRecipient {
                documento: "12345678909".into(),
                nome: "Consumidor".into(),
                endereco: address(),
                indicador_ie: 9,
                inscricao_estadual: None,
                email: Some("nf@example.test".into()),
            },
            itens: vec![NfeItem {
                numero: 1,
                produto: NfeProduct {
                    codigo: "P1".into(),
                    gtin: None,
                    descricao: "Produto de teste".into(),
                    ncm: "22030000".into(),
                    cfop: "5102".into(),
                    unidade_comercial: "UN".into(),
                    quantidade: Decimal::new(1, 0),
                    valor_unitario: amount,
                    valor_produto: amount,
                    unidade_tributavel: "UN".into(),
                    quantidade_tributavel: Decimal::new(1, 0),
                    valor_unitario_tributavel: amount,
                    indicador_total: 1,
                },
                imposto: NfeTax {
                    icms: IcmsTax::Icms00 {
                        origem: 0,
                        modalidade_bc: 3,
                        base: amount,
                        aliquota: Decimal::new(1800, 2),
                        valor: Decimal::new(225, 2),
                    },
                    pis: PisTax::Aliquota {
                        cst: "01".into(),
                        base: amount,
                        aliquota: Decimal::new(165, 2),
                        valor: Decimal::new(21, 2),
                    },
                    cofins: CofinsTax::Aliquota {
                        cst: "01".into(),
                        base: amount,
                        aliquota: Decimal::new(760, 2),
                        valor: Decimal::new(95, 2),
                    },
                },
            }],
            total: NfeIcmsTotal {
                base_icms: amount,
                valor_icms: Decimal::new(225, 2),
                valor_produtos: amount,
                valor_pis: Decimal::new(21, 2),
                valor_cofins: Decimal::new(95, 2),
                valor_nota: amount,
                ..Default::default()
            },
            transporte: NfeTransport {
                modalidade_frete: 9,
                transportador: None,
                volumes: vec![],
            },
            pagamento: NfePayment {
                detalhes: vec![NfePaymentDetail {
                    indicador_pagamento: Some(0),
                    meio_pagamento: "01".into(),
                    valor: amount,
                }],
            },
            cobranca: None,
            informacoes_adicionais: None,
        }
    }

    #[test]
    fn serializes_ordered_nfe_400_with_escaped_values_and_required_groups() {
        let xml = valid_invoice().to_xml().unwrap();
        assert!(xml.starts_with(
            "<NFe xmlns=\"http://www.portalfiscal.inf.br/nfe\"><infNFe versao=\"4.00\" Id=\"NFe"
        ));
        assert!(xml.contains("<mod>55</mod><serie>1</serie><nNF>25</nNF>"));
        assert!(xml.contains("Rua &lt;A&gt; &amp; B"));
        for required in [
            "<emit>",
            "<dest>",
            "<det nItem=\"1\">",
            "<ICMS00>",
            "<PISAliq>",
            "<COFINSAliq>",
            "<ICMSTot>",
            "<transp>",
            "<pag>",
        ] {
            assert!(xml.contains(required), "missing {required}");
        }
        assert!(xml.find("<ide>").unwrap() < xml.find("<emit>").unwrap());
        assert!(xml.find("<emit>").unwrap() < xml.find("<dest>").unwrap());
        assert!(xml.find("<dest>").unwrap() < xml.find("<det ").unwrap());
        assert!(
            xml.contains("<qCom>1.0000</qCom><vUnCom>12.5000000000</vUnCom><vProd>12.50</vProd>")
        );
    }

    #[test]
    fn serializes_billing_installments_and_additional_information_in_layout_order() {
        let mut invoice = valid_invoice();
        invoice.cobranca = Some(NfeBilling {
            fatura: Some(NfeInvoiceBilling {
                numero_fatura: "FAT-2026-01".into(),
                valor_original: Decimal::new(1250, 2),
                valor_desconto: Decimal::new(50, 2),
                valor_liquido: Decimal::new(1200, 2),
            }),
            duplicatas: vec![NfeInstallment {
                numero: "001".into(),
                vencimento: "2026-12-30".into(),
                valor: Decimal::new(1200, 2),
            }],
        });
        invoice.informacoes_adicionais = Some(NfeAdditionalInfo {
            contribuinte: Some("Pedido 123".into()),
            fisco: Some("Fiscalização estadual".into()),
        });
        let xml = invoice.to_xml().unwrap();
        assert!(xml.contains("<fat><nFat>FAT-2026-01</nFat><vOrig>12.50</vOrig><vDesc>0.50</vDesc><vLiq>12.00</vLiq></fat>"));
        assert!(
            xml.contains("<dup><nDup>001</nDup><dVenc>2026-12-30</dVenc><vDup>12.00</vDup></dup>")
        );
        assert!(xml
            .contains("<infAdFisco>Fiscalização estadual</infAdFisco><infCpl>Pedido 123</infCpl>"));
        assert!(xml.find("</transp><cobr>").unwrap() < xml.find("</cobr><pag>").unwrap());
        assert!(xml.find("</pag><infAdic>").unwrap() < xml.find("</infAdic>").unwrap());
    }

    #[test]
    fn rejects_invalid_installment_dates_and_order() {
        let mut invoice = valid_invoice();
        invoice.cobranca = Some(NfeBilling {
            fatura: None,
            duplicatas: vec![NfeInstallment {
                numero: "1".into(),
                vencimento: "2026-02-30".into(),
                valor: Decimal::new(100, 2),
            }],
        });
        assert_eq!(invoice.to_xml(), Err(NfeError::InvalidField("cobr.dup")));
    }

    #[test]
    fn access_key_is_44_digits_and_matches_inf_nfe_id_and_dv() {
        let invoice = valid_invoice();
        let key = invoice.access_key().unwrap();
        assert_eq!(key.len(), 44);
        assert!(key.bytes().all(|b| b.is_ascii_digit()));
        assert!(validar_chave(&key));
        let xml = invoice.to_xml().unwrap();
        assert!(xml.contains(&format!("Id=\"NFe{key}\"")));
        assert!(xml.contains(&format!("<cDV>{}</cDV>", &key[43..])));
    }

    #[test]
    fn rejects_nonsequential_items_and_invalid_access_key_inputs() {
        let mut invoice = valid_invoice();
        invoice.itens[0].numero = 2;
        assert_eq!(invoice.to_xml(), Err(NfeError::InvalidItemSequence));
        let mut invoice = valid_invoice();
        invoice.ide.c_nf = "123".into();
        assert_eq!(invoice.access_key(), Err(NfeError::InvalidField("cNF")));
    }

    #[cfg(feature = "std")]
    #[test]
    fn creates_and_verifies_enveloped_rsa_sha1_signature_with_matching_x509() {
        use base64::{engine::general_purpose::STANDARD, Engine as _};
        use rsa::{
            pkcs1v15::{Signature, VerifyingKey},
            pkcs8::DecodePublicKey,
            signature::Verifier,
            PublicKey,
        };
        use sha1::Digest as _;
        use sha1_sign::Sha1;
        use x509_cert::der::{Decode, Encode};

        let private_key = include_str!("testdata/test-private-key.pem");
        let certificate_der = include_bytes!("testdata/test-certificate.der");
        let xml = valid_invoice()
            .to_xml_signed(private_key, certificate_der)
            .unwrap();
        assert!(xml.contains("</infNFe><Signature xmlns=\"http://www.w3.org/2000/09/xmldsig#\">"));
        assert!(xml.ends_with("</Signature></NFe>"));

        let signed_info_start = xml.find("<SignedInfo ").unwrap();
        let signed_info_end = xml.find("</SignedInfo>").unwrap() + "</SignedInfo>".len();
        let signed_info = &xml[signed_info_start..signed_info_end];
        let signed_info_c14n = canonicalize_xml(signed_info).unwrap();
        let signature_start = xml.find("<SignatureValue>").unwrap() + "<SignatureValue>".len();
        let signature_end = xml.find("</SignatureValue>").unwrap();
        let signature_bytes = STANDARD
            .decode(&xml[signature_start..signature_end])
            .unwrap();
        let signature = Signature::try_from(signature_bytes.as_slice()).unwrap();

        let certificate = x509_cert::Certificate::from_der(certificate_der).unwrap();
        let spki = certificate
            .tbs_certificate
            .subject_public_key_info
            .to_der()
            .unwrap();
        let public_key = PublicKey::from_public_key_der(&spki).unwrap();
        VerifyingKey::<Sha1>::new(public_key)
            .verify(&signed_info_c14n, &signature)
            .unwrap();
        let certificate_value = STANDARD.encode(certificate_der);
        assert!(xml.contains(&format!(
            "<X509Certificate>{certificate_value}</X509Certificate>"
        )));
        let inf_start = xml.find("<infNFe ").unwrap();
        let inf_end = xml.find("</infNFe>").unwrap() + "</infNFe>".len();
        let key = valid_invoice().access_key().unwrap();
        let inf_fragment = xml[inf_start..inf_end].replacen(
            "<infNFe ",
            &format!("<infNFe xmlns=\"{NFE_NAMESPACE}\" "),
            1,
        );
        let inf_c14n = canonicalize_xml(&inf_fragment).unwrap();
        let digest = STANDARD.encode(sha1::Sha1::digest(inf_c14n));
        assert!(xml.contains(&format!("<Reference URI=\"#NFe{key}\">")));
        assert!(xml.contains(&format!("<DigestValue>{digest}</DigestValue>")));
        let tampered_xml = xml.replace("Produto de teste", "Produto adulterado");
        let (valid, output) = verify_test_signature(&tampered_xml, "infNFe", false);
        assert!(
            !valid,
            "independent verifier accepted a modified signed invoice: {output}"
        );
    }

    #[cfg(feature = "std")]
    #[test]
    fn signs_invoice_directly_from_pkcs12_identity() {
        let identity = sefaz::A1Identity::from_pkcs12_der(
            include_bytes!("testdata/test-identity.p12"),
            "fixture-password",
        )
        .unwrap();
        let xml = valid_invoice().to_xml_signed_with_a1(&identity).unwrap();
        let pem_xml = valid_invoice()
            .to_xml_signed(
                include_str!("testdata/test-private-key.pem"),
                include_bytes!("testdata/test-certificate.der"),
            )
            .unwrap();
        assert_eq!(xml, pem_xml);
        assert!(xml.contains("<Signature xmlns=\"http://www.w3.org/2000/09/xmldsig#\">"));
        assert!(xml.contains("<X509Certificate>"));
        assert!(xml.ends_with("</Signature></NFe>"));
    }

    #[cfg(feature = "std")]
    fn write_test_xml(xml: &str, suffix: &str) -> std::path::PathBuf {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "acbr-dfe-{}-{}-{suffix}.xml",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::write(&path, xml).unwrap();
        path
    }

    #[cfg(feature = "std")]
    fn run_independent_tool(script: &str, args: &[&str]) -> std::process::Output {
        use std::process::Command;
        #[cfg(windows)]
        let script_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests")
            .join("scripts")
            .join(script);
        #[cfg(windows)]
        {
            Command::new("powershell.exe")
                .args(["-NoLogo", "-NoProfile", "-NonInteractive", "-File"])
                .arg(script_path)
                .args(args)
                .output()
                .expect("PowerShell is required to run independent NF-e validation")
        }
        #[cfg(not(windows))]
        {
            let xml = args.first().expect("XML path argument");
            match script {
                "validate-nfe-xsd.ps1" => Command::new("xmllint")
                    .args(["--noout", "--schema"])
                    .arg(args.get(1).expect("XSD path argument"))
                    .arg(xml)
                    .output()
                    .expect("xmllint is required; install libxml2-utils"),
                _ => panic!("unknown independent verification script"),
            }
        }
    }

    #[cfg(feature = "std")]
    pub(super) fn verify_test_signature(
        xml: &str,
        id_attr: &str,
        use_external_cert: bool,
    ) -> (bool, String) {
        let path = write_test_xml(xml, "sig");
        let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let cert_path = manifest.join("src/nfe/testdata/test-certificate.der");
        #[cfg(windows)]
        let output = {
            let _ = id_attr;
            let path_str = path.to_string_lossy().into_owned();
            let cert_str = cert_path.to_string_lossy().into_owned();
            if use_external_cert {
                run_independent_tool("verify-nfe-signature.ps1", &[&path_str, &cert_str])
            } else {
                run_independent_tool("verify-nfe-signature.ps1", &[&path_str])
            }
        };
        #[cfg(not(windows))]
        let output = {
            let _ = use_external_cert;
            std::process::Command::new("xmlsec1")
                .args(["--verify", "--insecure", "--id-attr:Id", id_attr])
                .arg("--pubkey-cert-der")
                .arg(cert_path)
                .arg(&path)
                .output()
                .expect("xmlsec1 is required to independently verify XMLDSig")
        };
        let _ = std::fs::remove_file(path);
        (
            output.status.success(),
            format!(
                "{}{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            ),
        )
    }

    #[cfg(feature = "std")]
    pub(super) fn validate_test_xsd(xml: &str, schema: &str) -> std::process::Output {
        let schema = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/schemas")
            .join(schema);
        let path = write_test_xml(xml, "xsd");
        let output = run_independent_tool(
            "validate-nfe-xsd.ps1",
            &[path.to_str().unwrap(), schema.to_str().unwrap()],
        );
        let _ = std::fs::remove_file(path);
        output
    }

    #[cfg(feature = "std")]
    #[test]
    fn pinned_official_xsd_bundles_match_documented_sha256() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/schemas");
        let expected = [
            (
                "PL_010h_v1.03/nfe_v4.00.xsd",
                "920fd7c04a35b49d0b7f56792e650e63cef76cf1b23f10995b1bbec1f0202774",
            ),
            (
                "PL_010h_v1.03/leiauteNFe_v4.00.xsd",
                "f1bedcdf38e8f6536be2f1a3fb8fb5c27a23364f62a8f7dab0ff884635a000e6",
            ),
            (
                "PL_010h_v1.03/tiposBasico_v4.00.xsd",
                "772619c85723e598840667ca66e7298a250442df47eeb94b397d2a333ce62047",
            ),
            (
                "PL_010h_v1.03/DFeTiposBasicos_v1.00.xsd",
                "22cc19e1bb09808ec475d0ad830303699cbf167d630e57023f7d7f1e7c2cb1cc",
            ),
            (
                "PL_010h_v1.03/xmldsig-core-schema_v1.01.xsd",
                "78f924e7c9cbeb1e4be900b3b1e7faf2d901972635842980fd43dabb533c512b",
            ),
            (
                "Evento_Canc_PL_v1.01/e110111_v1.00.xsd",
                "56fcdad336b281a9de5e7aae27850bc2c5bd7714e267c891e1b4d0dc227c65da",
            ),
            (
                "Evento_Canc_PL_v1.01/envEventoCancNFe_v1.00.xsd",
                "d3f1550b1c3fa6974690cc27e5b74a55fbec3dd11ecdd2992fbcd248b015d534",
            ),
            (
                "Evento_Canc_PL_v1.01/eventoCancNFe_v1.00.xsd",
                "3e5a2840a42f1f66bbbcb21066dcde6aa90407c1ef05456ad9ac38456d96982d",
            ),
            (
                "Evento_Canc_PL_v1.01/leiauteEventoCancNFe_v1.00.xsd",
                "9426ec0d8e3ce441c78d61cf2bd8b6910b7b1cc377a0b337a5a1a9dbe438a66f",
            ),
            (
                "Evento_Canc_PL_v1.01/tiposBasico_v1.03.xsd",
                "486f7b7e2ac053eddf87661858fbeb171f8dce2e805d501d388665269c95dbf3",
            ),
            (
                "Evento_Canc_PL_v1.01/xmldsig-core-schema_v1.01.xsd",
                "8ce2a385b593c85acf09cb03521f9e730dad2b2e6a5d02cc6f5b688ca94ce230",
            ),
            (
                "Evento_CCe_PL_v1.01/CCe_v1.00.xsd",
                "9c98e1375c5dcf792e1f5dcd9ce4d1f5a76f45dd1edc285b5a26574d0743e1a1",
            ),
            (
                "Evento_CCe_PL_v1.01/e110110_v1.00.xsd",
                "0a56d7efa780579eb82f28c2069748bad1bf0fdbae57f3c59b0a198cecf3b718",
            ),
            (
                "Evento_CCe_PL_v1.01/envCCe_v1.00.xsd",
                "342664616e7c3ca9b697038c869b7803d9c297d722e79e230efbdb1083a189bf",
            ),
            (
                "Evento_CCe_PL_v1.01/leiauteCCe_v1.00.xsd",
                "af28107e2e1ab55ee77aaa5bba5e409e3679d8382d69c6cc1d6b0d4af8dbb56c",
            ),
            (
                "Evento_CCe_PL_v1.01/procCCeNFe_v1.00.xsd",
                "f86f4b435af3c0853141b8349dbbef7d1d162f5be1bc0c5c2bff152f0a6f26aa",
            ),
            (
                "Evento_CCe_PL_v1.01/retEnvCCe_v1.00.xsd",
                "ac045c25a61ca693770491d97a60727bc40c07cd175d4b0514fd69cd59e6fd3e",
            ),
            (
                "Evento_CCe_PL_v1.01/tiposBasico_v1.03.xsd",
                "1456f384d8eeab66648ba079b231a95376938afdd7f3cb288a33b7eb2768c7dd",
            ),
            (
                "Evento_CCe_PL_v1.01/xmldsig-core-schema_v1.01.xsd",
                "8ce2a385b593c85acf09cb03521f9e730dad2b2e6a5d02cc6f5b688ca94ce230",
            ),
            (
                "Evento_Manifestacao_PL_v1.01/confRecebto_v1.00.xsd",
                "4447b9910e522b8ec31e51a976bc1d557f9fb7890f88374cd452e18a23d2a741",
            ),
            (
                "Evento_Manifestacao_PL_v1.01/e210200_v1.00.xsd",
                "afe48b729cdefbdf122d1dee81382aa7832b9bdf1596ed4de6c5451070071b98",
            ),
            (
                "Evento_Manifestacao_PL_v1.01/e210210_v1.00.xsd",
                "ebc9171b9b64192599270cafdf51e13756b09cebce83d2e78ac0140dee4003e7",
            ),
            (
                "Evento_Manifestacao_PL_v1.01/e210220_v1.00.xsd",
                "636e742e2f6784b8626a8f3b284d3eac01e2ea28a1fb8a56d9d847e5b92abcfd",
            ),
            (
                "Evento_Manifestacao_PL_v1.01/e210240_v1.00.xsd",
                "e7df7243f0a6d5b7b590e5251b83f34a52d0ec3a68a8e6b398bcb4cfc862b14e",
            ),
            (
                "Evento_Manifestacao_PL_v1.01/envConfRecebto_v1.00.xsd",
                "92ec44f08ace5eb72af87e631bc72abbc9c66cc6c86fe840d5ada1356d7e38c6",
            ),
            (
                "Evento_Manifestacao_PL_v1.01/leiauteConfRecebto_v1.00.xsd",
                "84ca61ab131743f7fc5cef5b807d662526b8aeb0184a94c9dc1da5604cb14fe2",
            ),
            (
                "Evento_Manifestacao_PL_v1.01/procConfRecebtoNFe_v1.00.xsd",
                "435c2d17c23c85d558dd991bde340dae7482807c0bb6529997ae987a2baa5118",
            ),
            (
                "Evento_Manifestacao_PL_v1.01/retEnvConfRecebto_v1.00.xsd",
                "72eed24110cccd222db3cc1b35fe8c35ee8ec5de38212b34ebf9b30f5f53782c",
            ),
            (
                "Evento_Manifestacao_PL_v1.01/tiposBasico_v1.03.xsd",
                "1456f384d8eeab66648ba079b231a95376938afdd7f3cb288a33b7eb2768c7dd",
            ),
            (
                "Evento_Manifestacao_PL_v1.01/xmldsig-core-schema_v1.01.xsd",
                "8ce2a385b593c85acf09cb03521f9e730dad2b2e6a5d02cc6f5b688ca94ce230",
            ),
            (
                "Evento_NFe_PL_010d_v1.03/envEvento_v1.00.xsd",
                "e4d61ba81582b5f1f9a2a4b135d33f4c1ec1c8f9138a2343a9abfffa02bb2777",
            ),
            (
                "Evento_NFe_PL_010d_v1.03/leiauteEvento_v1.00.xsd",
                "9a48df8603f685653dfde27dbda72e0f47b5d3c13be0090952f1e82f8d2bc476",
            ),
            (
                "Evento_NFe_PL_010d_v1.03/procEventoNFe_v1.00.xsd",
                "4263ee5d12e7a731efab126310aba4edb25612e5986a1c5dde0c87e6c6173798",
            ),
            (
                "Evento_NFe_PL_010d_v1.03/retEnvEvento_v1.00.xsd",
                "5eb93a244c5b26c983c08f725f8eafaa1923664a992181b9d78f60cc8523fa72",
            ),
            (
                "Evento_NFe_PL_010d_v1.03/tiposBasico_v1.03.xsd",
                "d89d4fe1136f89abc7878b440d91ac0e770fbc128dd35b483284c961d6c3fd5d",
            ),
            (
                "Evento_NFe_PL_010d_v1.03/tiposBasico_v4.00.xsd",
                "e73476a037832fa1b8aea8323de5385d8a6ac4e73f98ac5d0805735a77ec36c2",
            ),
            (
                "Evento_NFe_PL_010d_v1.03/xmldsig-core-schema_v1.01.xsd",
                "f56744a5f51c03f027de13f39f869307091781a9ef1d91b1ebe14719ce28e1ac",
            ),
            (
                "PL_010h_v1.03/procNFe_v4.00.xsd",
                "d61d15303f8ccf77e6e5d77a8153255a6906e0d00385dc5000db19ed3bfa96e0",
            ),
            (
                "PL_010h_v1.03/enviNFe_v4.00.xsd",
                "2abfc6198ece784e7a6a4bd1093002d1513d3dbecd4b51d9a207d4ae81ffc2ef",
            ),
            (
                "PL_010h_v1.03/retEnviNFe_v4.00.xsd",
                "c905bc7690f9171a9183e868b6906edf518a2142531b5977f05d38e7b6768299",
            ),
            (
                "PL_010h_v1.03/consReciNFe_v4.00.xsd",
                "cff8456db0a6fe1195543d731ed9563b0664df2d6135ea77115dcd3069506b5a",
            ),
            (
                "PL_010h_v1.03/retConsReciNFe_v4.00.xsd",
                "90c5381a6468726cf63e3c8bf0593cbe8dcbf121d5c3a160dc987add3d88be47",
            ),
            (
                "Situacao_NFe_PL_010d_v1.03/consSitNFe_v4.00.xsd",
                "44d816a725553a0c53508be919629c9235b42c5d41c358a05be8fdf61945f5c1",
            ),
            (
                "Situacao_NFe_PL_010d_v1.03/retConsSitNFe_v4.00.xsd",
                "8b7188d6fe9e879ca057bfb68600746c7491d2e092e3dc5121a6cd5aa79272d5",
            ),
            (
                "Situacao_NFe_PL_010d_v1.03/leiauteConsSitNFe_v4.00.xsd",
                "646e3a6bd26720b12a1322d5d25181504d82175c3650e14a1120dfb65895b618",
            ),
            (
                "Situacao_NFe_PL_010d_v1.03/tiposBasico_v4.00.xsd",
                "772619c85723e598840667ca66e7298a250442df47eeb94b397d2a333ce62047",
            ),
            (
                "Situacao_NFe_PL_010d_v1.03/xmldsig-core-schema_v1.01.xsd",
                "f56744a5f51c03f027de13f39f869307091781a9ef1d91b1ebe14719ce28e1ac",
            ),
        ];
        for (name, expected_hash) in expected {
            let bytes = std::fs::read(root.join(name)).unwrap();
            let digest = openssl::sha::sha256(&bytes);
            let actual = digest
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<String>();
            assert_eq!(actual, expected_hash, "unexpected schema bytes for {name}");
        }
    }
    #[cfg(feature = "std")]
    #[test]
    fn generated_nfe_validates_against_pinned_official_xsd_and_rejects_invalid_model() {
        let schema = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/schemas/PL_010h_v1.03/nfe_v4.00.xsd");
        let xml = valid_invoice()
            .to_xml_signed(
                include_str!("testdata/test-private-key.pem"),
                include_bytes!("testdata/test-certificate.der"),
            )
            .unwrap();
        let valid_path = write_test_xml(&xml, "valid");
        let schema_string = schema.to_string_lossy().into_owned();
        let valid_path_string = valid_path.to_string_lossy().into_owned();
        let valid = run_independent_tool(
            "validate-nfe-xsd.ps1",
            &[&valid_path_string, &schema_string],
        );
        let _ = std::fs::remove_file(&valid_path);
        assert!(
            valid.status.success(),
            "XSD validator rejected generated NF-e: {}",
            String::from_utf8_lossy(&valid.stderr)
        );

        let invalid_xml = xml.replace("<mod>55</mod>", "<mod>99</mod>");
        let invalid_path = write_test_xml(&invalid_xml, "invalid");
        let invalid_path_string = invalid_path.to_string_lossy().into_owned();
        let rejected = run_independent_tool(
            "validate-nfe-xsd.ps1",
            &[&invalid_path_string, &schema_string],
        );
        let _ = std::fs::remove_file(&invalid_path);
        assert!(
            !rejected.status.success(),
            "XSD validator accepted a deliberately invalid NF-e"
        );
    }

    #[cfg(feature = "std")]
    #[test]
    fn independently_verifies_enveloped_signature_with_system_xml_signature_implementation() {
        let identity = sefaz::A1Identity::from_pkcs12_der(
            include_bytes!("testdata/test-identity.p12"),
            "fixture-password",
        )
        .unwrap();
        let xml = valid_invoice().to_xml_signed_with_a1(&identity).unwrap();
        let (valid, output) = verify_test_signature(&xml, "infNFe", false);
        assert!(
            valid,
            "independent XMLDSig verifier rejected NF-e signature: {output}"
        );
    }
    #[test]
    fn refuses_to_authorize_an_invoice_in_a_different_environment_without_network() {
        let identity = sefaz::A1Identity::from_pkcs12_der(
            include_bytes!("testdata/test-identity.p12"),
            "fixture-password",
        )
        .unwrap();
        let client = sefaz::SefazClient::new(
            sefaz::SefazEndpoint::new(
                sefaz::SefazEnvironment::Production,
                "https://example.invalid/nfe",
            )
            .unwrap(),
            identity,
            std::time::Duration::from_secs(1),
        )
        .unwrap();
        assert_eq!(
            client.authorize("1", true, &[valid_invoice()]),
            Err(NfeError::SefazEnvironmentMismatch)
        );
    }
}
