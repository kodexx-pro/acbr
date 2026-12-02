//! Leitura de identidade A1 e transporte SOAP 1.2/mTLS para serviços NF-e.
//!
//! Os endpoints não são inferidos nem fixados: cada chamada exige ambiente e URL
//! fornecidos explicitamente pelo chamador, conforme a UF e o serviço desejados.
//! Respostas podem conter dados fiscais; este módulo não as registra em logs.

use std::{
    fs::{self, OpenOptions},
    io::Read,
    path::Path,
    time::Duration,
};

use openssl::{
    pkcs12::Pkcs12,
    pkey::{PKey, Private},
};
use reqwest::{
    blocking::{Client, ClientBuilder},
    header::{HeaderValue, ACCEPT, CONTENT_TYPE},
    redirect::Policy,
    tls::{Identity, Version},
    Url,
};

use super::{Nfe, NfeError, NFE_NAMESPACE};

const MAX_CERTIFICATE_BYTES: u64 = 16 * 1024 * 1024;
const MAX_RESPONSE_BYTES: u64 = 2 * 1024 * 1024;
const SOAP12_NAMESPACE: &str = "http://www.w3.org/2003/05/soap-envelope";

/// Ambiente explicitamente escolhido. Não há ambiente padrão.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SefazEnvironment {
    Homologation,
    Production,
}

impl SefazEnvironment {
    fn tp_amb(self) -> &'static str {
        match self {
            Self::Production => "1",
            Self::Homologation => "2",
        }
    }

    fn ide_value(self) -> u8 {
        match self {
            Self::Production => 1,
            Self::Homologation => 2,
        }
    }
}

/// Endpoint de um único serviço e ambiente. A lista oficial varia por UF,
/// serviço e autorizador; consulte o portal da NF-e antes de configurar.
#[derive(Clone, PartialEq, Eq)]
pub struct SefazEndpoint {
    environment: SefazEnvironment,
    url: Url,
}

impl SefazEndpoint {
    pub fn new(environment: SefazEnvironment, url: &str) -> Result<Self, NfeError> {
        let url = Url::parse(url).map_err(|_| NfeError::InvalidSefazEndpoint)?;
        if url.scheme() != "https"
            || url.host_str().is_none()
            || !url.username().is_empty()
            || url.password().is_some()
            || url.query().is_some()
            || url.fragment().is_some()
        {
            return Err(NfeError::InvalidSefazEndpoint);
        }
        Ok(Self { environment, url })
    }

    pub fn environment(&self) -> SefazEnvironment {
        self.environment
    }

    /// Retorna o endereço explicitamente configurado. Não inclui credenciais,
    /// pois URLs com userinfo são rejeitadas na construção.
    pub fn url(&self) -> &Url {
        &self.url
    }
}

/// Identidade de cliente extraída em memória de um PKCS#12 A1.
/// Não implementa `Debug`, para evitar serialização acidental da identidade.
pub struct A1Identity {
    identity: Identity,
    signing_key: PKey<Private>,
    certificate_der: Vec<u8>,
}

impl A1Identity {
    /// Importa `.pfx`/`.p12` codificado em DER. A senha é usada somente durante
    /// a importação e não é retida nem incluída em mensagens de erro.
    pub fn from_pkcs12_der(container: &[u8], password: &str) -> Result<Self, NfeError> {
        if container.is_empty() || container.len() as u64 > MAX_CERTIFICATE_BYTES {
            return Err(NfeError::InvalidPkcs12);
        }
        let parsed = Pkcs12::from_der(container)
            .and_then(|pkcs12| pkcs12.parse2(password))
            .map_err(|_| NfeError::InvalidPkcs12)?;
        let signing_key = parsed.pkey.ok_or(NfeError::InvalidPkcs12)?;
        let certificate_der = parsed
            .cert
            .ok_or(NfeError::InvalidPkcs12)?
            .to_der()
            .map_err(|_| NfeError::InvalidPkcs12)?;
        let identity =
            Identity::from_pkcs12_der(container, password).map_err(|_| NfeError::InvalidPkcs12)?;
        Ok(Self {
            identity,
            signing_key,
            certificate_der,
        })
    }

    /// Lê um arquivo A1 regular, sem seguir links simbólicos e com limite de
    /// tamanho. O caminho e a senha nunca são retornados em erros.
    pub fn from_pkcs12_file(path: impl AsRef<Path>, password: &str) -> Result<Self, NfeError> {
        let path = path.as_ref();
        let metadata = fs::symlink_metadata(path).map_err(|_| NfeError::UnsafeCertificateFile)?;
        if metadata.file_type().is_symlink() || !metadata.is_file() {
            return Err(NfeError::UnsafeCertificateFile);
        }
        if metadata.len() == 0 || metadata.len() > MAX_CERTIFICATE_BYTES {
            return Err(NfeError::CertificateFileTooLarge);
        }
        let file = OpenOptions::new()
            .read(true)
            .open(path)
            .map_err(|_| NfeError::UnsafeCertificateFile)?;
        let mut bytes = Vec::with_capacity(metadata.len() as usize);
        file.take(MAX_CERTIFICATE_BYTES + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| NfeError::UnsafeCertificateFile)?;
        if bytes.len() as u64 > MAX_CERTIFICATE_BYTES {
            return Err(NfeError::CertificateFileTooLarge);
        }
        Self::from_pkcs12_der(&bytes, password)
    }

    /// Assina uma NF-e usando a chave privada extraída em memória do PKCS#12.
    /// A senha e os bytes da chave não são devolvidos nem gravados em disco.
    pub fn sign_nfe(&self, nfe: &Nfe) -> Result<String, NfeError> {
        super::signature::sign_nfe_with_key(nfe, &self.signing_key, &self.certificate_der)
    }
}

/// Operações de NF-e 4.00 padronizadas pelo Portal Nacional. A URL continua
/// sendo fornecida explicitamente no `SefazEndpoint`, pois varia por serviço/UF.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SefazService {
    Authorization,
    AuthorizationReturn,
    ProtocolQuery,
    ServiceStatus,
    EventReception,
    Inutilization,
}
impl SefazService {
    fn wsdl_name(self) -> &'static str {
        match self {
            Self::Authorization => "NFeAutorizacao4",
            Self::AuthorizationReturn => "NFeRetAutorizacao4",
            Self::ProtocolQuery => "NFeConsultaProtocolo4",
            Self::ServiceStatus => "NFeStatusServico4",
            Self::EventReception => "NFeRecepcaoEvento4",
            Self::Inutilization => "NFeInutilizacao4",
        }
    }
    fn operation_name(self) -> &'static str {
        match self {
            Self::Authorization => "nfeAutorizacaoLote",
            Self::AuthorizationReturn => "nfeRetAutorizacaoLote",
            Self::ProtocolQuery => "nfeConsultaNF",
            Self::ServiceStatus => "nfeStatusServicoNF",
            Self::EventReception => "nfeRecepcaoEvento",
            Self::Inutilization => "nfeInutilizacaoNF",
        }
    }
    fn request_root(self) -> &'static str {
        match self {
            Self::Authorization => "enviNFe",
            Self::AuthorizationReturn => "consReciNFe",
            Self::ProtocolQuery => "consSitNFe",
            Self::ServiceStatus => "consStatServ",
            Self::EventReception => "envEvento",
            Self::Inutilization => "inutNFe",
        }
    }
    fn result_root(self) -> &'static str {
        match self {
            Self::Authorization => "retEnviNFe",
            Self::AuthorizationReturn => "retConsReciNFe",
            Self::ProtocolQuery => "retConsSitNFe",
            Self::ServiceStatus => "retConsStatServ",
            Self::EventReception => "retEnvEvento",
            Self::Inutilization => "retInutNFe",
        }
    }
    fn service_namespace(self) -> String {
        format!(
            "http://www.portalfiscal.inf.br/nfe/wsdl/{}",
            self.wsdl_name()
        )
    }
    fn soap_action(self) -> String {
        format!("{}/{}", self.service_namespace(), self.operation_name())
    }
}
/// Operação SOAP 1.2 tipada. A NT 2016.002 elimina o cabeçalho de dados SOAP;
/// os campos de ambiente/versionamento ficam no payload de negócio.
#[derive(Debug, Clone, Copy)]
pub struct SefazOperation {
    service: SefazService,
}
impl SefazOperation {
    pub const fn authorization() -> Self {
        Self {
            service: SefazService::Authorization,
        }
    }
    pub const fn authorization_return() -> Self {
        Self {
            service: SefazService::AuthorizationReturn,
        }
    }
    pub const fn protocol_query() -> Self {
        Self {
            service: SefazService::ProtocolQuery,
        }
    }
    pub const fn service_status() -> Self {
        Self {
            service: SefazService::ServiceStatus,
        }
    }
    pub const fn event_reception() -> Self {
        Self {
            service: SefazService::EventReception,
        }
    }
    pub const fn inutilization() -> Self {
        Self {
            service: SefazService::Inutilization,
        }
    }
    pub const fn service(self) -> SefazService {
        self.service
    }
    fn soap_envelope(&self, payload_xml: &str) -> Result<String, NfeError> {
        let document = ua_cryptography_xml_c14n::roxmltree::Document::parse(payload_xml)
            .map_err(|_| NfeError::InvalidSefazRequest)?;
        let root = document.root_element();
        if root.tag_name().name() != self.service.request_root()
            || root.tag_name().namespace() != Some(NFE_NAMESPACE)
        {
            return Err(NfeError::InvalidSefazRequest);
        }
        // Inclusive C14N would add any inherited SOAP prefix to signed nodes.
        // Each wrapper uses its own default namespace, replaced by the payload's.
        Ok(format!(
            "<Envelope xmlns=\"{SOAP12_NAMESPACE}\"><Body><nfeDadosMsg xmlns=\"{}\">{payload_xml}</nfeDadosMsg></Body></Envelope>",
            self.service.service_namespace()
        ))
    }
    fn content_type(&self) -> Result<HeaderValue, NfeError> {
        HeaderValue::from_str(&format!(
            "application/soap+xml; charset=utf-8; action=\"{}\"",
            self.service.soap_action()
        ))
        .map_err(|_| NfeError::InvalidSefazRequest)
    }
    fn request_payload(&self, environment: SefazEnvironment, input: &str) -> String {
        let tp_amb = match environment {
            SefazEnvironment::Production => "1",
            SefazEnvironment::Homologation => "2",
        };
        match self.service {
            SefazService::Authorization => input.to_owned(),
            SefazService::AuthorizationReturn => format!("<consReciNFe xmlns=\"{NFE_NAMESPACE}\" versao=\"4.00\"><tpAmb>{tp_amb}</tpAmb><nRec>{}</nRec></consReciNFe>", xml_escape(input)),
            SefazService::ProtocolQuery => format!("<consSitNFe xmlns=\"{NFE_NAMESPACE}\" versao=\"4.00\"><tpAmb>{tp_amb}</tpAmb><xServ>CONSULTAR</xServ><chNFe>{}</chNFe></consSitNFe>", xml_escape(input)),
            SefazService::ServiceStatus => format!("<consStatServ xmlns=\"{NFE_NAMESPACE}\" versao=\"4.00\"><tpAmb>{tp_amb}</tpAmb><cUF>{}</cUF><xServ>STATUS</xServ></consStatServ>", xml_escape(input)),
            SefazService::EventReception => input.to_owned(),
            SefazService::Inutilization => input.to_owned(),
        }
    }
}
/// Cliente sem operação implícita: endpoint, ambiente, certificado e timeout
/// precisam ser escolhidos pelo chamador. Redirecionamentos são desativados
/// para impedir o encaminhamento da identidade mTLS a outro host.
pub struct SefazClient {
    endpoint: SefazEndpoint,
    client: Client,
    signing_key: PKey<Private>,
    certificate_der: Vec<u8>,
}

impl SefazClient {
    pub fn new(
        endpoint: SefazEndpoint,
        identity: A1Identity,
        timeout: Duration,
    ) -> Result<Self, NfeError> {
        Self::new_inner(endpoint, identity, timeout, None)
    }

    fn new_inner(
        endpoint: SefazEndpoint,
        identity: A1Identity,
        timeout: Duration,
        additional_root: Option<reqwest::Certificate>,
    ) -> Result<Self, NfeError> {
        if timeout.is_zero() || timeout > Duration::from_secs(300) {
            return Err(NfeError::SefazClientConfiguration);
        }
        let A1Identity {
            identity: tls_identity,
            signing_key,
            certificate_der,
        } = identity;
        let mut builder = ClientBuilder::new()
            .identity(tls_identity)
            .https_only(true)
            .min_tls_version(Version::TLS_1_2)
            .redirect(Policy::none())
            .timeout(timeout);
        if let Some(root) = additional_root {
            builder = builder.add_root_certificate(root);
        }
        let client = builder
            .build()
            .map_err(|_| NfeError::SefazClientConfiguration)?;
        Ok(Self {
            endpoint,
            client,
            signing_key,
            certificate_der,
        })
    }

    pub fn endpoint(&self) -> &SefazEndpoint {
        &self.endpoint
    }
    /// Assina cada NF-e com a identidade A1 configurada e monta `enviNFe`.
    /// Lotes aceitam de 1 a 50 notas; processamento síncrono só é aceito para
    /// uma nota, conforme o leiaute de autorização do MOC.
    pub fn authorize(
        &self,
        batch_id: &str,
        synchronous: bool,
        invoices: &[Nfe],
    ) -> Result<SefazServiceResult, NfeError> {
        if !valid_numeric_identifier(batch_id, 15)
            || invoices.is_empty()
            || invoices.len() > 50
            || (synchronous && invoices.len() != 1)
        {
            return Err(NfeError::InvalidSefazRequest);
        }
        if invoices
            .iter()
            .any(|invoice| invoice.ide.ambiente != self.endpoint.environment().ide_value())
        {
            return Err(NfeError::SefazEnvironmentMismatch);
        }
        let mut payload = format!(
            "<enviNFe xmlns=\"{NFE_NAMESPACE}\" versao=\"4.00\"><idLote>{batch_id}</idLote><indSinc>{}</indSinc>",
            if synchronous { "1" } else { "0" }
        );
        for invoice in invoices {
            payload.push_str(&super::signature::sign_nfe_with_key(
                invoice,
                &self.signing_key,
                &self.certificate_der,
            )?);
        }
        payload.push_str("</enviNFe>");
        self.execute(&SefazOperation::authorization(), &payload)
    }
    /// Consulta o processamento assíncrono de lote pelo recibo retornado pela SEFAZ.
    pub fn authorization_return(&self, receipt: &str) -> Result<SefazServiceResult, NfeError> {
        if !valid_numeric_identifier(receipt, 15) {
            return Err(NfeError::InvalidSefazRequest);
        }
        let operation = SefazOperation::authorization_return();
        let payload = operation.request_payload(self.endpoint.environment(), receipt);
        self.execute(&operation, &payload)
    }
    /// Consulta o protocolo/situação de uma NF-e identificada por chave de 44 dígitos.
    pub fn query_protocol(&self, access_key: &str) -> Result<SefazServiceResult, NfeError> {
        if !crate::util::validar_chave(access_key) {
            return Err(NfeError::InvalidAccessKey);
        }
        let operation = SefazOperation::protocol_query();
        let payload = operation.request_payload(self.endpoint.environment(), access_key);
        self.execute(&operation, &payload)
    }
    /// Consulta a disponibilidade do serviço NF-e (`NFeStatusServico4`) para a
    /// UF informada no ambiente configurado, validando o retorno conforme `retConsStatServ`.
    pub fn query_service_status(
        &self,
        query: &NfeServiceStatusQuery,
    ) -> Result<NfeServiceStatusResult, NfeError> {
        let payload = query.to_xml(self.endpoint.environment())?;
        let response = self.send(&SefazOperation::service_status(), &payload)?;
        response.parse_service_status()
    }
    /// Registra evento de cancelamento (tpEvento=110111), assinado com a chave
    /// A1 carregada em memória. Não envia nada além do endpoint configurado.
    pub fn cancel(
        &self,
        batch_id: &str,
        cancellation: &NfeCancellation,
    ) -> Result<SefazServiceResult, NfeError> {
        if !valid_numeric_identifier(batch_id, 15) {
            return Err(NfeError::InvalidSefazRequest);
        }
        let unsigned = cancellation.to_xml(self.endpoint.environment(), batch_id)?;
        let signed = super::signature::sign_xml_fragment(
            &unsigned,
            "infEvento",
            &cancellation.event_id(),
            &self.signing_key,
            &self.certificate_der,
        )?;
        self.execute(&SefazOperation::event_reception(), &signed)
    }

    /// Inutiliza uma faixa de numeração (modelo 55 ou 65), assinando `infInut`
    /// com a identidade A1 e usando o endpoint configurado explicitamente.
    pub fn inutilize(&self, request: &NfeInutilization) -> Result<SefazServiceResult, NfeError> {
        let unsigned = request.to_xml(self.endpoint.environment())?;
        let signed = super::signature::sign_xml_fragment(
            &unsigned,
            "infInut",
            &request.request_id(),
            &self.signing_key,
            &self.certificate_der,
        )?;
        self.execute(&SefazOperation::inutilization(), &signed)
    }

    fn execute(
        &self,
        operation: &SefazOperation,
        payload: &str,
    ) -> Result<SefazServiceResult, NfeError> {
        let response = self.send(operation, payload)?;
        let result = response.parse(operation.service)?;
        result.validate_environment()?;
        Ok(result)
    }

    /// Envia uma mensagem SOAP 1.2 através de mTLS. A função não registra XML,
    /// certificado, senha, URL em mensagens de erro ou resposta fiscal.
    pub fn send(
        &self,
        operation: &SefazOperation,
        payload_xml: &str,
    ) -> Result<SefazResponse, NfeError> {
        let envelope = operation.soap_envelope(payload_xml)?;
        let response = self
            .client
            .post(self.endpoint.url().clone())
            .header(ACCEPT, "application/soap+xml")
            .header(CONTENT_TYPE, operation.content_type()?)
            .body(envelope)
            .send()
            .map_err(|_| NfeError::SefazTransport)?;
        let status = response.status().as_u16();
        if response
            .content_length()
            .is_some_and(|n| n > MAX_RESPONSE_BYTES)
        {
            return Err(NfeError::SefazResponseTooLarge);
        }
        let mut bytes = Vec::new();
        response
            .take(MAX_RESPONSE_BYTES + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| NfeError::SefazTransport)?;
        if bytes.len() as u64 > MAX_RESPONSE_BYTES {
            return Err(NfeError::SefazResponseTooLarge);
        }
        let body = String::from_utf8(bytes).map_err(|_| NfeError::SefazTransport)?;
        Ok(SefazResponse {
            environment: self.endpoint.environment(),
            status,
            body,
        })
    }
}

/// Pedido tipado de evento de cancelamento NF-e (MOC 7.0, tpEvento 110111).
/// Os campos são públicos para facilitar composição; `to_xml` revalida tudo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NfeCancellation {
    pub c_uf: String,
    pub issuer_cnpj: String,
    pub access_key: String,
    pub authorization_protocol: String,
    pub occurred_at: String,
    pub justification: String,
}

/// Pedido de inutilização NF-e/NFC-e conforme `NFeInutilizacao4` e MOC atual.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NfeInutilization {
    pub c_uf: String,
    pub issuer_cnpj: String,
    pub year: u8,
    pub model: u8,
    pub series: u16,
    pub initial_number: u32,
    pub final_number: u32,
    pub justification: String,
}

/// Pedido de consulta de status do serviço NF-e (`NFeStatusServico4`, leiaute 4.00).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NfeServiceStatusQuery {
    pub c_uf: String,
}

impl NfeServiceStatusQuery {
    pub fn new(c_uf: impl Into<String>) -> Self {
        Self { c_uf: c_uf.into() }
    }

    /// Serializa `consStatServ` v4.00 para o ambiente informado, validando `cUF`
    /// conforme a tabela IBGE (`TCodUfIBGE`).
    pub fn to_xml(&self, environment: SefazEnvironment) -> Result<String, NfeError> {
        if !valid_state_code(&self.c_uf) {
            return Err(NfeError::InvalidSefazRequest);
        }
        Ok(SefazOperation::service_status().request_payload(environment, &self.c_uf))
    }
}

impl NfeInutilization {
    /// Identificador assinado (ID + UF + ano + CNPJ + modelo + série + faixa).
    pub fn request_id(&self) -> String {
        format!(
            "ID{}{:02}{}{:02}{:03}{:09}{:09}",
            self.c_uf,
            self.year,
            self.issuer_cnpj,
            self.model,
            self.series,
            self.initial_number,
            self.final_number
        )
    }

    /// Serializa a requisição sem assinatura; `SefazClient::inutilize` assina
    /// o `infInut` antes do envio.
    pub fn to_xml(&self, environment: SefazEnvironment) -> Result<String, NfeError> {
        self.validate()?;
        Ok(format!(
            "<inutNFe xmlns=\"{NFE_NAMESPACE}\" versao=\"4.00\"><infInut Id=\"{}\"><tpAmb>{}</tpAmb><xServ>INUTILIZAR</xServ><cUF>{}</cUF><ano>{:02}</ano><CNPJ>{}</CNPJ><mod>{:02}</mod><serie>{}</serie><nNFIni>{}</nNFIni><nNFFin>{}</nNFFin><xJust>{}</xJust></infInut></inutNFe>",
            self.request_id(),
            environment.tp_amb(),
            self.c_uf,
            self.year,
            self.issuer_cnpj,
            self.model,
            self.series,
            self.initial_number,
            self.final_number,
            xml_escape(&self.justification)
        ))
    }

    fn validate(&self) -> Result<(), NfeError> {
        if !valid_state_code(&self.c_uf)
            || !valid_cnpj_identifier(&self.issuer_cnpj)
            || !(6..=99).contains(&self.year)
            || !matches!(self.model, 55 | 65)
            || !(1..=999).contains(&self.series)
            || !(1..=999_999_999).contains(&self.initial_number)
            || !(1..=999_999_999).contains(&self.final_number)
            || self.initial_number > self.final_number
            || self.final_number - self.initial_number >= 10_000
            || !valid_justification(&self.justification)
        {
            return Err(NfeError::InvalidSefazRequest);
        }
        Ok(())
    }
}

fn valid_cnpj_identifier(value: &str) -> bool {
    if value.len() != 14 {
        return false;
    }
    let bytes = value.as_bytes();
    if bytes.iter().all(u8::is_ascii_digit) {
        return crate::util::validar_cnpj_dfe(value);
    }
    if !bytes[..12]
        .iter()
        .all(|b| b.is_ascii_digit() || b.is_ascii_uppercase())
        || !bytes[12..].iter().all(u8::is_ascii_digit)
    {
        return false;
    }
    cnpj_alphanumeric_digit(&bytes[..12]) == Some(bytes[12] - b'0')
        && cnpj_alphanumeric_digit(&bytes[..13]) == Some(bytes[13] - b'0')
}

fn cnpj_alphanumeric_digit(value: &[u8]) -> Option<u8> {
    if !matches!(value.len(), 12 | 13) {
        return None;
    }
    let mut weight = 2u32;
    let mut sum = 0u32;
    for byte in value.iter().rev() {
        if !byte.is_ascii_digit() && !byte.is_ascii_uppercase() {
            return None;
        }
        sum += u32::from(*byte - b'0') * weight;
        weight = if weight == 9 { 2 } else { weight + 1 };
    }
    let remainder = sum % 11;
    Some(if remainder < 2 {
        0
    } else {
        (11 - remainder) as u8
    })
}

impl NfeCancellation {
    pub fn event_id(&self) -> String {
        format!("ID110111{}01", self.access_key)
    }

    pub fn to_xml(
        &self,
        environment: SefazEnvironment,
        batch_id: &str,
    ) -> Result<String, NfeError> {
        self.validate()?;
        if !valid_numeric_identifier(batch_id, 15) {
            return Err(NfeError::InvalidSefazRequest);
        }
        Ok(format!(
            "<envEvento xmlns=\"{NFE_NAMESPACE}\" versao=\"1.00\"><idLote>{}</idLote><evento versao=\"1.00\"><infEvento Id=\"{}\"><cOrgao>{}</cOrgao><tpAmb>{}</tpAmb><CNPJ>{}</CNPJ><chNFe>{}</chNFe><dhEvento>{}</dhEvento><tpEvento>110111</tpEvento><nSeqEvento>1</nSeqEvento><verEvento>1.00</verEvento><detEvento versao=\"1.00\"><descEvento>Cancelamento</descEvento><nProt>{}</nProt><xJust>{}</xJust></detEvento></infEvento></evento></envEvento>",
            batch_id,
            self.event_id(),
            self.c_uf,
            environment.tp_amb(),
            self.issuer_cnpj,
            self.access_key,
            xml_escape(&self.occurred_at),
            self.authorization_protocol,
            xml_escape(&self.justification),
        ))
    }

    fn validate(&self) -> Result<(), NfeError> {
        if !valid_state_code(&self.c_uf)
            || !valid_numeric_identifier(&self.issuer_cnpj, 14)
            || self.issuer_cnpj.len() != 14
            || !crate::util::validar_cnpj_dfe(&self.issuer_cnpj)
            || !crate::util::validar_chave(&self.access_key)
            || self.access_key.get(0..2) != Some(self.c_uf.as_str())
            // MOC allows a certificate from the head office or another branch
            // that shares the issuer's eight-digit CNPJ base.
            || self.access_key.get(6..14) != self.issuer_cnpj.get(0..8)
            || !valid_authorization_protocol(&self.authorization_protocol)
            || !valid_event_datetime(&self.occurred_at)
            || !valid_justification(&self.justification)
        {
            return Err(NfeError::InvalidSefazRequest);
        }
        Ok(())
    }
}

fn valid_state_code(code: &str) -> bool {
    matches!(
        code,
        "11" | "12"
            | "13"
            | "14"
            | "15"
            | "16"
            | "17"
            | "21"
            | "22"
            | "23"
            | "24"
            | "25"
            | "26"
            | "27"
            | "28"
            | "29"
            | "31"
            | "32"
            | "33"
            | "35"
            | "41"
            | "42"
            | "43"
            | "50"
            | "51"
            | "52"
            | "53"
    )
}

fn valid_justification(value: &str) -> bool {
    valid_tstring(value, 15, 255)
}

fn valid_tstring(value: &str, min_len: usize, max_len: usize) -> bool {
    let count = value.chars().count();
    // TString restricts characters to Latin-1 printable range without leading/trailing spaces.
    (min_len..=max_len).contains(&count)
        && !value.starts_with(' ')
        && !value.ends_with(' ')
        && value
            .chars()
            .all(|ch| (' '..='ÿ').contains(&ch) && !ch.is_control())
}

fn valid_authorization_protocol(value: &str) -> bool {
    // MOC 7.0, tabela do evento 110111 (P23): nProt possui 15 posições.
    value.len() == 15 && value.bytes().all(|byte| byte.is_ascii_digit())
}

fn valid_event_datetime(value: &str) -> bool {
    let bytes = value.as_bytes();
    if !value.is_ascii()
        || bytes.len() != 25
        || bytes.get(4) != Some(&b'-')
        || bytes.get(7) != Some(&b'-')
        || bytes.get(10) != Some(&b'T')
        || bytes.get(13) != Some(&b':')
        || bytes.get(16) != Some(&b':')
    {
        return false;
    }
    if ![0..4, 5..7, 8..10, 11..13, 14..16, 17..19, 20..22]
        .into_iter()
        .all(|range| bytes[range].iter().all(u8::is_ascii_digit))
    {
        return false;
    }
    let year = value[0..4].parse::<u32>().ok();
    let month = value[5..7].parse::<u32>().ok();
    let day = value[8..10].parse::<u32>().ok();
    let hour = value[11..13].parse::<u32>().ok();
    let minute = value[14..16].parse::<u32>().ok();
    let second = value[17..19].parse::<u32>().ok();
    let (Some(year), Some(month), Some(day), Some(hour), Some(minute), Some(second)) =
        (year, month, day, hour, minute, second)
    else {
        return false;
    };
    let leap_year = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days_in_month = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap_year => 29,
        2 => 28,
        _ => return false,
    };
    // TDateTimeUTC uses seconds and whole-hour offsets from -11:00 to +12:00.
    (2000..=2099).contains(&year)
        && (1..=days_in_month).contains(&day)
        && hour <= 23
        && minute <= 59
        && second <= 59
        && &value[22..] == ":00"
        && match bytes[19] {
            b'+' => &value[20..22] <= "12",
            b'-' => &value[20..22] <= "11",
            _ => false,
        }
}

/// Resposta bruta do serviço. Pode conter dados fiscais; evite imprimi-la em
/// logs e não a exponha em erros de aplicação.
pub struct SefazResponse {
    environment: SefazEnvironment,
    status: u16,
    body: String,
}

impl SefazResponse {
    /// Interpreta os campos conhecidos do protocolo sem propagar XML bruto.
    pub fn parse(&self, service: SefazService) -> Result<SefazServiceResult, NfeError> {
        parse_sefaz_response(self, service)
    }

    /// Interpreta e valida integralmente o retorno `retConsStatServ` v4.00 ou SOAP Fault.
    pub fn parse_service_status(&self) -> Result<NfeServiceStatusResult, NfeError> {
        parse_service_status_response(self)
    }
}

/// Resultado tipado e validado de `NFeStatusServico4` (`retConsStatServ` v4.00)
/// ou SOAP Fault.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NfeServiceStatusResult {
    pub environment: SefazEnvironment,
    pub http_status: u16,
    pub version: Option<String>,
    pub tp_amb: Option<String>,
    pub ver_aplic: Option<String>,
    pub c_stat: Option<String>,
    pub x_motivo: Option<String>,
    pub c_uf: Option<String>,
    pub dh_recbto: Option<String>,
    pub t_med: Option<u16>,
    pub dh_retorno: Option<String>,
    pub x_obs: Option<String>,
    pub soap_fault: Option<SefazSoapFault>,
}

impl NfeServiceStatusResult {
    /// Indica se o retorno confirma serviço em operação (`cStat == "107"`, sem SOAP Fault).
    pub fn is_in_operation(&self) -> bool {
        self.soap_fault.is_none() && self.c_stat.as_deref() == Some("107")
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SefazServiceResult {
    pub service: SefazService,
    pub environment: SefazEnvironment,
    pub http_status: u16,
    pub tp_amb: Option<String>,
    pub c_stat: Option<String>,
    pub x_motivo: Option<String>,
    pub n_rec: Option<String>,
    pub access_key: Option<String>,
    pub protocol: Option<String>,
    pub protocol_c_stat: Option<String>,
    pub protocol_x_motivo: Option<String>,
    pub soap_fault: Option<SefazSoapFault>,
}

impl SefazServiceResult {
    fn validate_environment(&self) -> Result<(), NfeError> {
        if self.soap_fault.is_some() {
            return Ok(());
        }
        if self.tp_amb.as_deref() != Some(self.environment.tp_amb()) {
            return Err(NfeError::SefazEnvironmentMismatch);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SefazSoapFault {
    pub code: Option<String>,
    pub reason: Option<String>,
}
fn parse_soap_body<T>(
    response: &SefazResponse,
    service: SefazService,
    on_fault: impl FnOnce(SefazSoapFault) -> T,
    on_payload: impl FnOnce(ua_cryptography_xml_c14n::roxmltree::Node<'_, '_>) -> Result<T, NfeError>,
) -> Result<T, NfeError> {
    use ua_cryptography_xml_c14n::roxmltree::Document;
    if response.body.len() as u64 > MAX_RESPONSE_BYTES {
        return Err(NfeError::SefazResponseTooLarge);
    }
    let doc = Document::parse(&response.body).map_err(|_| NfeError::InvalidSefazResponse)?;
    let envelope = doc.root_element();
    if envelope.tag_name().name() != "Envelope"
        || envelope.tag_name().namespace() != Some(SOAP12_NAMESPACE)
    {
        return Err(NfeError::InvalidSefazResponse);
    }
    let body = envelope
        .children()
        .find(|n| {
            n.is_element()
                && n.tag_name().name() == "Body"
                && n.tag_name().namespace() == Some(SOAP12_NAMESPACE)
        })
        .ok_or(NfeError::InvalidSefazResponse)?;
    if let Some(fault) = body.descendants().find(|n| {
        n.is_element()
            && n.tag_name().name() == "Fault"
            && n.tag_name().namespace() == Some(SOAP12_NAMESPACE)
    }) {
        return Ok(on_fault(SefazSoapFault {
            code: descendant_text(fault, "Value"),
            reason: descendant_text(fault, "Text"),
        }));
    }
    if let Some(root) = body.descendants().find(|n| {
        n.is_element()
            && n.tag_name().name() == service.result_root()
            && n.tag_name().namespace() == Some(NFE_NAMESPACE)
    }) {
        return on_payload(root);
    }
    let wrapper = body
        .descendants()
        .find(|n| {
            n.is_element()
                && n.tag_name().name() == "nfeResultMsg"
                && n.tag_name().namespace() == Some(service.service_namespace().as_str())
        })
        .ok_or(NfeError::InvalidSefazResponse)?;
    let embedded = wrapper.text().unwrap_or("").trim();
    let nested = Document::parse(embedded).map_err(|_| NfeError::InvalidSefazResponse)?;
    let root = nested.root_element();
    if root.tag_name().name() != service.result_root()
        || root.tag_name().namespace() != Some(NFE_NAMESPACE)
    {
        return Err(NfeError::InvalidSefazResponse);
    }
    on_payload(root)
}

fn parse_sefaz_response(
    response: &SefazResponse,
    service: SefazService,
) -> Result<SefazServiceResult, NfeError> {
    parse_soap_body(
        response,
        service,
        |fault| SefazServiceResult {
            service,
            environment: response.environment,
            http_status: response.status,
            tp_amb: None,
            c_stat: None,
            x_motivo: None,
            n_rec: None,
            access_key: None,
            protocol: None,
            protocol_c_stat: None,
            protocol_x_motivo: None,
            soap_fault: Some(fault),
        },
        |root| Ok(result_from_node(root, service, response)),
    )
}

fn parse_service_status_response(
    response: &SefazResponse,
) -> Result<NfeServiceStatusResult, NfeError> {
    const EXPECTED_FIELDS: [&str; 9] = [
        "tpAmb",
        "verAplic",
        "cStat",
        "xMotivo",
        "cUF",
        "dhRecbto",
        "tMed",
        "dhRetorno",
        "xObs",
    ];
    parse_soap_body(
        response,
        SefazService::ServiceStatus,
        |fault| NfeServiceStatusResult {
            environment: response.environment,
            http_status: response.status,
            version: None,
            tp_amb: None,
            ver_aplic: None,
            c_stat: None,
            x_motivo: None,
            c_uf: None,
            dh_recbto: None,
            t_med: None,
            dh_retorno: None,
            x_obs: None,
            soap_fault: Some(fault),
        },
        |root| {
            let version = root
                .attribute("versao")
                .filter(|v| *v == "4.00")
                .map(str::to_owned)
                .ok_or(NfeError::InvalidSefazResponse)?;

            let mut values: [Option<String>; 9] = Default::default();
            let mut last_idx: Option<usize> = None;
            for child in root.children().filter(|n| n.is_element()) {
                if child.tag_name().namespace() != Some(NFE_NAMESPACE) {
                    return Err(NfeError::InvalidSefazResponse);
                }
                let idx = EXPECTED_FIELDS
                    .iter()
                    .position(|name| *name == child.tag_name().name())
                    .ok_or(NfeError::InvalidSefazResponse)?;
                if last_idx.is_some_and(|prev| idx <= prev) {
                    return Err(NfeError::InvalidSefazResponse);
                }
                last_idx = Some(idx);
                values[idx] = Some(child.text().unwrap_or("").to_owned());
            }

            let [tp_amb, ver_aplic, c_stat, x_motivo, c_uf, dh_recbto, t_med_raw, dh_retorno, x_obs] =
                values;

            let tp_amb = tp_amb.ok_or(NfeError::InvalidSefazResponse)?;
            if !matches!(tp_amb.as_str(), "1" | "2") {
                return Err(NfeError::InvalidSefazResponse);
            }
            if tp_amb != response.environment.tp_amb() {
                return Err(NfeError::SefazEnvironmentMismatch);
            }

            let ver_aplic = ver_aplic
                .filter(|v| valid_tstring(v, 1, 20))
                .ok_or(NfeError::InvalidSefazResponse)?;
            let c_stat = c_stat
                .filter(|v| (3..=4).contains(&v.len()) && v.bytes().all(|b| b.is_ascii_digit()))
                .ok_or(NfeError::InvalidSefazResponse)?;
            let x_motivo = x_motivo
                .filter(|v| valid_tstring(v, 1, 255))
                .ok_or(NfeError::InvalidSefazResponse)?;
            let c_uf = c_uf
                .filter(|v| valid_state_code(v))
                .ok_or(NfeError::InvalidSefazResponse)?;
            let dh_recbto = dh_recbto
                .filter(|v| valid_event_datetime(v))
                .ok_or(NfeError::InvalidSefazResponse)?;

            let t_med = match t_med_raw {
                Some(raw) => {
                    if !(1..=4).contains(&raw.len()) || !raw.bytes().all(|b| b.is_ascii_digit()) {
                        return Err(NfeError::InvalidSefazResponse);
                    }
                    Some(
                        raw.parse::<u16>()
                            .map_err(|_| NfeError::InvalidSefazResponse)?,
                    )
                }
                None => None,
            };
            if let Some(ref dh_ret) = dh_retorno {
                if !valid_event_datetime(dh_ret) {
                    return Err(NfeError::InvalidSefazResponse);
                }
            }
            if let Some(ref obs) = x_obs {
                if !valid_tstring(obs, 1, 255) {
                    return Err(NfeError::InvalidSefazResponse);
                }
            }

            Ok(NfeServiceStatusResult {
                environment: response.environment,
                http_status: response.status,
                version: Some(version),
                tp_amb: Some(tp_amb),
                ver_aplic: Some(ver_aplic),
                c_stat: Some(c_stat),
                x_motivo: Some(x_motivo),
                c_uf: Some(c_uf),
                dh_recbto: Some(dh_recbto),
                t_med,
                dh_retorno,
                x_obs,
                soap_fault: None,
            })
        },
    )
}
fn result_from_node(
    root: ua_cryptography_xml_c14n::roxmltree::Node<'_, '_>,
    service: SefazService,
    response: &SefazResponse,
) -> SefazServiceResult {
    let is_nfe_node = |node: ua_cryptography_xml_c14n::roxmltree::Node<'_, '_>| {
        node.tag_name().namespace() == root.tag_name().namespace()
    };
    let protocol = root.descendants().find(|n| {
        n.is_element()
            && matches!(n.tag_name().name(), "infProt" | "infEvento" | "infInut")
            && is_nfe_node(*n)
    });
    let status = if service == SefazService::Inutilization {
        protocol.unwrap_or(root)
    } else {
        root
    };
    SefazServiceResult {
        service,
        environment: response.environment,
        http_status: response.status,
        tp_amb: direct_child_text(status, "tpAmb", &is_nfe_node),
        c_stat: direct_child_text(status, "cStat", &is_nfe_node),
        x_motivo: direct_child_text(status, "xMotivo", &is_nfe_node),
        n_rec: descendant_child_text(root, "nRec", &is_nfe_node),
        access_key: protocol.and_then(|n| direct_child_text(n, "chNFe", &is_nfe_node)),
        protocol: protocol
            .and_then(|n| direct_child_text(n, "nProt", &is_nfe_node))
            .or_else(|| direct_child_text(root, "nProt", &is_nfe_node)),
        protocol_c_stat: protocol.and_then(|n| direct_child_text(n, "cStat", &is_nfe_node)),
        protocol_x_motivo: protocol.and_then(|n| direct_child_text(n, "xMotivo", &is_nfe_node)),
        soap_fault: None,
    }
}
fn direct_child_text<'a, 'input>(
    node: ua_cryptography_xml_c14n::roxmltree::Node<'a, 'input>,
    name: &str,
    same_namespace: &impl Fn(ua_cryptography_xml_c14n::roxmltree::Node<'a, 'input>) -> bool,
) -> Option<String> {
    node.children()
        .find(|n| n.is_element() && n.tag_name().name() == name && same_namespace(*n))
        .and_then(|n| n.text())
        .map(bounded_xml_text)
}
fn descendant_child_text<'a, 'input>(
    node: ua_cryptography_xml_c14n::roxmltree::Node<'a, 'input>,
    name: &str,
    same_namespace: &impl Fn(ua_cryptography_xml_c14n::roxmltree::Node<'a, 'input>) -> bool,
) -> Option<String> {
    node.descendants()
        .find(|n| n.is_element() && n.tag_name().name() == name && same_namespace(*n))
        .and_then(|n| n.text())
        .map(bounded_xml_text)
}
fn descendant_text<'a, 'input>(
    node: ua_cryptography_xml_c14n::roxmltree::Node<'a, 'input>,
    name: &str,
) -> Option<String> {
    node.descendants()
        .find(|n| n.is_element() && n.tag_name().name() == name)
        .and_then(|n| n.text())
        .map(bounded_xml_text)
}
fn bounded_xml_text(value: &str) -> String {
    value
        .chars()
        .filter(|c| !c.is_control() || *c == '\n' || *c == '\t')
        .take(512)
        .collect()
}
fn valid_numeric_identifier(value: &str, max_len: usize) -> bool {
    !value.is_empty() && value.len() <= max_len && value.bytes().all(|b| b.is_ascii_digit())
}
fn xml_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('"', "&quot;")
        .replace('>', "&gt;")
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    const TEST_P12: &[u8] = include_bytes!("testdata/test-identity.p12");
    const TEST_PASSWORD: &str = "fixture-password";

    fn independent_event_signature_check(xml: &str) -> (bool, String) {
        super::super::tests::verify_test_signature(xml, "infEvento", true)
    }
    #[test]
    fn loads_a1_and_hides_password_errors() {
        assert!(A1Identity::from_pkcs12_der(TEST_P12, TEST_PASSWORD).is_ok());
        let error = A1Identity::from_pkcs12_der(TEST_P12, "wrong-password")
            .err()
            .unwrap();
        assert_eq!(error, NfeError::InvalidPkcs12);
        assert!(!error.to_string().contains("wrong-password"));
        assert_eq!(
            A1Identity::from_pkcs12_der(b"not p12", "secret")
                .err()
                .unwrap(),
            NfeError::InvalidPkcs12
        );
    }
    #[test]
    fn endpoint_requires_explicit_https_and_environment() {
        assert!(SefazEndpoint::new(
            SefazEnvironment::Homologation,
            "http://homolog.example.gov.br/ws"
        )
        .is_err());
        assert!(SefazEndpoint::new(
            SefazEnvironment::Production,
            "https://user:pass@example.gov.br/ws"
        )
        .is_err());
        assert_eq!(
            SefazEndpoint::new(
                SefazEnvironment::Homologation,
                "https://homolog.example.gov.br/ws"
            )
            .unwrap()
            .environment(),
            SefazEnvironment::Homologation
        );
    }
    #[test]
    fn rejects_response_environment_mismatch_or_missing_environment() {
        let result = SefazServiceResult {
            service: SefazService::Authorization,
            environment: SefazEnvironment::Production,
            http_status: 200,
            tp_amb: Some("2".into()),
            c_stat: Some("103".into()),
            x_motivo: Some("Lote recebido".into()),
            n_rec: Some("123".into()),
            access_key: None,
            protocol: None,
            protocol_c_stat: None,
            protocol_x_motivo: None,
            soap_fault: None,
        };
        assert_eq!(
            result.validate_environment(),
            Err(NfeError::SefazEnvironmentMismatch)
        );
        let mut result = result;
        result.tp_amb = None;
        assert_eq!(
            result.validate_environment(),
            Err(NfeError::SefazEnvironmentMismatch)
        );
    }
    #[test]
    fn operation_envelopes_use_official_soap12_body_and_no_data_header() {
        let op = SefazOperation::authorization();
        let payload=format!("<enviNFe xmlns=\"{NFE_NAMESPACE}\" versao=\"4.00\"><idLote>9</idLote><indSinc>0</indSinc></enviNFe>");
        let envelope = op.soap_envelope(&payload).unwrap();
        assert!(envelope.contains(SOAP12_NAMESPACE));
        assert!(envelope.contains(
            "nfeDadosMsg xmlns=\"http://www.portalfiscal.inf.br/nfe/wsdl/NFeAutorizacao4\""
        ));
        assert!(!envelope.contains("nfeCabecMsg"));
        assert!(op
            .content_type()
            .unwrap()
            .to_str()
            .unwrap()
            .contains("NFeAutorizacao4/nfeAutorizacaoLote"));
        assert!(op.soap_envelope("<invalid/>").is_err());
        assert_eq!(
            SefazOperation::authorization_return().service(),
            SefazService::AuthorizationReturn
        );
        assert_eq!(
            SefazOperation::protocol_query().service(),
            SefazService::ProtocolQuery
        );
    }
    #[test]
    fn typed_request_payloads_bind_environment_and_escape_values() {
        let receipt = SefazOperation::authorization_return()
            .request_payload(SefazEnvironment::Homologation, "123456789012345");
        assert!(receipt.contains("<tpAmb>2</tpAmb><nRec>123456789012345</nRec>"));
        let query =
            SefazOperation::protocol_query().request_payload(SefazEnvironment::Production, "001");
        assert!(query.contains("<tpAmb>1</tpAmb><xServ>CONSULTAR</xServ><chNFe>001</chNFe>"));
    }
    #[test]
    fn parses_authorization_receipt_without_exposing_raw_body_in_result() {
        let response=SefazResponse{environment:SefazEnvironment::Homologation,status:200,body:format!("<s:Envelope xmlns:s=\"{SOAP12_NAMESPACE}\"><s:Body><nfeResultMsg><retEnviNFe xmlns=\"{NFE_NAMESPACE}\"><tpAmb>2</tpAmb><cStat>103</cStat><xMotivo>Lote recebido</xMotivo><infRec><nRec>123456789012345</nRec></infRec></retEnviNFe></nfeResultMsg></s:Body></s:Envelope>")};
        let result = response.parse(SefazService::Authorization).unwrap();
        assert_eq!(result.c_stat.as_deref(), Some("103"));
        assert_eq!(result.n_rec.as_deref(), Some("123456789012345"));
        assert_eq!(result.tp_amb.as_deref(), Some("2"));
    }
    #[test]
    fn parses_return_and_protocol_with_nested_infprot() {
        let xml=format!("<s:Envelope xmlns:s=\"{SOAP12_NAMESPACE}\"><s:Body><nfeResultMsg><retConsSitNFe xmlns=\"{NFE_NAMESPACE}\"><tpAmb>1</tpAmb><cStat>100</cStat><xMotivo>Autorizado</xMotivo><protNFe><infProt><chNFe>{}</chNFe><cStat>100</cStat><xMotivo>Autorizado</xMotivo><nProt>135260000000001</nProt></infProt></protNFe></retConsSitNFe></nfeResultMsg></s:Body></s:Envelope>","1".repeat(44));
        let response = SefazResponse {
            environment: SefazEnvironment::Production,
            status: 200,
            body: xml,
        };
        let result = response.parse(SefazService::ProtocolQuery).unwrap();
        assert_eq!(result.protocol.as_deref(), Some("135260000000001"));
        assert_eq!(result.access_key.as_deref(), Some("1".repeat(44).as_str()));
        assert_eq!(result.protocol_c_stat.as_deref(), Some("100"));
        let return_xml=format!("<Envelope xmlns=\"{SOAP12_NAMESPACE}\"><Body><nfeResultMsg xmlns=\"http://www.portalfiscal.inf.br/nfe/wsdl/NFeRetAutorizacao4\"><retConsReciNFe xmlns=\"{NFE_NAMESPACE}\"><tpAmb>2</tpAmb><cStat>104</cStat><xMotivo>Processado</xMotivo><protNFe><infProt><nProt>99</nProt></infProt></protNFe></retConsReciNFe></nfeResultMsg></Body></Envelope>");
        let return_response = SefazResponse {
            environment: SefazEnvironment::Homologation,
            status: 200,
            body: return_xml,
        };
        assert_eq!(
            return_response
                .parse(SefazService::AuthorizationReturn)
                .unwrap()
                .c_stat
                .as_deref(),
            Some("104")
        );
    }
    #[test]
    fn parses_soap_fault_and_rejects_malformed_xml() {
        let fault=SefazResponse{environment:SefazEnvironment::Production,status:500,body:format!("<s:Envelope xmlns:s=\"{SOAP12_NAMESPACE}\"><s:Body><s:Fault><s:Code><s:Value>s:Sender</s:Value></s:Code><s:Reason><s:Text xml:lang=\"pt\">Falha fiscal</s:Text></s:Reason></s:Fault></s:Body></s:Envelope>")};
        let result = fault.parse(SefazService::Authorization).unwrap();
        assert_eq!(
            result.soap_fault.unwrap().reason.as_deref(),
            Some("Falha fiscal")
        );
        let invalid = SefazResponse {
            environment: SefazEnvironment::Production,
            status: 200,
            body: "<not-xml".into(),
        };
        assert_eq!(
            invalid.parse(SefazService::ProtocolQuery),
            Err(NfeError::InvalidSefazResponse)
        );
    }
    #[test]
    fn rejects_lookalike_payload_nodes_in_wrong_namespaces() {
        let response = SefazResponse {
            environment: SefazEnvironment::Homologation,
            status: 200,
            body: format!(
                "<s:Envelope xmlns:s=\"{SOAP12_NAMESPACE}\"><s:Body><nfeResultMsg><retEnviNFe xmlns=\"urn:attacker\"><tpAmb>1</tpAmb></retEnviNFe></nfeResultMsg></s:Body></s:Envelope>"
            ),
        };
        assert_eq!(
            response.parse(SefazService::Authorization),
            Err(NfeError::InvalidSefazResponse)
        );
    }
    pub(crate) fn local_mtls_client() -> (SefazClient, std::thread::JoinHandle<String>) {
        local_mtls_client_with_responder(|request| {
            let (result_root, root_attrs, status_xml) = if request.contains("<envEvento") {
                ("retEnvEvento", "", "<cStat>128</cStat><xMotivo>Lote de Evento Processado</xMotivo><retEvento><infEvento><cStat>135</cStat><xMotivo>Evento registrado e vinculado</xMotivo><chNFe>35261111222333000181550010000000011123456784</chNFe><nProt>135260000000003</nProt></infEvento></retEvento>")
            } else if request.contains("<inutNFe") {
                ("retInutNFe", "", "<infInut><tpAmb>2</tpAmb><verAplic>SVRS2026</verAplic><cStat>102</cStat><xMotivo>Inutilizacao homologada</xMotivo><cUF>35</cUF><ano>26</ano><CNPJ>11222333000181</CNPJ><mod>55</mod><serie>1</serie><nNFIni>123</nNFIni><nNFFin>125</nNFFin><dhRecbto>2026-12-01T12:00:00-03:00</dhRecbto><nProt>135260000000003</nProt></infInut>")
            } else if request.contains("<consStatServ") {
                ("retConsStatServ", " versao=\"4.00\"", "<verAplic>SVRS2026</verAplic><cStat>107</cStat><xMotivo>Servico em Operacao</xMotivo><cUF>35</cUF><dhRecbto>2026-12-01T12:00:00-03:00</dhRecbto><tMed>1</tMed>")
            } else if request.contains("<consReciNFe") {
                ("retConsReciNFe", "", "<cStat>104</cStat><xMotivo>Lote processado</xMotivo><protNFe><infProt><chNFe>35261111222333000181550010000000011234567890</chNFe><cStat>100</cStat><xMotivo>Autorizado</xMotivo><nProt>135260000000001</nProt></infProt></protNFe>")
            } else if request.contains("<consSitNFe") {
                ("retConsSitNFe", "", "<cStat>100</cStat><xMotivo>Autorizado</xMotivo><protNFe><infProt><chNFe>35261111222333000181550010000000011234567890</chNFe><cStat>100</cStat><xMotivo>Autorizado</xMotivo><nProt>135260000000002</nProt></infProt></protNFe>")
            } else {
                ("retEnviNFe", "", "<cStat>103</cStat><xMotivo>Lote recebido</xMotivo><infRec><nRec>123456789012345</nRec></infRec>")
            };
            format!(
                "<s:Envelope xmlns:s=\"{SOAP12_NAMESPACE}\"><s:Body><nfeResultMsg><{result_root} xmlns=\"{NFE_NAMESPACE}\"{root_attrs}><tpAmb>2</tpAmb>{status_xml}</{result_root}></nfeResultMsg></s:Body></s:Envelope>"
            )
        })
    }

    fn local_mtls_client_with_responder(
        responder: impl FnOnce(&str) -> String + Send + 'static,
    ) -> (SefazClient, std::thread::JoinHandle<String>) {
        use openssl::{
            asn1::Asn1Time,
            hash::MessageDigest,
            pkey::PKey,
            rsa::Rsa,
            ssl::{SslAcceptor, SslMethod, SslVerifyMode},
            x509::{
                extension::{BasicConstraints, ExtendedKeyUsage, KeyUsage, SubjectAlternativeName},
                X509NameBuilder, X509,
            },
        };
        use std::{
            io::{Read, Write},
            net::TcpListener,
            thread,
        };

        let identity = A1Identity::from_pkcs12_der(TEST_P12, TEST_PASSWORD).unwrap();
        let ca_certificate = X509::from_der(&identity.certificate_der).unwrap();
        let server_key = PKey::from_rsa(Rsa::generate(2048).unwrap()).unwrap();
        let mut name = X509NameBuilder::new().unwrap();
        name.append_entry_by_text("CN", "localhost").unwrap();
        let name = name.build();

        let mut server_cert = X509::builder().unwrap();
        server_cert.set_version(2).unwrap();
        let serial = openssl::bn::BigNum::from_u32(2)
            .unwrap()
            .to_asn1_integer()
            .unwrap();
        server_cert.set_serial_number(&serial).unwrap();
        server_cert.set_subject_name(&name).unwrap();
        server_cert
            .set_issuer_name(ca_certificate.subject_name())
            .unwrap();
        server_cert.set_pubkey(&server_key).unwrap();
        server_cert
            .set_not_before(&Asn1Time::days_from_now(0).unwrap())
            .unwrap();
        server_cert
            .set_not_after(&Asn1Time::days_from_now(2).unwrap())
            .unwrap();
        server_cert
            .append_extension(BasicConstraints::new().critical().build().unwrap())
            .unwrap();
        server_cert
            .append_extension(
                KeyUsage::new()
                    .critical()
                    .digital_signature()
                    .key_encipherment()
                    .build()
                    .unwrap(),
            )
            .unwrap();
        server_cert
            .append_extension(ExtendedKeyUsage::new().server_auth().build().unwrap())
            .unwrap();
        let san = {
            let context = server_cert.x509v3_context(Some(&ca_certificate), None);
            SubjectAlternativeName::new()
                .dns("localhost")
                .ip("127.0.0.1")
                .build(&context)
                .unwrap()
        };
        server_cert.append_extension(san).unwrap();
        server_cert
            .sign(&identity.signing_key, MessageDigest::sha256())
            .unwrap();
        let server_cert = server_cert.build();

        let mut acceptor = SslAcceptor::mozilla_intermediate(SslMethod::tls_server()).unwrap();
        acceptor.set_certificate(&server_cert).unwrap();
        acceptor.set_private_key(&server_key).unwrap();
        acceptor.check_private_key().unwrap();
        acceptor
            .cert_store_mut()
            .add_cert(ca_certificate.clone())
            .unwrap();
        acceptor.set_verify(SslVerifyMode::PEER | SslVerifyMode::FAIL_IF_NO_PEER_CERT);
        let acceptor = acceptor.build();

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            let (socket, _) = listener.accept().unwrap();
            let mut stream = acceptor
                .accept(socket)
                .expect("client certificate must pass mTLS");
            assert!(stream.ssl().peer_certificate().is_some());
            let mut bytes = Vec::new();
            let mut chunk = [0u8; 4096];
            loop {
                let count = stream.read(&mut chunk).unwrap();
                if count == 0 {
                    break;
                }
                bytes.extend_from_slice(&chunk[..count]);
                if let Some(header_end) = bytes.windows(4).position(|w| w == b"\r\n\r\n") {
                    let headers = String::from_utf8_lossy(&bytes[..header_end]);
                    let body_len = headers
                        .lines()
                        .find_map(|line| {
                            let (name, value) = line.split_once(':')?;
                            name.eq_ignore_ascii_case("content-length")
                                .then(|| value.trim().parse::<usize>().ok())
                                .flatten()
                        })
                        .unwrap_or(0);
                    if bytes.len() >= header_end + 4 + body_len {
                        break;
                    }
                }
            }
            let request = String::from_utf8_lossy(&bytes).into_owned();
            let response_body = responder(&request);
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: application/soap+xml; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                response_body.len(),
                response_body
            )
            .unwrap();
            stream.flush().unwrap();
            request
        });

        let root = reqwest::Certificate::from_der(&ca_certificate.to_der().unwrap()).unwrap();
        let endpoint = SefazEndpoint::new(
            SefazEnvironment::Homologation,
            &format!("https://localhost:{}/nfe", address.port()),
        )
        .unwrap();
        let client =
            SefazClient::new_inner(endpoint, identity, Duration::from_secs(10), Some(root))
                .unwrap();
        (client, server)
    }

    #[test]
    fn local_mutual_tls_runs_authorization_return_over_soap12_and_parses_result() {
        let (client, server) = local_mtls_client();
        let result = client.authorization_return("123456789012345").unwrap();
        let request = server.join().unwrap();
        assert_eq!(result.c_stat.as_deref(), Some("104"));
        assert_eq!(result.protocol.as_deref(), Some("135260000000001"));
        assert!(request.contains("application/soap+xml"));
        assert!(request.contains(SOAP12_NAMESPACE));
        assert!(request.contains("<tpAmb>2</tpAmb><nRec>123456789012345</nRec>"));
    }

    #[test]
    fn local_mutual_tls_authorization_signs_with_a1_and_parses_receipt() {
        let (client, server) = local_mtls_client();
        let invoice = super::super::tests::valid_invoice();
        let result = client
            .authorize("000000000000001", true, &[invoice])
            .unwrap();
        let request = server.join().unwrap();

        assert_eq!(result.c_stat.as_deref(), Some("103"));
        assert_eq!(result.n_rec.as_deref(), Some("123456789012345"));
        assert!(request.contains("NFeAutorizacao4"));
        assert!(request.contains("<enviNFe"));
        assert!(request.contains("<Signature xmlns=\"http://www.w3.org/2000/09/xmldsig#\">"));
        assert!(request.contains("<X509Certificate>"));
    }

    #[test]
    fn local_mutual_tls_runs_protocol_query_over_soap12_and_parses_result() {
        let (client, server) = local_mtls_client();
        let mut key = crate::util::gerar_chave_acesso(
            35,
            "2611",
            "11222333000181",
            55,
            1,
            1,
            1,
            12345678,
            None,
        )
        .unwrap();
        let result = client.query_protocol(&key).unwrap();
        let request = server.join().unwrap();
        assert_eq!(result.c_stat.as_deref(), Some("100"));
        assert_eq!(result.protocol.as_deref(), Some("135260000000002"));
        assert!(request.contains(&format!("<chNFe>{key}</chNFe>")));
        key.clear();
    }

    fn valid_inutilization() -> NfeInutilization {
        NfeInutilization {
            c_uf: "35".into(),
            issuer_cnpj: "11222333000181".into(),
            year: 26,
            model: 55,
            series: 1,
            initial_number: 123,
            final_number: 125,
            justification: "Falha de numeracao identificada".into(),
        }
    }

    #[test]
    fn inutilization_request_has_expected_id_and_rejects_invalid_ranges() {
        let request = valid_inutilization();
        let xml = request.to_xml(SefazEnvironment::Homologation).unwrap();
        assert_eq!(request.request_id().len(), 43);
        assert!(xml.contains("<xServ>INUTILIZAR</xServ>"));
        assert!(xml.contains("<tpAmb>2</tpAmb>"));
        for invalid in [
            NfeInutilization {
                initial_number: 125,
                final_number: 123,
                ..request.clone()
            },
            NfeInutilization {
                final_number: 10_123,
                ..request.clone()
            },
            NfeInutilization {
                c_uf: "90".into(),
                ..request.clone()
            },
            NfeInutilization {
                justification: "curta".into(),
                ..request.clone()
            },
            NfeInutilization {
                model: 99,
                ..request.clone()
            },
        ] {
            assert_eq!(
                invalid.to_xml(SefazEnvironment::Homologation),
                Err(NfeError::InvalidSefazRequest)
            );
        }
    }

    #[test]
    fn inutilization_alphanumeric_cnpj_uses_current_schema_shape() {
        let request = NfeInutilization {
            issuer_cnpj: "12ABC34501DE35".into(),
            ..valid_inutilization()
        };
        let unsigned = request.to_xml(SefazEnvironment::Production).unwrap();
        let identity = A1Identity::from_pkcs12_der(TEST_P12, TEST_PASSWORD).unwrap();
        let signed = super::super::signature::sign_xml_fragment(
            &unsigned,
            "infInut",
            &request.request_id(),
            &identity.signing_key,
            &identity.certificate_der,
        )
        .unwrap();
        let schema = super::super::tests::validate_test_xsd(
            &signed,
            "Inutilizacao_NFe_v4.00/inutNFe_v4.00.xsd",
        );
        assert!(
            schema.status.success(),
            "{}",
            String::from_utf8_lossy(&schema.stderr)
        );
        assert!(super::super::tests::verify_test_signature(&signed, "infInut", true).0);
        let invalid = NfeInutilization {
            issuer_cnpj: "12ABC34501DE36".into(),
            ..request
        };
        assert_eq!(
            invalid.to_xml(SefazEnvironment::Production),
            Err(NfeError::InvalidSefazRequest)
        );
    }

    #[test]
    fn inutilization_signed_request_and_response_pass_pinned_schemas_over_local_mtls() {
        let (client, server) = local_mtls_client();
        let result = client.inutilize(&valid_inutilization()).unwrap();
        let request = server.join().unwrap();
        assert_eq!(result.service, SefazService::Inutilization);
        assert_eq!(result.c_stat.as_deref(), Some("102"));
        assert_eq!(result.protocol.as_deref(), Some("135260000000003"));
        assert!(request.contains("NFeInutilizacao4"));
        assert!(request.contains("<Signature xmlns=\"http://www.w3.org/2000/09/xmldsig#\">"));

        let soap_request = request.split_once("\r\n\r\n").unwrap().1;
        let document = ua_cryptography_xml_c14n::roxmltree::Document::parse(soap_request).unwrap();
        let payload = document
            .descendants()
            .find(|n| n.is_element() && n.tag_name().name() == "inutNFe")
            .unwrap();
        let signed_xml = &soap_request[payload.range()];
        let request_schema = super::super::tests::validate_test_xsd(
            signed_xml,
            "Inutilizacao_NFe_v4.00/inutNFe_v4.00.xsd",
        );
        assert!(
            request_schema.status.success(),
            "{}",
            String::from_utf8_lossy(&request_schema.stderr)
        );
        let (valid_signature, details) =
            super::super::tests::verify_test_signature(soap_request, "infInut", true);
        assert!(valid_signature, "{details}");

        let invalid_signature_structure = signed_xml.replacen(
            "<X509Certificate>",
            "<X509Certificate unexpected=\"true\">",
            1,
        );
        assert_ne!(invalid_signature_structure, signed_xml);
        let structural_failure = super::super::tests::validate_test_xsd(
            &invalid_signature_structure,
            "Inutilizacao_NFe_v4.00/inutNFe_v4.00.xsd",
        );
        assert!(!structural_failure.status.success());
        assert!(
            super::super::tests::verify_test_signature(
                &invalid_signature_structure,
                "infInut",
                true,
            )
            .0
        );

        let tampered = signed_xml.replace(
            "Falha de numeracao identificada",
            "Faixa incorreta identificada",
        );
        assert!(super::super::tests::validate_test_xsd(
            &tampered,
            "Inutilizacao_NFe_v4.00/inutNFe_v4.00.xsd",
        )
        .status
        .success());
        assert!(!super::super::tests::verify_test_signature(&tampered, "infInut", true).0);

        let response_xml = "<retInutNFe xmlns=\"http://www.portalfiscal.inf.br/nfe\" versao=\"4.00\"><infInut><tpAmb>2</tpAmb><verAplic>SVRS2026</verAplic><cStat>102</cStat><xMotivo>Inutilizacao homologada</xMotivo><cUF>35</cUF><ano>26</ano><CNPJ>11222333000181</CNPJ><mod>55</mod><serie>1</serie><nNFIni>123</nNFIni><nNFFin>125</nNFFin><dhRecbto>2026-12-01T12:00:00-03:00</dhRecbto><nProt>135260000000003</nProt></infInut></retInutNFe>";
        let response_schema = super::super::tests::validate_test_xsd(
            response_xml,
            "Inutilizacao_NFe_v4.00/retInutNFe_v4.00.xsd",
        );
        assert!(
            response_schema.status.success(),
            "{}",
            String::from_utf8_lossy(&response_schema.stderr)
        );
        let processed_xml = format!(
            "<ProcInutNFe xmlns=\"http://www.portalfiscal.inf.br/nfe\" versao=\"4.00\">{signed_xml}{response_xml}</ProcInutNFe>"
        );
        let processed_schema = super::super::tests::validate_test_xsd(
            &processed_xml,
            "Inutilizacao_NFe_v4.00/procInutNFe_v4.00.xsd",
        );
        assert!(
            processed_schema.status.success(),
            "{}",
            String::from_utf8_lossy(&processed_schema.stderr)
        );
    }

    #[test]
    fn cancellation_is_signed_and_processed_over_local_mtls() {
        let (client, server) = local_mtls_client();
        let access_key = crate::util::gerar_chave_acesso(
            35,
            "2611",
            "11222333000181",
            55,
            1,
            1,
            1,
            12345678,
            None,
        )
        .unwrap();
        let cancellation = NfeCancellation {
            c_uf: "35".into(),
            issuer_cnpj: "11222333000181".into(),
            access_key: access_key.clone(),
            authorization_protocol: "135260000000001".into(),
            occurred_at: "2026-11-30T12:30:00-03:00".into(),
            justification: "Operacao cancelada pelo emitente".into(),
        };
        let result = client.cancel("000000000000001", &cancellation).unwrap();
        let request = server.join().unwrap();
        assert_eq!(result.c_stat.as_deref(), Some("128"));
        assert_eq!(result.protocol_c_stat.as_deref(), Some("135"));
        assert_eq!(result.access_key.as_deref(), Some(access_key.as_str()));
        assert_eq!(result.protocol.as_deref(), Some("135260000000003"));
        assert!(request.contains("NFeRecepcaoEvento4/nfeRecepcaoEvento"));
        assert!(request.contains(&format!("<chNFe>{access_key}</chNFe>")));
        assert!(request.contains("<tpEvento>110111</tpEvento>"));
        assert!(request.contains("<Signature xmlns=\"http://www.w3.org/2000/09/xmldsig#\">"));
        let soap_request = request.split_once("\r\n\r\n").unwrap().1;
        let soap = ua_cryptography_xml_c14n::roxmltree::Document::parse(soap_request).unwrap();
        let envelope = soap.root_element();
        assert!(envelope.has_tag_name((SOAP12_NAMESPACE, "Envelope")));
        let body = envelope.first_element_child().unwrap();
        assert!(body.has_tag_name((SOAP12_NAMESPACE, "Body")));
        let message = body.first_element_child().unwrap();
        let wsdl = SefazService::EventReception.service_namespace();
        assert!(message.has_tag_name((wsdl.as_str(), "nfeDadosMsg")));
        let batch = message.first_element_child().unwrap();
        assert!(batch.has_tag_name((NFE_NAMESPACE, "envEvento")));
        let batch_xml = &soap_request[batch.range()];
        let event = batch
            .children()
            .find(|node| node.has_tag_name((NFE_NAMESPACE, "evento")))
            .unwrap();
        let detail = event
            .descendants()
            .find(|node| node.has_tag_name((NFE_NAMESPACE, "detEvento")))
            .unwrap();
        let with_namespace = |node: ua_cryptography_xml_c14n::roxmltree::Node<'_, '_>| {
            let tag = format!("<{} ", node.tag_name().name());
            soap_request[node.range()].replacen(
                &tag,
                &format!("{tag}xmlns=\"{NFE_NAMESPACE}\" "),
                1,
            )
        };
        let validate_xsd = |xml, schema| {
            super::super::tests::validate_test_xsd(xml, &format!("Evento_Canc_PL_v1.01/{schema}"))
        };
        const BATCH_XSD: &str = "envEventoCancNFe_v1.00.xsd";
        const EVENT_XSD: &str = "eventoCancNFe_v1.00.xsd";
        let standalone_event = with_namespace(event);
        let standalone_detail = with_namespace(detail);
        for (xml, schema) in [
            (batch_xml, BATCH_XSD),
            (standalone_event.as_str(), EVENT_XSD),
            (standalone_detail.as_str(), "e110111_v1.00.xsd"),
        ] {
            let result = validate_xsd(xml, schema);
            assert!(
                result.status.success(),
                "{schema} rejected the generated XML: {}",
                String::from_utf8_lossy(&result.stderr)
            );
        }

        for xml in [batch_xml, soap_request] {
            let (valid, output) = independent_event_signature_check(xml);
            assert!(valid, "independent verifier: {output}");
        }

        // X509Certificate is outside SignedInfo and the signed infEvento.
        // An extra attribute violates the schema without changing the key or digest.
        let invalid_signature_structure = batch_xml.replacen(
            "<X509Certificate>",
            "<X509Certificate unexpected=\"true\">",
            1,
        );
        assert_ne!(invalid_signature_structure, batch_xml);
        let result = validate_xsd(&invalid_signature_structure, BATCH_XSD);
        assert!(
            !result.status.success(),
            "XSD accepted an unexpected attribute"
        );
        assert!(
            String::from_utf8_lossy(&result.stderr).contains("unexpected"),
            "expected a schema error for the extra attribute: {}",
            String::from_utf8_lossy(&result.stderr)
        );
        let (valid, output) = independent_event_signature_check(&invalid_signature_structure);
        assert!(valid, "cryptographic signature changed: {output}");

        let tampered_xml = batch_xml.replace(
            "Operacao cancelada pelo emitente",
            "Operacao cancelada pelo emitente alterada",
        );
        assert!(validate_xsd(&tampered_xml, BATCH_XSD).status.success());
        assert!(!independent_event_signature_check(&tampered_xml).0);
        assert!(NfeCancellation {
            issuer_cnpj: "11222333000262".into(),
            ..cancellation.clone()
        }
        .to_xml(SefazEnvironment::Homologation, "000000000000001")
        .is_ok());
        let mut invalid_protocol = NfeCancellation {
            authorization_protocol: "1352600000000001".into(),
            ..cancellation.clone()
        };
        assert_eq!(
            invalid_protocol.to_xml(SefazEnvironment::Homologation, "000000000000001"),
            Err(NfeError::InvalidSefazRequest)
        );
        invalid_protocol.authorization_protocol = "13526000000000".into();
        assert_eq!(
            invalid_protocol.to_xml(SefazEnvironment::Homologation, "000000000000001"),
            Err(NfeError::InvalidSefazRequest)
        );
    }

    #[test]
    fn cancellation_rejects_invalid_contract_fields() {
        let key = crate::util::gerar_chave_acesso(
            35,
            "2611",
            "11222333000181",
            55,
            1,
            1,
            1,
            12345678,
            None,
        )
        .unwrap();
        let mut event = NfeCancellation {
            c_uf: "35".into(),
            issuer_cnpj: "11222333000181".into(),
            access_key: key,
            authorization_protocol: "135260000000001".into(),
            occurred_at: "2026-11-30T12:30:00-03:00".into(),
            justification: "Operacao cancelada pelo emitente".into(),
        };
        assert!(event.to_xml(SefazEnvironment::Homologation, "1").is_ok());
        event.justification = "curta".into();
        assert_eq!(
            event.to_xml(SefazEnvironment::Homologation, "1"),
            Err(NfeError::InvalidSefazRequest)
        );
        for justification in [
            " Operacao cancelada pelo emitente",
            "Operacao cancelada pelo emitente ",
            "Operacao cancelada pelo emitente ✓",
        ] {
            event.justification = justification.into();
            assert_eq!(
                event.to_xml(SefazEnvironment::Homologation, "1"),
                Err(NfeError::InvalidSefazRequest)
            );
        }
        event.justification = "Operação cancelada pelo emitente".into();
        for date in [
            "2026-11-30T12:30:00Z",
            "2026-11-30T12:30:00.1-03:00",
            "2026-11-30T12:30:00-03:30",
            "2026-11-30T12:30:60-03:00",
            "2026-11-30T12:30:00-12:00",
            "2100-11-30T12:30:00-03:00",
        ] {
            event.occurred_at = date.into();
            assert_eq!(
                event.to_xml(SefazEnvironment::Homologation, "1"),
                Err(NfeError::InvalidSefazRequest)
            );
        }
        event.occurred_at = "2028-02-29T12:30:00-03:00".into();
        assert!(event.to_xml(SefazEnvironment::Homologation, "1").is_ok());
        event.issuer_cnpj = "22333444000181".into();
        assert_eq!(
            event.to_xml(SefazEnvironment::Homologation, "1"),
            Err(NfeError::InvalidSefazRequest)
        );
        event.issuer_cnpj = "11222333000181".into();
        event.occurred_at = "2026-02-30T12:30:00-03:00".into();
        assert_eq!(
            event.to_xml(SefazEnvironment::Homologation, "1"),
            Err(NfeError::InvalidSefazRequest)
        );
    }
    #[test]
    fn service_status_request_and_response_pass_official_schemas_over_local_mtls() {
        let (client, server) = local_mtls_client();
        let query = NfeServiceStatusQuery::new("35");
        let result = client.query_service_status(&query).unwrap();
        let request = server.join().unwrap();

        assert!(result.is_in_operation());
        assert_eq!(result.environment, SefazEnvironment::Homologation);
        assert_eq!(result.http_status, 200);
        assert_eq!(result.version.as_deref(), Some("4.00"));
        assert_eq!(result.tp_amb.as_deref(), Some("2"));
        assert_eq!(result.ver_aplic.as_deref(), Some("SVRS2026"));
        assert_eq!(result.c_stat.as_deref(), Some("107"));
        assert_eq!(result.x_motivo.as_deref(), Some("Servico em Operacao"));
        assert_eq!(result.c_uf.as_deref(), Some("35"));
        assert_eq!(
            result.dh_recbto.as_deref(),
            Some("2026-12-01T12:00:00-03:00")
        );
        assert_eq!(result.t_med, Some(1));
        assert!(result.dh_retorno.is_none());
        assert!(result.x_obs.is_none());
        assert!(result.soap_fault.is_none());

        assert!(request.contains("application/soap+xml"));
        assert!(request.contains("NFeStatusServico4/nfeStatusServicoNF"));

        let soap_request = request.split_once("\r\n\r\n").unwrap().1;
        let soap = ua_cryptography_xml_c14n::roxmltree::Document::parse(soap_request).unwrap();
        let envelope = soap.root_element();
        assert!(envelope.has_tag_name((SOAP12_NAMESPACE, "Envelope")));
        let body = envelope.first_element_child().unwrap();
        assert!(body.has_tag_name((SOAP12_NAMESPACE, "Body")));
        let message = body.first_element_child().unwrap();
        assert!(message.has_tag_name((
            SefazService::ServiceStatus.service_namespace().as_str(),
            "nfeDadosMsg"
        )));
        let payload = message.first_element_child().unwrap();
        assert!(payload.has_tag_name((NFE_NAMESPACE, "consStatServ")));
        let request_xml = &soap_request[payload.range()];
        let request_schema = super::super::tests::validate_test_xsd(
            request_xml,
            "StatusServico_NFe_v4.00/consStatServ_v4.00.xsd",
        );
        assert!(
            request_schema.status.success(),
            "{}",
            String::from_utf8_lossy(&request_schema.stderr)
        );

        let response_xml = "<retConsStatServ xmlns=\"http://www.portalfiscal.inf.br/nfe\" versao=\"4.00\"><tpAmb>2</tpAmb><verAplic>SVRS2026</verAplic><cStat>107</cStat><xMotivo>Servico em Operacao</xMotivo><cUF>35</cUF><dhRecbto>2026-12-01T12:00:00-03:00</dhRecbto><tMed>1</tMed></retConsStatServ>";
        let response_schema = super::super::tests::validate_test_xsd(
            response_xml,
            "StatusServico_NFe_v4.00/retConsStatServ_v4.00.xsd",
        );
        assert!(
            response_schema.status.success(),
            "{}",
            String::from_utf8_lossy(&response_schema.stderr)
        );

        let embedded_maintenance = format!(
            "<s:Envelope xmlns:s=\"{SOAP12_NAMESPACE}\"><s:Body><nfeResultMsg xmlns=\"http://www.portalfiscal.inf.br/nfe/wsdl/NFeStatusServico4\">&lt;retConsStatServ xmlns=\"{NFE_NAMESPACE}\" versao=\"4.00\"&gt;&lt;tpAmb&gt;1&lt;/tpAmb&gt;&lt;verAplic&gt;SVRS2026&lt;/verAplic&gt;&lt;cStat&gt;108&lt;/cStat&gt;&lt;xMotivo&gt;Servico Paralisado Momentaneamente&lt;/xMotivo&gt;&lt;cUF&gt;43&lt;/cUF&gt;&lt;dhRecbto&gt;2026-12-01T12:00:00-03:00&lt;/dhRecbto&gt;&lt;dhRetorno&gt;2026-12-01T14:00:00-03:00&lt;/dhRetorno&gt;&lt;xObs&gt;Manutencao programada&lt;/xObs&gt;&lt;/retConsStatServ&gt;</nfeResultMsg></s:Body></s:Envelope>"
        );
        let maintenance_response = SefazResponse {
            environment: SefazEnvironment::Production,
            status: 200,
            body: embedded_maintenance,
        };
        let maintenance = maintenance_response.parse_service_status().unwrap();
        assert!(!maintenance.is_in_operation());
        assert_eq!(maintenance.c_stat.as_deref(), Some("108"));
        assert_eq!(maintenance.c_uf.as_deref(), Some("43"));
        assert_eq!(
            maintenance.dh_retorno.as_deref(),
            Some("2026-12-01T14:00:00-03:00")
        );
        assert_eq!(maintenance.x_obs.as_deref(), Some("Manutencao programada"));
        assert_eq!(maintenance.t_med, None);
        let generic = maintenance_response
            .parse(SefazService::ServiceStatus)
            .unwrap();
        assert_eq!(generic.c_stat.as_deref(), Some("108"));
    }

    #[test]
    fn service_status_rejects_invalid_inputs_and_malformed_or_mismatched_responses() {
        for invalid_uf in ["", "3", "90", "91", "99", "SP", "35<script>"] {
            assert_eq!(
                NfeServiceStatusQuery::new(invalid_uf).to_xml(SefazEnvironment::Homologation),
                Err(NfeError::InvalidSefazRequest),
                "expected rejection for cUF={invalid_uf}"
            );
        }

        let invalid_request_schema = super::super::tests::validate_test_xsd(
            "<consStatServ xmlns=\"http://www.portalfiscal.inf.br/nfe\" versao=\"4.00\"><tpAmb>2</tpAmb><cUF>99</cUF><xServ>STATUS</xServ></consStatServ>",
            "StatusServico_NFe_v4.00/consStatServ_v4.00.xsd",
        );
        assert!(!invalid_request_schema.status.success());

        let (mismatch_client, mismatch_server) = local_mtls_client_with_responder(|_| {
            format!(
                "<s:Envelope xmlns:s=\"{SOAP12_NAMESPACE}\"><s:Body><nfeResultMsg><retConsStatServ xmlns=\"{NFE_NAMESPACE}\" versao=\"4.00\"><tpAmb>1</tpAmb><verAplic>SVRS2026</verAplic><cStat>107</cStat><xMotivo>Servico em Operacao</xMotivo><cUF>35</cUF><dhRecbto>2026-12-01T12:00:00-03:00</dhRecbto></retConsStatServ></nfeResultMsg></s:Body></s:Envelope>"
            )
        });
        assert_eq!(
            mismatch_client.query_service_status(&NfeServiceStatusQuery::new("35")),
            Err(NfeError::SefazEnvironmentMismatch)
        );
        let _ = mismatch_server.join().unwrap();

        let (fault_client, fault_server) = local_mtls_client_with_responder(|_| {
            format!(
                "<s:Envelope xmlns:s=\"{SOAP12_NAMESPACE}\"><s:Body><s:Fault><s:Code><s:Value>s:Receiver</s:Value></s:Code><s:Reason><s:Text xml:lang=\"pt\">Indisponivel</s:Text></s:Reason></s:Fault></s:Body></s:Envelope>"
            )
        });
        let fault = fault_client
            .query_service_status(&NfeServiceStatusQuery::new("35"))
            .unwrap();
        let _ = fault_server.join().unwrap();
        assert!(!fault.is_in_operation());
        assert_eq!(
            fault.soap_fault.as_ref().and_then(|f| f.reason.as_deref()),
            Some("Indisponivel")
        );

        let wrap = |inner: &str| {
            SefazResponse {
            environment: SefazEnvironment::Homologation,
            status: 200,
            body: format!(
                "<s:Envelope xmlns:s=\"{SOAP12_NAMESPACE}\"><s:Body><nfeResultMsg>{inner}</nfeResultMsg></s:Body></s:Envelope>"
            ),
        }
        };
        for bad_payload in [
            format!("<retConsStatServ xmlns=\"{NFE_NAMESPACE}\" versao=\"3.10\"><tpAmb>2</tpAmb><verAplic>SVRS</verAplic><cStat>107</cStat><xMotivo>Ok</xMotivo><cUF>35</cUF><dhRecbto>2026-12-01T12:00:00-03:00</dhRecbto></retConsStatServ>"),
            format!("<retConsStatServ xmlns=\"{NFE_NAMESPACE}\"><tpAmb>2</tpAmb><verAplic>SVRS</verAplic><cStat>107</cStat><xMotivo>Ok</xMotivo><cUF>35</cUF><dhRecbto>2026-12-01T12:00:00-03:00</dhRecbto></retConsStatServ>"),
            format!("<retConsStatServ xmlns=\"urn:attacker\" versao=\"4.00\"><tpAmb>2</tpAmb><verAplic>SVRS</verAplic><cStat>107</cStat><xMotivo>Ok</xMotivo><cUF>35</cUF><dhRecbto>2026-12-01T12:00:00-03:00</dhRecbto></retConsStatServ>"),
            format!("<retConsStatServ xmlns=\"{NFE_NAMESPACE}\" versao=\"4.00\"><tpAmb>2</tpAmb><verAplic>SVRS</verAplic><cStat>10</cStat><xMotivo>Ok</xMotivo><cUF>35</cUF><dhRecbto>2026-12-01T12:00:00-03:00</dhRecbto></retConsStatServ>"),
            format!("<retConsStatServ xmlns=\"{NFE_NAMESPACE}\" versao=\"4.00\"><tpAmb>2</tpAmb><verAplic>SVRS</verAplic><cStat>107</cStat><xMotivo>Ok</xMotivo><cUF>99</cUF><dhRecbto>2026-12-01T12:00:00-03:00</dhRecbto></retConsStatServ>"),
            format!("<retConsStatServ xmlns=\"{NFE_NAMESPACE}\" versao=\"4.00\"><tpAmb>2</tpAmb><verAplic>SVRS</verAplic><cStat>107</cStat><xMotivo>Ok</xMotivo><cUF>35</cUF><dhRecbto>2026-02-30T12:00:00-03:00</dhRecbto></retConsStatServ>"),
            format!("<retConsStatServ xmlns=\"{NFE_NAMESPACE}\" versao=\"4.00\"><tpAmb>2</tpAmb><verAplic>SVRS</verAplic><cStat>107</cStat><xMotivo>Ok</xMotivo><cUF>35</cUF><dhRecbto>2026-12-01T12:00:00-03:00</dhRecbto><tMed>abc</tMed></retConsStatServ>"),
            format!("<retConsStatServ xmlns=\"{NFE_NAMESPACE}\" versao=\"4.00\"><tpAmb>2</tpAmb><verAplic>SVRS</verAplic><cStat>107</cStat><xMotivo>Ok</xMotivo><cUF>35</cUF><dhRecbto>2026-12-01T12:00:00-03:00</dhRecbto><tMed>12345</tMed></retConsStatServ>"),
            format!("<retConsStatServ xmlns=\"{NFE_NAMESPACE}\" versao=\"4.00\"><tpAmb>2</tpAmb><cStat>107</cStat><verAplic>SVRS</verAplic><xMotivo>Ok</xMotivo><cUF>35</cUF><dhRecbto>2026-12-01T12:00:00-03:00</dhRecbto></retConsStatServ>"),
            format!("<retConsStatServ xmlns=\"{NFE_NAMESPACE}\" versao=\"4.00\"><tpAmb>2</tpAmb><verAplic>SVRS</verAplic><cStat>107</cStat><xMotivo>Ok</xMotivo><cUF>35</cUF></retConsStatServ>"),
        ] {
            assert_eq!(
                wrap(&bad_payload).parse_service_status(),
                Err(NfeError::InvalidSefazResponse),
                "expected rejection for payload={bad_payload}"
            );
        }
    }

    #[test]
    fn rejects_invalid_receipt_and_access_key_inputs() {
        assert!(!valid_numeric_identifier("12<script>", 15));
        assert!(!valid_numeric_identifier("", 15));
    }
}
