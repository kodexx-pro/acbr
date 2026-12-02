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

pub use super::catalog::{
    NfeFiscalModel, SefazAuthorizer, SefazCatalogEntry, SefazEndpointCatalog, SefazRoutingMode,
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
    RegistrationQuery,
    DfeDistribution,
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
            Self::RegistrationQuery => "CadConsultaCadastro4",
            Self::DfeDistribution => "NFeDistribuicaoDFe",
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
            Self::RegistrationQuery => "consultaCadastro",
            Self::DfeDistribution => "nfeDistDFeInteresse",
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
            Self::RegistrationQuery => "ConsCad",
            Self::DfeDistribution => "distDFeInt",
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
            Self::RegistrationQuery => "retConsCad",
            Self::DfeDistribution => "retDistDFeInt",
            Self::EventReception => "retEnvEvento",
            Self::Inutilization => "retInutNFe",
        }
    }
    fn is_result_wrapper(self, name: &str) -> bool {
        match self {
            Self::RegistrationQuery => matches!(
                name,
                "nfeResultMsg" | "consultaCadastroResult" | "consultaCadastro4Result"
            ),
            Self::DfeDistribution => matches!(name, "nfeDistDFeInteresseResult" | "nfeResultMsg"),
            _ => name == "nfeResultMsg",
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
    pub const fn registration_query() -> Self {
        Self {
            service: SefazService::RegistrationQuery,
        }
    }
    pub const fn dfe_distribution() -> Self {
        Self {
            service: SefazService::DfeDistribution,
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
        if self.service == SefazService::DfeDistribution {
            return Ok(format!(
                "<Envelope xmlns=\"{SOAP12_NAMESPACE}\"><Body><nfeDistDFeInteresse xmlns=\"{}\"><nfeDadosMsg>{payload_xml}</nfeDadosMsg></nfeDistDFeInteresse></Body></Envelope>",
                self.service.service_namespace()
            ));
        }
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
            SefazService::RegistrationQuery => input.to_owned(),
            SefazService::DfeDistribution => input.to_owned(),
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
        let payload = self.build_authorization_payload(batch_id, synchronous, invoices)?;
        self.execute(&SefazOperation::authorization(), &payload)
    }

    /// Autoriza lote NF-e (`NFeAutorizacao4`) e devolve o retorno estruturado
    /// (`retEnviNFe` v4.00) com recibo assíncrono (`infRec`) ou protocolo
    /// síncrono (`protNFe`) completo.
    pub fn authorize_detailed(
        &self,
        batch_id: &str,
        synchronous: bool,
        invoices: &[Nfe],
    ) -> Result<NfeAuthorizationResult, NfeError> {
        let payload = self.build_authorization_payload(batch_id, synchronous, invoices)?;
        let response = self.send(&SefazOperation::authorization(), &payload)?;
        response.parse_authorization()
    }

    fn build_authorization_payload(
        &self,
        batch_id: &str,
        synchronous: bool,
        invoices: &[Nfe],
    ) -> Result<String, NfeError> {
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
        Ok(payload)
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

    /// Consulta o processamento assíncrono de lote (`NFeRetAutorizacao4`) pelo
    /// recibo exato de 15 dígitos (`TRec`), validando e devolvendo os protocolos
    /// individuais (`retConsReciNFe` v4.00).
    pub fn query_authorization_return(
        &self,
        receipt: &str,
    ) -> Result<NfeAuthorizationReturnResult, NfeError> {
        if !valid_exact_numeric_identifier(receipt, 15) {
            return Err(NfeError::InvalidSefazRequest);
        }
        let operation = SefazOperation::authorization_return();
        let payload = operation.request_payload(self.endpoint.environment(), receipt);
        let response = self.send(&operation, &payload)?;
        response.parse_authorization_return()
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

    /// Consulta a situação atual da NF-e (`NFeConsultaProtocolo4`) e devolve o
    /// retorno estruturado (`retConsSitNFe` v4.00) incluindo protocolo,
    /// cancelamento legado opcional e eventos vinculados (`procEventoNFe`).
    pub fn query_protocol_detailed(
        &self,
        access_key: &str,
    ) -> Result<NfeProtocolQueryResult, NfeError> {
        if !crate::util::validar_chave(access_key) {
            return Err(NfeError::InvalidAccessKey);
        }
        let operation = SefazOperation::protocol_query();
        let payload = operation.request_payload(self.endpoint.environment(), access_key);
        let response = self.send(&operation, &payload)?;
        response.parse_protocol_query()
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
    /// Consulta o cadastro de contribuintes do ICMS (`CadConsultaCadastro4`, leiaute 2.00)
    /// para a UF informada no endpoint configurado, validando pedido e retorno `retConsCad`.
    pub fn query_registration(
        &self,
        query: &NfeRegistrationQuery,
    ) -> Result<NfeRegistrationResult, NfeError> {
        let payload = query.to_xml()?;
        let response = self.send(&SefazOperation::registration_query(), &payload)?;
        response.parse_registration_query()
    }
    /// Consulta a distribuição de DF-e de interesse (`NFeDistribuicaoDFe`, leiaute 1.01)
    /// no Ambiente Nacional, validando entrada/saída e descompactando `docZip` (GZip/Base64).
    pub fn distribute_dfe(&self, query: &NfeDistDfeQuery) -> Result<NfeDistDfeResult, NfeError> {
        let payload = query.to_xml(self.endpoint.environment())?;
        let response = self.send(&SefazOperation::dfe_distribution(), &payload)?;
        response.parse_dist_dfe()
    }
    /// Registra evento de cancelamento (tpEvento=110111), assinado com a chave
    /// A1 carregada em memória. Não envia nada além do endpoint configurado.
    pub fn cancel(
        &self,
        batch_id: &str,
        cancellation: &NfeCancellation,
    ) -> Result<SefazServiceResult, NfeError> {
        let unsigned = cancellation.to_xml(self.endpoint.environment(), batch_id)?;
        let response = self.sign_and_send_event(&unsigned, &cancellation.event_id())?;
        let result = response.parse(SefazService::EventReception)?;
        result.validate_environment()?;
        Ok(result)
    }

    /// Registra evento de Carta de Correção Eletrônica (CC-e, tpEvento=110110)
    /// para NF-e modelo 55, assinando `infEvento` com a identidade A1 e
    /// validando o retorno `retEnvEvento` v1.00.
    pub fn send_correction_letter(
        &self,
        batch_id: &str,
        letter: &NfeCorrectionLetter,
    ) -> Result<NfeEventBatchResult, NfeError> {
        let unsigned = letter.to_xml(self.endpoint.environment(), batch_id)?;
        let response = self.sign_and_send_event(&unsigned, &letter.event_id())?;
        response.parse_event_reception()
    }

    /// Registra evento de Manifestação do Destinatário (`210200`, `210210`,
    /// `210220` ou `210240`) destinado ao Ambiente Nacional (`cOrgao=91`),
    /// assinando `infEvento` com a identidade A1 e validando `retEnvEvento` v1.00.
    pub fn send_manifestation(
        &self,
        batch_id: &str,
        manifestation: &NfeRecipientManifestation,
    ) -> Result<NfeEventBatchResult, NfeError> {
        let unsigned = manifestation.to_xml(self.endpoint.environment(), batch_id)?;
        let response = self.sign_and_send_event(&unsigned, &manifestation.event_id())?;
        response.parse_event_reception()
    }

    fn sign_and_send_event(
        &self,
        unsigned_xml: &str,
        event_id: &str,
    ) -> Result<SefazResponse, NfeError> {
        let signed = super::signature::sign_xml_fragment(
            unsigned_xml,
            "infEvento",
            event_id,
            &self.signing_key,
            &self.certificate_der,
        )?;
        self.send(&SefazOperation::event_reception(), &signed)
    }

    /// Inutiliza uma faixa de numeração (modelo 55 ou 65), assinando `infInut`
    /// com a identidade A1 e usando o endpoint configurado explicitamente.
    pub fn inutilize(&self, request: &NfeInutilization) -> Result<SefazServiceResult, NfeError> {
        let signed = self.build_signed_inutilization(request)?;
        self.execute(&SefazOperation::inutilization(), &signed)
    }

    /// Inutiliza uma faixa de numeração (`NFeInutilizacao4`) e devolve todos os
    /// campos estruturados e validados de `retInutNFe` v4.00.
    pub fn inutilize_detailed(
        &self,
        request: &NfeInutilization,
    ) -> Result<NfeInutilizationResult, NfeError> {
        let signed = self.build_signed_inutilization(request)?;
        let response = self.send(&SefazOperation::inutilization(), &signed)?;
        response.parse_inutilization()
    }

    fn build_signed_inutilization(&self, request: &NfeInutilization) -> Result<String, NfeError> {
        let unsigned = request.to_xml(self.endpoint.environment())?;
        super::signature::sign_xml_fragment(
            &unsigned,
            "infInut",
            &request.request_id(),
            &self.signing_key,
            &self.certificate_der,
        )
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

/// Identificação exclusiva do autor de evento NF-e (CNPJ 14 dígitos ou CPF 11 dígitos).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NfeEventAuthor {
    Cnpj(String),
    Cpf(String),
}

impl NfeEventAuthor {
    fn validate(&self) -> Result<(), NfeError> {
        let valid = match self {
            Self::Cnpj(cnpj) => {
                valid_numeric_identifier(cnpj, 14)
                    && cnpj.len() == 14
                    && crate::util::validar_cnpj_dfe(cnpj)
            }
            Self::Cpf(cpf) => {
                valid_numeric_identifier(cpf, 11)
                    && cpf.len() == 11
                    && crate::util::validar_cpf_dfe(cpf)
            }
        };
        if valid {
            Ok(())
        } else {
            Err(NfeError::InvalidSefazRequest)
        }
    }

    fn to_xml_element(&self) -> Result<String, NfeError> {
        self.validate()?;
        Ok(match self {
            Self::Cnpj(cnpj) => format!("<CNPJ>{cnpj}</CNPJ>"),
            Self::Cpf(cpf) => format!("<CPF>{cpf}</CPF>"),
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

/// Pedido tipado de Carta de Correção Eletrônica NF-e (MOC, tpEvento 110110, modelo 55).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NfeCorrectionLetter {
    pub c_uf: String,
    pub author: NfeEventAuthor,
    pub access_key: String,
    pub sequence: u8,
    pub occurred_at: String,
    pub correction: String,
}

/// Modalidade oficial de Manifestação do Destinatário (MOC, `NFeRecepcaoEvento4` / AN).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NfeManifestationKind {
    /// `210200` — Confirmação da Operação.
    Confirmation,
    /// `210210` — Ciência da Operação (Ciência da Emissão).
    Awareness,
    /// `210220` — Desconhecimento da Operação.
    UnknownOperation,
    /// `210240` — Operação não Realizada (exige justificativa).
    OperationNotPerformed,
}

impl NfeManifestationKind {
    pub const fn code(self) -> &'static str {
        match self {
            Self::Confirmation => "210200",
            Self::Awareness => "210210",
            Self::UnknownOperation => "210220",
            Self::OperationNotPerformed => "210240",
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::Confirmation => "Confirmacao da Operacao",
            Self::Awareness => "Ciencia da Operacao",
            Self::UnknownOperation => "Desconhecimento da Operacao",
            Self::OperationNotPerformed => "Operacao nao Realizada",
        }
    }
}

/// Pedido tipado de Manifestação do Destinatário NF-e (modelo 55, `cOrgao = 91` AN).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NfeRecipientManifestation {
    pub kind: NfeManifestationKind,
    pub author: NfeEventAuthor,
    pub access_key: String,
    pub sequence: u8,
    pub occurred_at: String,
    pub justification: Option<String>,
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

/// Filtro exclusivo da consulta de cadastro (`ConsCad/infCons`: `IE`, `CNPJ` ou `CPF`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NfeRegistrationFilter {
    Ie(String),
    Cnpj(String),
    Cpf(String),
}

/// Pedido de consulta ao cadastro de contribuintes do ICMS (`CadConsultaCadastro4`, leiaute 2.00).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NfeRegistrationQuery {
    pub uf: String,
    pub filter: NfeRegistrationFilter,
}

impl NfeRegistrationQuery {
    pub fn by_ie(uf: impl Into<String>, ie: impl Into<String>) -> Self {
        Self {
            uf: uf.into(),
            filter: NfeRegistrationFilter::Ie(ie.into()),
        }
    }

    pub fn by_cnpj(uf: impl Into<String>, cnpj: impl Into<String>) -> Self {
        Self {
            uf: uf.into(),
            filter: NfeRegistrationFilter::Cnpj(cnpj.into()),
        }
    }

    pub fn by_cpf(uf: impl Into<String>, cpf: impl Into<String>) -> Self {
        Self {
            uf: uf.into(),
            filter: NfeRegistrationFilter::Cpf(cpf.into()),
        }
    }

    /// Serializa `ConsCad` v2.00 validando `UF` (`TUfCons`) e o argumento de pesquisa.
    pub fn to_xml(&self) -> Result<String, NfeError> {
        self.validate()?;
        let filter_xml = match &self.filter {
            NfeRegistrationFilter::Ie(ie) => format!("<IE>{ie}</IE>"),
            NfeRegistrationFilter::Cnpj(cnpj) => format!("<CNPJ>{cnpj}</CNPJ>"),
            NfeRegistrationFilter::Cpf(cpf) => format!("<CPF>{cpf}</CPF>"),
        };
        Ok(format!(
            "<ConsCad xmlns=\"{NFE_NAMESPACE}\" versao=\"2.00\"><infCons><xServ>CONS-CAD</xServ><UF>{}</UF>{filter_xml}</infCons></ConsCad>",
            self.uf
        ))
    }

    fn validate(&self) -> Result<(), NfeError> {
        if !valid_uf_sigla_cons(&self.uf) {
            return Err(NfeError::InvalidSefazRequest);
        }
        let valid_filter = match &self.filter {
            NfeRegistrationFilter::Ie(ie) => {
                (2..=14).contains(&ie.len())
                    && ie.bytes().all(|b| b.is_ascii_digit())
                    && if self.uf == "SU" {
                        crate::util::validar_isuf(ie)
                    } else {
                        crate::util::validar_ie_dfe(ie, &self.uf)
                    }
            }
            NfeRegistrationFilter::Cnpj(cnpj) => valid_cnpj_identifier(cnpj),
            NfeRegistrationFilter::Cpf(cpf) => valid_cpf_identifier(cpf),
        };
        if !valid_filter {
            return Err(NfeError::InvalidSefazRequest);
        }
        Ok(())
    }
}

/// Identificação exclusiva do ator interessado em `NFeDistribuicaoDFe`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NfeDistDfeActor {
    Cnpj(String),
    Cpf(String),
}

/// Modalidade exclusiva de consulta em `NFeDistribuicaoDFe`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NfeDistDfeFilter {
    DistNsu { ult_nsu: String },
    ConsNsu { nsu: String },
    ConsChNfe { access_key: String },
}

/// Pedido de distribuição de DF-e de interesse (`NFeDistribuicaoDFe`, leiaute 1.01).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NfeDistDfeQuery {
    pub c_uf_autor: Option<String>,
    pub actor: NfeDistDfeActor,
    pub filter: NfeDistDfeFilter,
}

impl NfeDistDfeQuery {
    pub fn from_last_nsu(
        c_uf_autor: Option<String>,
        actor: NfeDistDfeActor,
        ult_nsu: impl Into<String>,
    ) -> Self {
        Self {
            c_uf_autor,
            actor,
            filter: NfeDistDfeFilter::DistNsu {
                ult_nsu: ult_nsu.into(),
            },
        }
    }

    pub fn by_nsu(
        c_uf_autor: Option<String>,
        actor: NfeDistDfeActor,
        nsu: impl Into<String>,
    ) -> Self {
        Self {
            c_uf_autor,
            actor,
            filter: NfeDistDfeFilter::ConsNsu { nsu: nsu.into() },
        }
    }

    pub fn by_access_key(
        c_uf_autor: Option<String>,
        actor: NfeDistDfeActor,
        access_key: impl Into<String>,
    ) -> Self {
        Self {
            c_uf_autor,
            actor,
            filter: NfeDistDfeFilter::ConsChNfe {
                access_key: access_key.into(),
            },
        }
    }

    /// Serializa `distDFeInt` v1.01 validando UF, ator (`CNPJ`/`CPF`) e filtro (`distNSU`, `consNSU` ou `consChNFe`).
    pub fn to_xml(&self, environment: SefazEnvironment) -> Result<String, NfeError> {
        self.validate()?;
        let uf_xml = match &self.c_uf_autor {
            Some(c_uf) => format!("<cUFAutor>{c_uf}</cUFAutor>"),
            None => String::new(),
        };
        let actor_xml = match &self.actor {
            NfeDistDfeActor::Cnpj(cnpj) => format!("<CNPJ>{cnpj}</CNPJ>"),
            NfeDistDfeActor::Cpf(cpf) => format!("<CPF>{cpf}</CPF>"),
        };
        let filter_xml = match &self.filter {
            NfeDistDfeFilter::DistNsu { ult_nsu } => {
                format!("<distNSU><ultNSU>{ult_nsu}</ultNSU></distNSU>")
            }
            NfeDistDfeFilter::ConsNsu { nsu } => format!("<consNSU><NSU>{nsu}</NSU></consNSU>"),
            NfeDistDfeFilter::ConsChNfe { access_key } => {
                format!("<consChNFe><chNFe>{access_key}</chNFe></consChNFe>")
            }
        };
        Ok(format!(
            "<distDFeInt xmlns=\"{NFE_NAMESPACE}\" versao=\"1.01\"><tpAmb>{}</tpAmb>{uf_xml}{actor_xml}{filter_xml}</distDFeInt>",
            environment.tp_amb()
        ))
    }

    fn validate(&self) -> Result<(), NfeError> {
        if let Some(ref c_uf) = self.c_uf_autor {
            if !valid_state_code(c_uf) {
                return Err(NfeError::InvalidSefazRequest);
            }
        }
        let valid_actor = match &self.actor {
            NfeDistDfeActor::Cnpj(cnpj) => valid_cnpj_identifier(cnpj),
            NfeDistDfeActor::Cpf(cpf) => valid_cpf_identifier(cpf),
        };
        let valid_filter = match &self.filter {
            NfeDistDfeFilter::DistNsu { ult_nsu } => valid_nsu(ult_nsu),
            NfeDistDfeFilter::ConsNsu { nsu } => valid_nsu(nsu),
            NfeDistDfeFilter::ConsChNfe { access_key } => crate::util::validar_chave(access_key),
        };
        if !valid_actor || !valid_filter {
            return Err(NfeError::InvalidSefazRequest);
        }
        Ok(())
    }
}

fn valid_cpf_identifier(value: &str) -> bool {
    value.len() == 11
        && value.bytes().all(|b| b.is_ascii_digit())
        && crate::util::validar_cpf_dfe(value)
}

fn valid_nsu(value: &str) -> bool {
    value.len() == 15 && value.bytes().all(|b| b.is_ascii_digit())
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

const CCE_USAGE_CONDITIONS: &str = "A Carta de Correcao e disciplinada pelo paragrafo 1o-A do art. 7o do Convenio S/N, de 15 de dezembro de 1970 e pode ser utilizada para regularizacao de erro ocorrido na emissao de documento fiscal, desde que o erro nao esteja relacionado com: I - as variaveis que determinam o valor do imposto tais como: base de calculo, aliquota, diferenca de preco, quantidade, valor da operacao ou da prestacao; II - a correcao de dados cadastrais que implique mudanca do remetente ou do destinatario; III - a data de emissao ou de saida.";

fn build_event_batch_xml(
    environment: SefazEnvironment,
    batch_id: &str,
    event_id: &str,
    c_orgao: &str,
    author: &NfeEventAuthor,
    access_key: &str,
    occurred_at: &str,
    tp_evento: &str,
    sequence: u8,
    det_evento_xml: &str,
) -> Result<String, NfeError> {
    if !valid_numeric_identifier(batch_id, 15) {
        return Err(NfeError::InvalidSefazRequest);
    }
    let author_xml = author.to_xml_element()?;
    Ok(format!(
        "<envEvento xmlns=\"{NFE_NAMESPACE}\" versao=\"1.00\"><idLote>{}</idLote><evento versao=\"1.00\"><infEvento Id=\"{}\"><cOrgao>{}</cOrgao><tpAmb>{}</tpAmb>{}<chNFe>{}</chNFe><dhEvento>{}</dhEvento><tpEvento>{}</tpEvento><nSeqEvento>{}</nSeqEvento><verEvento>1.00</verEvento>{}</infEvento></evento></envEvento>",
        batch_id,
        event_id,
        c_orgao,
        environment.tp_amb(),
        author_xml,
        access_key,
        xml_escape(occurred_at),
        tp_evento,
        sequence,
        det_evento_xml,
    ))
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
        let author = NfeEventAuthor::Cnpj(self.issuer_cnpj.clone());
        let det_evento = format!(
            "<detEvento versao=\"1.00\"><descEvento>Cancelamento</descEvento><nProt>{}</nProt><xJust>{}</xJust></detEvento>",
            self.authorization_protocol,
            xml_escape(&self.justification),
        );
        build_event_batch_xml(
            environment,
            batch_id,
            &self.event_id(),
            &self.c_uf,
            &author,
            &self.access_key,
            &self.occurred_at,
            "110111",
            1,
            &det_evento,
        )
    }

    fn validate(&self) -> Result<(), NfeError> {
        let author = NfeEventAuthor::Cnpj(self.issuer_cnpj.clone());
        if !valid_state_code(&self.c_uf)
            || author.validate().is_err()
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

impl NfeCorrectionLetter {
    pub fn event_id(&self) -> String {
        format!("ID110110{}{:02}", self.access_key, self.sequence)
    }

    pub fn to_xml(
        &self,
        environment: SefazEnvironment,
        batch_id: &str,
    ) -> Result<String, NfeError> {
        self.validate()?;
        let det_evento = format!(
            "<detEvento versao=\"1.00\"><descEvento>Carta de Correcao</descEvento><xCorrecao>{}</xCorrecao><xCondUso>{CCE_USAGE_CONDITIONS}</xCondUso></detEvento>",
            xml_escape(&self.correction),
        );
        build_event_batch_xml(
            environment,
            batch_id,
            &self.event_id(),
            &self.c_uf,
            &self.author,
            &self.access_key,
            &self.occurred_at,
            "110110",
            self.sequence,
            &det_evento,
        )
    }

    fn validate(&self) -> Result<(), NfeError> {
        if !valid_state_code(&self.c_uf)
            || !valid_nfe_model55_key(&self.access_key)
            || self.access_key.get(0..2) != Some(self.c_uf.as_str())
            || !valid_issuer_author_for_key(&self.author, &self.access_key)
            || !(1..=20).contains(&self.sequence)
            || !valid_event_datetime(&self.occurred_at)
            || !valid_tstring(&self.correction, 15, 1000)
        {
            return Err(NfeError::InvalidSefazRequest);
        }
        Ok(())
    }
}

impl NfeRecipientManifestation {
    pub fn event_id(&self) -> String {
        format!(
            "ID{}{}{:02}",
            self.kind.code(),
            self.access_key,
            self.sequence
        )
    }

    pub fn to_xml(
        &self,
        environment: SefazEnvironment,
        batch_id: &str,
    ) -> Result<String, NfeError> {
        self.validate()?;
        let x_just_xml = self
            .justification
            .as_deref()
            .map(|text| format!("<xJust>{}</xJust>", xml_escape(text)))
            .unwrap_or_default();
        let det_evento = format!(
            "<detEvento versao=\"1.00\"><descEvento>{}</descEvento>{}</detEvento>",
            self.kind.description(),
            x_just_xml,
        );
        build_event_batch_xml(
            environment,
            batch_id,
            &self.event_id(),
            "91",
            &self.author,
            &self.access_key,
            &self.occurred_at,
            self.kind.code(),
            self.sequence,
            &det_evento,
        )
    }

    fn validate(&self) -> Result<(), NfeError> {
        self.author.validate()?;
        if !valid_nfe_model55_key(&self.access_key)
            || !(1..=2).contains(&self.sequence)
            || !valid_event_datetime(&self.occurred_at)
        {
            return Err(NfeError::InvalidSefazRequest);
        }
        let valid_justification_for_kind = match (self.kind, self.justification.as_deref()) {
            (NfeManifestationKind::Confirmation | NfeManifestationKind::Awareness, None) => true,
            (NfeManifestationKind::Confirmation | NfeManifestationKind::Awareness, Some(_)) => {
                false
            }
            (NfeManifestationKind::UnknownOperation, None) => true,
            (NfeManifestationKind::UnknownOperation, Some(text)) => valid_justification(text),
            (NfeManifestationKind::OperationNotPerformed, Some(text)) => valid_justification(text),
            (NfeManifestationKind::OperationNotPerformed, None) => false,
        };
        if !valid_justification_for_kind {
            return Err(NfeError::InvalidSefazRequest);
        }
        Ok(())
    }
}

fn valid_nfe_model55_key(access_key: &str) -> bool {
    crate::util::validar_chave(access_key) && access_key.get(20..22) == Some("55")
}

fn valid_issuer_author_for_key(author: &NfeEventAuthor, access_key: &str) -> bool {
    if author.validate().is_err() {
        return false;
    }
    let series = crate::util::extrair_serie_chave_acesso(access_key);
    let is_cpf_series = (910..=969).contains(&series);
    match author {
        NfeEventAuthor::Cnpj(cnpj) => !is_cpf_series && access_key.get(6..14) == cnpj.get(0..8),
        NfeEventAuthor::Cpf(cpf) => {
            is_cpf_series
                && access_key.get(6..9) == Some("000")
                && access_key.get(9..20) == Some(cpf.as_str())
        }
    }
}

fn valid_organ_code(code: &str) -> bool {
    valid_state_code(code) || matches!(code, "90" | "91" | "92")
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
    valid_datetime_utc_with_neg_offset(value, 11)
}

fn valid_ret_event_datetime(value: &str) -> bool {
    valid_datetime_utc_with_neg_offset(value, 12)
}

fn valid_datetime_utc_with_neg_offset(value: &str, max_negative_offset: u8) -> bool {
    let bytes = value.as_bytes();
    if !value.is_ascii()
        || bytes.len() != 25
        || bytes.get(10) != Some(&b'T')
        || bytes.get(13) != Some(&b':')
        || bytes.get(16) != Some(&b':')
    {
        return false;
    }
    if !valid_calendar_date(&value[..10], 2000..=2099)
        || ![11..13, 14..16, 17..19, 20..22]
            .into_iter()
            .all(|range| bytes[range].iter().all(u8::is_ascii_digit))
    {
        return false;
    }
    let (Some(hour), Some(minute), Some(second)) = (
        value[11..13].parse::<u32>().ok(),
        value[14..16].parse::<u32>().ok(),
        value[17..19].parse::<u32>().ok(),
    ) else {
        return false;
    };
    let Some(offset_hours) = value[20..22].parse::<u8>().ok() else {
        return false;
    };
    // TDateTimeUTC uses whole-hour offsets; dhRegEvento in leiauteEvento permits -12:00..=+12:00.
    hour <= 23
        && minute <= 59
        && second <= 59
        && &value[22..] == ":00"
        && match bytes[19] {
            b'+' => offset_hours <= 12,
            b'-' => offset_hours <= max_negative_offset,
            _ => false,
        }
}

fn valid_calendar_date(value: &str, year_range: core::ops::RangeInclusive<u32>) -> bool {
    let bytes = value.as_bytes();
    if !value.is_ascii()
        || bytes.len() != 10
        || bytes.get(4) != Some(&b'-')
        || bytes.get(7) != Some(&b'-')
        || ![0..4, 5..7, 8..10]
            .into_iter()
            .all(|range| bytes[range].iter().all(u8::is_ascii_digit))
    {
        return false;
    }
    let (Some(year), Some(month), Some(day)) = (
        value[0..4].parse::<u32>().ok(),
        value[5..7].parse::<u32>().ok(),
        value[8..10].parse::<u32>().ok(),
    ) else {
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
    year_range.contains(&year) && (1..=days_in_month).contains(&day)
}

fn valid_xsd_date(value: &str) -> bool {
    valid_calendar_date(value, 1800..=2099)
}

fn valid_xsd_datetime(value: &str) -> bool {
    if !value.is_ascii() || value.len() < 19 {
        return false;
    }
    let bytes = value.as_bytes();
    if bytes.get(10) != Some(&b'T')
        || bytes.get(13) != Some(&b':')
        || bytes.get(16) != Some(&b':')
        || !valid_calendar_date(&value[..10], 1900..=2099)
        || ![11..13, 14..16, 17..19]
            .into_iter()
            .all(|range| bytes[range].iter().all(u8::is_ascii_digit))
    {
        return false;
    }
    let (Some(hour), Some(minute), Some(second)) = (
        value[11..13].parse::<u32>().ok(),
        value[14..16].parse::<u32>().ok(),
        value[17..19].parse::<u32>().ok(),
    ) else {
        return false;
    };
    if hour > 23 || minute > 59 || second > 59 {
        return false;
    }
    let mut rest = &value[19..];
    if let Some(after_dot) = rest.strip_prefix('.') {
        let frac_len = after_dot.bytes().take_while(|b| b.is_ascii_digit()).count();
        if frac_len == 0 {
            return false;
        }
        rest = &after_dot[frac_len..];
    }
    if rest.is_empty() || rest == "Z" {
        return true;
    }
    let rb = rest.as_bytes();
    rb.len() == 6
        && matches!(rb[0], b'+' | b'-')
        && rb[3] == b':'
        && rb[1..3].iter().all(u8::is_ascii_digit)
        && rb[4..6].iter().all(u8::is_ascii_digit)
        && match (rest[1..3].parse::<u32>(), rest[4..6].parse::<u32>()) {
            (Ok(tz_h), Ok(tz_m)) => tz_h < 14 && tz_m <= 59 || (tz_h == 14 && tz_m == 0),
            _ => false,
        }
}

fn valid_uf_sigla(code: &str) -> bool {
    matches!(
        code,
        "AC" | "AL"
            | "AM"
            | "AP"
            | "BA"
            | "CE"
            | "DF"
            | "ES"
            | "GO"
            | "MA"
            | "MG"
            | "MS"
            | "MT"
            | "PA"
            | "PB"
            | "PE"
            | "PI"
            | "PR"
            | "RJ"
            | "RN"
            | "RO"
            | "RR"
            | "RS"
            | "SC"
            | "SE"
            | "SP"
            | "TO"
    )
}

fn valid_uf_sigla_cons(code: &str) -> bool {
    code == "SU" || valid_uf_sigla(code)
}

fn valid_t_ie(value: &str) -> bool {
    value == "ISENTO"
        || ((2..=14).contains(&value.len()) && value.bytes().all(|b| b.is_ascii_digit()))
}

fn valid_t_cnpj_var(value: &str) -> bool {
    value.len() == 14
        && value.as_bytes()[..12]
            .iter()
            .all(|b| b.is_ascii_digit() || b.is_ascii_uppercase())
        && value.as_bytes()[12..].iter().all(u8::is_ascii_digit)
}

fn valid_t_cpf_var(value: &str) -> bool {
    (3..=11).contains(&value.len()) && value.bytes().all(|b| b.is_ascii_digit())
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

    /// Interpreta e valida integralmente o retorno `retConsCad` v2.00 ou SOAP Fault.
    pub fn parse_registration_query(&self) -> Result<NfeRegistrationResult, NfeError> {
        parse_registration_query_response(self)
    }

    /// Interpreta e valida integralmente o retorno `retDistDFeInt` v1.01,
    /// descompactando cada `docZip` em XML UTF-8, ou SOAP Fault.
    pub fn parse_dist_dfe(&self) -> Result<NfeDistDfeResult, NfeError> {
        parse_dist_dfe_response(self)
    }

    /// Interpreta e valida integralmente o retorno `retEnvEvento` v1.00
    /// (`NFeRecepcaoEvento4`) ou SOAP Fault.
    pub fn parse_event_reception(&self) -> Result<NfeEventBatchResult, NfeError> {
        parse_event_reception_response(self)
    }

    /// Interpreta e valida o retorno de autorização (`retEnviNFe` v4.00) ou SOAP Fault.
    pub fn parse_authorization(&self) -> Result<NfeAuthorizationResult, NfeError> {
        parse_authorization_response(self)
    }

    /// Interpreta e valida o retorno da consulta de recibo (`retConsReciNFe` v4.00)
    /// ou SOAP Fault, incluindo até 50 protocolos `protNFe`.
    pub fn parse_authorization_return(&self) -> Result<NfeAuthorizationReturnResult, NfeError> {
        parse_authorization_return_response(self)
    }

    /// Interpreta e valida o retorno da consulta de situação (`retConsSitNFe` v4.00)
    /// ou SOAP Fault, incluindo protocolo, cancelamento legado e eventos vinculados.
    pub fn parse_protocol_query(&self) -> Result<NfeProtocolQueryResult, NfeError> {
        parse_protocol_query_response(self)
    }

    /// Interpreta e valida o retorno de inutilização (`retInutNFe` v4.00) ou SOAP Fault.
    pub fn parse_inutilization(&self) -> Result<NfeInutilizationResult, NfeError> {
        parse_inutilization_response(self)
    }
}

/// Resultado individual (`retEvento/infEvento`) em `retEnvEvento` v1.00.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NfeEventItemResult {
    pub version: String,
    pub event_id: Option<String>,
    pub tp_amb: String,
    pub ver_aplic: String,
    pub c_orgao: String,
    pub c_stat: String,
    pub x_motivo: String,
    pub access_key: Option<String>,
    pub tp_evento: Option<String>,
    pub x_evento: Option<String>,
    pub sequence: Option<u8>,
    pub c_orgao_autor: Option<String>,
    pub dest_cnpj: Option<String>,
    pub dest_cpf: Option<String>,
    pub email_dest: Option<String>,
    pub registered_at: String,
    pub protocol: Option<String>,
    pub signed: bool,
}

impl NfeEventItemResult {
    /// Indica se o evento foi registrado (`cStat == "135"` ou `"136"`).
    pub fn is_registered(&self) -> bool {
        matches!(self.c_stat.as_str(), "135" | "136")
    }
}

/// Resultado tipado e validado de `NFeRecepcaoEvento4` (`retEnvEvento` v1.00)
/// ou SOAP Fault.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NfeEventBatchResult {
    pub environment: SefazEnvironment,
    pub http_status: u16,
    pub version: Option<String>,
    pub batch_id: Option<String>,
    pub tp_amb: Option<String>,
    pub ver_aplic: Option<String>,
    pub c_orgao: Option<String>,
    pub c_stat: Option<String>,
    pub x_motivo: Option<String>,
    pub items: Vec<NfeEventItemResult>,
    pub soap_fault: Option<SefazSoapFault>,
}

impl NfeEventBatchResult {
    /// Indica se o lote de eventos foi processado (`cStat == "128"`, sem SOAP Fault).
    pub fn is_batch_processed(&self) -> bool {
        self.soap_fault.is_none() && self.c_stat.as_deref() == Some("128")
    }

    pub fn first_item(&self) -> Option<&NfeEventItemResult> {
        self.items.first()
    }
}

/// Conteúdo XML tipado extraído de `docZip` (`retDistDFeInt/loteDistDFeInt`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NfeDistDfePayload {
    InvoiceSummary(NfeDistDfeSummary),
    EventSummary(NfeDistDfeEventSummary),
    ProcessedEvent(NfeDistDfeProcessedEvent),
    ProcessedInvoice(NfeDistDfeProcessedInvoice),
}

/// Resumo de NF-e distribuído em `docZip` (`resNFe_v1.01.xsd`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NfeDistDfeSummary {
    pub version: String,
    pub access_key: String,
    pub issuer: NfeDistDfeActor,
    pub issuer_name: String,
    pub ie: String,
    pub issued_at: String,
    pub operation_type: String,
    pub total_value: String,
    pub digest_value: Option<String>,
    pub received_at: String,
    pub protocol: String,
    pub status_code: String,
}

/// Resumo de evento distribuído em `docZip` (`resEvento_v1.01.xsd`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NfeDistDfeEventSummary {
    pub version: String,
    pub c_orgao: String,
    pub author: NfeDistDfeActor,
    pub access_key: String,
    pub occurred_at: String,
    pub tp_evento: String,
    pub sequence: u8,
    pub event_description: String,
    pub received_at: String,
    pub protocol: String,
}

/// Evento processado distribuído em `docZip` (`procEventoNFe_v1.00.xsd`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NfeDistDfeProcessedEvent {
    pub version: String,
    pub event_id: String,
    pub c_orgao: String,
    pub tp_amb: String,
    pub author: NfeDistDfeActor,
    pub access_key: String,
    pub occurred_at: String,
    pub tp_evento: String,
    pub sequence: u8,
    pub event_version: String,
    pub event_detail_desc: Option<String>,
    pub signed: bool,
    pub result: NfeEventItemResult,
}

/// NF-e processada distribuída em `docZip` (`procNFe_v4.00.xsd`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NfeDistDfeProcessedInvoice {
    pub version: String,
    pub access_key: String,
    pub tp_amb: String,
    pub model: String,
    pub series: String,
    pub number: String,
    pub issued_at: String,
    pub issuer: NfeDistDfeActor,
    pub issuer_name: String,
    pub total_value: String,
    pub ver_aplic: String,
    pub received_at: String,
    pub protocol: Option<String>,
    pub digest_value: Option<String>,
    pub c_stat: String,
    pub x_motivo: String,
    pub signed: bool,
}

/// Documento compactado (`docZip`) devolvido em `retDistDFeInt/loteDistDFeInt`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NfeDistDfeDocument {
    pub nsu: Option<String>,
    pub schema: String,
    pub xml: String,
}

impl NfeDistDfeDocument {
    /// Interpreta e valida o XML descompactado de acordo com `self.schema`.
    /// Suporta `resNFe_v1.01.xsd`, `resEvento_v1.01.xsd`, `procEventoNFe_v1.00.xsd`
    /// e `procNFe_v4.00.xsd`; esquemas ou estruturas desconhecidos falham explicitamente.
    pub fn parse_payload(&self) -> Result<NfeDistDfePayload, NfeError> {
        parse_dist_dfe_document_payload(self)
    }
}

/// Resultado tipado e validado de `NFeDistribuicaoDFe` (`retDistDFeInt` v1.01)
/// ou SOAP Fault.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NfeDistDfeResult {
    pub environment: SefazEnvironment,
    pub http_status: u16,
    pub version: Option<String>,
    pub tp_amb: Option<String>,
    pub ver_aplic: Option<String>,
    pub c_stat: Option<String>,
    pub x_motivo: Option<String>,
    pub dh_resp: Option<String>,
    pub ult_nsu: Option<String>,
    pub max_nsu: Option<String>,
    pub documents: Vec<NfeDistDfeDocument>,
    pub soap_fault: Option<SefazSoapFault>,
}

impl NfeDistDfeResult {
    /// Indica se houve documentos localizados e retornados (`cStat == "138"`, sem SOAP Fault).
    pub fn has_documents(&self) -> bool {
        self.soap_fault.is_none() && self.c_stat.as_deref() == Some("138")
    }

    /// Indica consulta processada sem novos documentos (`cStat == "137"`, sem SOAP Fault).
    pub fn is_empty_result(&self) -> bool {
        self.soap_fault.is_none() && self.c_stat.as_deref() == Some("137")
    }

    /// Interpreta e valida todos os documentos `docZip` retornados, verificando
    /// correspondência de ambiente quando o documento informa `tpAmb`.
    pub fn parse_payloads(&self) -> Result<Vec<NfeDistDfePayload>, NfeError> {
        let mut parsed = Vec::with_capacity(self.documents.len());
        for document in &self.documents {
            let payload = document.parse_payload()?;
            let doc_tp_amb = match &payload {
                NfeDistDfePayload::ProcessedEvent(event) => Some(event.tp_amb.as_str()),
                NfeDistDfePayload::ProcessedInvoice(invoice) => Some(invoice.tp_amb.as_str()),
                NfeDistDfePayload::InvoiceSummary(_) | NfeDistDfePayload::EventSummary(_) => None,
            };
            if doc_tp_amb.is_some_and(|amb| amb != self.environment.tp_amb()) {
                return Err(NfeError::SefazEnvironmentMismatch);
            }
            parsed.push(payload);
        }
        Ok(parsed)
    }
}

/// Endereço opcional retornado em `retConsCad/infCons/infCad/ender`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NfeRegistrationAddress {
    pub x_lgr: Option<String>,
    pub nro: Option<String>,
    pub x_cpl: Option<String>,
    pub x_bairro: Option<String>,
    pub c_mun: Option<String>,
    pub x_mun: Option<String>,
    pub cep: Option<String>,
}

/// Ocorrência cadastral retornada em `retConsCad/infCons/infCad`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NfeRegistrationRecord {
    pub ie: String,
    pub cnpj: Option<String>,
    pub cpf: Option<String>,
    pub uf: String,
    pub c_sit: u8,
    pub ind_cred_nfe: u8,
    pub ind_cred_cte: u8,
    pub x_nome: String,
    pub x_fant: Option<String>,
    pub x_reg_apur: Option<String>,
    pub cnae: Option<String>,
    pub d_ini_ativ: Option<String>,
    pub d_ult_sit: Option<String>,
    pub d_baixa: Option<String>,
    pub ie_unica: Option<String>,
    pub ie_atual: Option<String>,
    pub ender: Option<NfeRegistrationAddress>,
}

impl NfeRegistrationRecord {
    /// Indica se a inscrição estadual consta como habilitada (`cSit == 1`).
    pub fn is_enabled(&self) -> bool {
        self.c_sit == 1
    }
}

/// Resultado tipado e validado de `CadConsultaCadastro4` (`retConsCad` v2.00)
/// ou SOAP Fault.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NfeRegistrationResult {
    pub environment: SefazEnvironment,
    pub http_status: u16,
    pub version: Option<String>,
    pub ver_aplic: Option<String>,
    pub c_stat: Option<String>,
    pub x_motivo: Option<String>,
    pub uf: Option<String>,
    pub filter: Option<NfeRegistrationFilter>,
    pub dh_cons: Option<String>,
    pub c_uf: Option<String>,
    pub records: Vec<NfeRegistrationRecord>,
    pub soap_fault: Option<SefazSoapFault>,
}

impl NfeRegistrationResult {
    /// Indica se a consulta retornou ocorrências (`cStat == "111"` ou `"112"`, sem SOAP Fault).
    pub fn has_matches(&self) -> bool {
        self.soap_fault.is_none() && matches!(self.c_stat.as_deref(), Some("111" | "112"))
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

/// Mensagem complementar da SEFAZ (`cMsg` / `xMsg`) em protocolos e retornos de lote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NfeProtocolMessage {
    pub code: String,
    pub text: String,
}

/// Protocolo completo de processamento individual da NF-e (`protNFe` v4.00).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NfeProtocolResult {
    pub version: String,
    pub inf_id: Option<String>,
    pub tp_amb: String,
    pub ver_aplic: String,
    pub access_key: String,
    pub received_at: String,
    pub protocol: Option<String>,
    pub digest_value: Option<String>,
    pub c_stat: String,
    pub x_motivo: String,
    pub messages: Vec<NfeProtocolMessage>,
    pub signed: bool,
}

impl NfeProtocolResult {
    /// Indica autorização de uso (`cStat == "100"` ou `"150"`).
    pub fn is_authorized(&self) -> bool {
        matches!(self.c_stat.as_str(), "100" | "150")
    }

    /// Indica denegação de uso (`cStat == "110"`, `"205"`, `"301"`, `"302"` ou `"303"`).
    pub fn is_denied(&self) -> bool {
        matches!(self.c_stat.as_str(), "110" | "205" | "301" | "302" | "303")
    }
}

/// Dados do recibo de lote assíncrono retornado em `retEnviNFe/infRec`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NfeBatchReceipt {
    pub receipt_number: String,
    pub average_time_seconds: String,
}

/// Resultado tipado e validado de `NFeAutorizacao4` (`retEnviNFe` v4.00) ou SOAP Fault.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NfeAuthorizationResult {
    pub environment: SefazEnvironment,
    pub http_status: u16,
    pub version: Option<String>,
    pub tp_amb: Option<String>,
    pub ver_aplic: Option<String>,
    pub c_stat: Option<String>,
    pub x_motivo: Option<String>,
    pub c_uf: Option<String>,
    pub received_at: Option<String>,
    pub receipt: Option<NfeBatchReceipt>,
    pub protocol: Option<NfeProtocolResult>,
    pub soap_fault: Option<SefazSoapFault>,
}

impl NfeAuthorizationResult {
    /// Indica recebimento assíncrono do lote com recibo (`cStat == "103"` e `infRec`).
    pub fn is_batch_received(&self) -> bool {
        self.soap_fault.is_none() && self.c_stat.as_deref() == Some("103") && self.receipt.is_some()
    }

    /// Indica processamento síncrono concluído (`cStat == "104"`).
    pub fn is_batch_processed(&self) -> bool {
        self.soap_fault.is_none() && self.c_stat.as_deref() == Some("104")
    }

    /// Indica autorização síncrona efetivada (`cStat == "104"` com protocolo autorizado).
    pub fn is_authorized(&self) -> bool {
        self.is_batch_processed()
            && self
                .protocol
                .as_ref()
                .is_some_and(NfeProtocolResult::is_authorized)
    }
}

/// Resultado tipado e validado de `NFeRetAutorizacao4` (`retConsReciNFe` v4.00) ou SOAP Fault.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NfeAuthorizationReturnResult {
    pub environment: SefazEnvironment,
    pub http_status: u16,
    pub version: Option<String>,
    pub tp_amb: Option<String>,
    pub ver_aplic: Option<String>,
    pub receipt_number: Option<String>,
    pub c_stat: Option<String>,
    pub x_motivo: Option<String>,
    pub c_uf: Option<String>,
    pub received_at: Option<String>,
    pub batch_message: Option<NfeProtocolMessage>,
    pub protocols: Vec<NfeProtocolResult>,
    pub soap_fault: Option<SefazSoapFault>,
}

impl NfeAuthorizationReturnResult {
    /// Indica lote processado (`cStat == "104"`).
    pub fn is_batch_processed(&self) -> bool {
        self.soap_fault.is_none() && self.c_stat.as_deref() == Some("104")
    }

    /// Indica lote ainda em processamento na SEFAZ (`cStat == "105"`).
    pub fn is_in_processing(&self) -> bool {
        self.soap_fault.is_none() && self.c_stat.as_deref() == Some("105")
    }
}

/// Retorno legado opcional de cancelamento embutido em `retConsSitNFe/retCancNFe`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NfeLegacyCancellationResult {
    pub version: String,
    pub inf_id: Option<String>,
    pub tp_amb: String,
    pub ver_aplic: String,
    pub c_stat: String,
    pub x_motivo: String,
    pub c_uf: String,
    pub access_key: Option<String>,
    pub received_at: Option<String>,
    pub protocol: Option<String>,
    pub signed: bool,
}

/// Resultado tipado e validado de `NFeConsultaProtocolo4` (`retConsSitNFe` v4.00) ou SOAP Fault.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NfeProtocolQueryResult {
    pub environment: SefazEnvironment,
    pub http_status: u16,
    pub version: Option<String>,
    pub tp_amb: Option<String>,
    pub ver_aplic: Option<String>,
    pub c_stat: Option<String>,
    pub x_motivo: Option<String>,
    pub c_uf: Option<String>,
    pub received_at: Option<String>,
    pub access_key: Option<String>,
    pub protocol: Option<NfeProtocolResult>,
    pub legacy_cancellation: Option<NfeLegacyCancellationResult>,
    pub events: Vec<NfeDistDfeProcessedEvent>,
    pub soap_fault: Option<SefazSoapFault>,
}

impl NfeProtocolQueryResult {
    /// Indica autorização da NF-e consultada (`cStat == "100"` ou `"150"`).
    pub fn is_authorized(&self) -> bool {
        self.soap_fault.is_none() && matches!(self.c_stat.as_deref(), Some("100" | "150"))
    }

    /// Indica NF-e cancelada ou denegada conforme código da situação.
    pub fn is_cancelled(&self) -> bool {
        self.soap_fault.is_none() && self.c_stat.as_deref() == Some("101")
    }
}

/// Resultado tipado e validado de `NFeInutilizacao4` (`retInutNFe` v4.00) ou SOAP Fault.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NfeInutilizationResult {
    pub environment: SefazEnvironment,
    pub http_status: u16,
    pub version: Option<String>,
    pub inf_id: Option<String>,
    pub tp_amb: Option<String>,
    pub ver_aplic: Option<String>,
    pub c_stat: Option<String>,
    pub x_motivo: Option<String>,
    pub c_uf: Option<String>,
    pub year: Option<String>,
    pub issuer_cnpj: Option<String>,
    pub model: Option<String>,
    pub series: Option<String>,
    pub start_number: Option<String>,
    pub end_number: Option<String>,
    pub received_at: Option<String>,
    pub protocol: Option<String>,
    pub signed: bool,
    pub soap_fault: Option<SefazSoapFault>,
}

impl NfeInutilizationResult {
    /// Indica inutilização homologada (`cStat == "102"`, sem SOAP Fault).
    pub fn is_authorized(&self) -> bool {
        self.soap_fault.is_none() && self.c_stat.as_deref() == Some("102")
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
                && service.is_result_wrapper(n.tag_name().name())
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

fn read_ordered_children<'a, const N: usize>(
    node: ua_cryptography_xml_c14n::roxmltree::Node<'a, '_>,
    expected_fields: [&str; N],
) -> Result<[Option<String>; N], NfeError> {
    let mut values: [Option<String>; N] = [const { None }; N];
    let mut last_idx: Option<usize> = None;
    for child in node.children().filter(|n| n.is_element()) {
        if child.tag_name().namespace() != Some(NFE_NAMESPACE) {
            return Err(NfeError::InvalidSefazResponse);
        }
        let idx = expected_fields
            .iter()
            .position(|name| *name == child.tag_name().name())
            .ok_or(NfeError::InvalidSefazResponse)?;
        if last_idx.is_some_and(|prev| idx <= prev) {
            return Err(NfeError::InvalidSefazResponse);
        }
        last_idx = Some(idx);
        values[idx] = Some(child.text().unwrap_or("").to_owned());
    }
    Ok(values)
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

            let [tp_amb, ver_aplic, c_stat, x_motivo, c_uf, dh_recbto, t_med_raw, dh_retorno, x_obs] =
                read_ordered_children(root, EXPECTED_FIELDS)?;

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

fn parse_registration_query_response(
    response: &SefazResponse,
) -> Result<NfeRegistrationResult, NfeError> {
    parse_soap_body(
        response,
        SefazService::RegistrationQuery,
        |fault| NfeRegistrationResult {
            environment: response.environment,
            http_status: response.status,
            version: None,
            ver_aplic: None,
            c_stat: None,
            x_motivo: None,
            uf: None,
            filter: None,
            dh_cons: None,
            c_uf: None,
            records: Vec::new(),
            soap_fault: Some(fault),
        },
        |root| {
            let version = root
                .attribute("versao")
                .filter(|v| *v == "2.00")
                .map(str::to_owned)
                .ok_or(NfeError::InvalidSefazResponse)?;

            let mut children = root.children().filter(|n| n.is_element());
            let inf_cons = children
                .next()
                .filter(|n| {
                    n.tag_name().name() == "infCons"
                        && n.tag_name().namespace() == Some(NFE_NAMESPACE)
                })
                .ok_or(NfeError::InvalidSefazResponse)?;
            if children.next().is_some() {
                return Err(NfeError::InvalidSefazResponse);
            }

            let mut values: [Option<String>; 6] = [const { None }; 6];
            let mut filter: Option<NfeRegistrationFilter> = None;
            let mut records = Vec::new();
            let mut last_idx: Option<usize> = None;

            for child in inf_cons.children().filter(|n| n.is_element()) {
                if child.tag_name().namespace() != Some(NFE_NAMESPACE) {
                    return Err(NfeError::InvalidSefazResponse);
                }
                let name = child.tag_name().name();
                if name == "infCad" {
                    if last_idx != Some(6) && last_idx != Some(7) {
                        return Err(NfeError::InvalidSefazResponse);
                    }
                    last_idx = Some(7);
                    records.push(parse_cad_record(child)?);
                    continue;
                }
                let idx = match name {
                    "verAplic" => 0,
                    "cStat" => 1,
                    "xMotivo" => 2,
                    "UF" => 3,
                    "IE" | "CNPJ" | "CPF" => 4,
                    "dhCons" => 5,
                    "cUF" => 6,
                    _ => return Err(NfeError::InvalidSefazResponse),
                };
                if last_idx.is_some_and(|prev| idx <= prev) {
                    return Err(NfeError::InvalidSefazResponse);
                }
                last_idx = Some(idx);
                let text = child.text().unwrap_or("").to_owned();
                match idx {
                    4 => {
                        filter = Some(match name {
                            "IE" => {
                                if !valid_t_ie(&text) {
                                    return Err(NfeError::InvalidSefazResponse);
                                }
                                NfeRegistrationFilter::Ie(text)
                            }
                            "CNPJ" => {
                                if !valid_t_cnpj_var(&text) {
                                    return Err(NfeError::InvalidSefazResponse);
                                }
                                NfeRegistrationFilter::Cnpj(text)
                            }
                            _ => {
                                if !valid_t_cpf_var(&text) {
                                    return Err(NfeError::InvalidSefazResponse);
                                }
                                NfeRegistrationFilter::Cpf(text)
                            }
                        });
                    }
                    5 => values[4] = Some(text),
                    6 => values[5] = Some(text),
                    _ => values[idx] = Some(text),
                }
            }

            let [ver_aplic, c_stat, x_motivo, uf, dh_cons, c_uf] = values;
            let ver_aplic = ver_aplic
                .filter(|v| valid_tstring(v, 1, 20))
                .ok_or(NfeError::InvalidSefazResponse)?;
            let c_stat = c_stat
                .filter(|v| v.len() == 3 && v.bytes().all(|b| b.is_ascii_digit()))
                .ok_or(NfeError::InvalidSefazResponse)?;
            let x_motivo = x_motivo
                .filter(|v| valid_tstring(v, 1, 255))
                .ok_or(NfeError::InvalidSefazResponse)?;
            let uf = uf
                .filter(|v| valid_uf_sigla_cons(v))
                .ok_or(NfeError::InvalidSefazResponse)?;
            let filter = filter.ok_or(NfeError::InvalidSefazResponse)?;
            let dh_cons = dh_cons
                .filter(|v| valid_xsd_datetime(v))
                .ok_or(NfeError::InvalidSefazResponse)?;
            let c_uf = c_uf
                .filter(|v| valid_state_code(v))
                .ok_or(NfeError::InvalidSefazResponse)?;

            Ok(NfeRegistrationResult {
                environment: response.environment,
                http_status: response.status,
                version: Some(version),
                ver_aplic: Some(ver_aplic),
                c_stat: Some(c_stat),
                x_motivo: Some(x_motivo),
                uf: Some(uf),
                filter: Some(filter),
                dh_cons: Some(dh_cons),
                c_uf: Some(c_uf),
                records,
                soap_fault: None,
            })
        },
    )
}

fn parse_cad_record(
    node: ua_cryptography_xml_c14n::roxmltree::Node<'_, '_>,
) -> Result<NfeRegistrationRecord, NfeError> {
    const RECORD_FIELDS: [&str; 16] = [
        "IE",
        "",
        "UF",
        "cSit",
        "indCredNFe",
        "indCredCTe",
        "xNome",
        "xFant",
        "xRegApur",
        "CNAE",
        "dIniAtiv",
        "dUltSit",
        "dBaixa",
        "IEUnica",
        "IEAtual",
        "ender",
    ];
    let mut values: [Option<String>; 15] = [const { None }; 15];
    let mut cnpj: Option<String> = None;
    let mut cpf: Option<String> = None;
    let mut ender: Option<NfeRegistrationAddress> = None;
    let mut last_idx: Option<usize> = None;

    for child in node.children().filter(|n| n.is_element()) {
        if child.tag_name().namespace() != Some(NFE_NAMESPACE) {
            return Err(NfeError::InvalidSefazResponse);
        }
        let name = child.tag_name().name();
        let idx = if name == "CNPJ" || name == "CPF" {
            1
        } else {
            RECORD_FIELDS
                .iter()
                .position(|expected| !expected.is_empty() && *expected == name)
                .ok_or(NfeError::InvalidSefazResponse)?
        };
        if last_idx.is_some_and(|prev| idx <= prev) {
            return Err(NfeError::InvalidSefazResponse);
        }
        last_idx = Some(idx);
        match idx {
            1 => {
                let text = child.text().unwrap_or("").to_owned();
                if name == "CNPJ" {
                    if !valid_t_cnpj_var(&text) {
                        return Err(NfeError::InvalidSefazResponse);
                    }
                    cnpj = Some(text);
                } else {
                    if !valid_t_cpf_var(&text) {
                        return Err(NfeError::InvalidSefazResponse);
                    }
                    cpf = Some(text);
                }
            }
            15 => ender = Some(parse_cad_ender(child)?),
            _ => values[idx] = Some(child.text().unwrap_or("").to_owned()),
        }
    }

    let ie = values[0]
        .take()
        .filter(|v| valid_t_ie(v))
        .ok_or(NfeError::InvalidSefazResponse)?;
    if cnpj.is_none() && cpf.is_none() {
        return Err(NfeError::InvalidSefazResponse);
    }
    let uf = values[2]
        .take()
        .filter(|v| valid_uf_sigla(v))
        .ok_or(NfeError::InvalidSefazResponse)?;
    let c_sit = values[3]
        .take()
        .and_then(|v| match v.as_str() {
            "0" => Some(0u8),
            "1" => Some(1u8),
            _ => None,
        })
        .ok_or(NfeError::InvalidSefazResponse)?;
    let parse_cred = |raw: Option<String>| -> Result<u8, NfeError> {
        match raw.as_deref() {
            Some("0") => Ok(0),
            Some("1") => Ok(1),
            Some("2") => Ok(2),
            Some("3") => Ok(3),
            Some("4") => Ok(4),
            _ => Err(NfeError::InvalidSefazResponse),
        }
    };
    let ind_cred_nfe = parse_cred(values[4].take())?;
    let ind_cred_cte = parse_cred(values[5].take())?;
    let x_nome = values[6]
        .take()
        .filter(|v| valid_tstring(v, 1, 60))
        .ok_or(NfeError::InvalidSefazResponse)?;
    let x_fant = values[7].take();
    if x_fant.as_deref().is_some_and(|v| !valid_tstring(v, 1, 60)) {
        return Err(NfeError::InvalidSefazResponse);
    }
    let x_reg_apur = values[8].take();
    if x_reg_apur.as_deref().is_some_and(|v| {
        let len = v.trim().chars().count();
        !(1..=60).contains(&len) || v.chars().any(char::is_control)
    }) {
        return Err(NfeError::InvalidSefazResponse);
    }
    let cnae = values[9].take();
    if cnae
        .as_deref()
        .is_some_and(|v| !(6..=7).contains(&v.len()) || !v.bytes().all(|b| b.is_ascii_digit()))
    {
        return Err(NfeError::InvalidSefazResponse);
    }
    let d_ini_ativ = values[10].take();
    if d_ini_ativ.as_deref().is_some_and(|v| !valid_xsd_date(v)) {
        return Err(NfeError::InvalidSefazResponse);
    }
    let d_ult_sit = values[11].take();
    if d_ult_sit.as_deref().is_some_and(|v| !valid_xsd_date(v)) {
        return Err(NfeError::InvalidSefazResponse);
    }
    let d_baixa = values[12].take();
    if d_baixa.as_deref().is_some_and(|v| !valid_xsd_date(v)) {
        return Err(NfeError::InvalidSefazResponse);
    }
    let ie_unica = values[13].take();
    if ie_unica.as_deref().is_some_and(|v| !valid_t_ie(v)) {
        return Err(NfeError::InvalidSefazResponse);
    }
    let ie_atual = values[14].take();
    if ie_atual.as_deref().is_some_and(|v| !valid_t_ie(v)) {
        return Err(NfeError::InvalidSefazResponse);
    }

    Ok(NfeRegistrationRecord {
        ie,
        cnpj,
        cpf,
        uf,
        c_sit,
        ind_cred_nfe,
        ind_cred_cte,
        x_nome,
        x_fant,
        x_reg_apur,
        cnae,
        d_ini_ativ,
        d_ult_sit,
        d_baixa,
        ie_unica,
        ie_atual,
        ender,
    })
}

fn parse_cad_ender(
    node: ua_cryptography_xml_c14n::roxmltree::Node<'_, '_>,
) -> Result<NfeRegistrationAddress, NfeError> {
    const ENDER_FIELDS: [&str; 7] = ["xLgr", "nro", "xCpl", "xBairro", "cMun", "xMun", "CEP"];
    let [x_lgr, nro, x_cpl, x_bairro, c_mun, x_mun, cep] =
        read_ordered_children(node, ENDER_FIELDS)?;
    if x_lgr.as_deref().is_some_and(|v| !valid_tstring(v, 1, 255))
        || nro.as_deref().is_some_and(|v| !valid_tstring(v, 1, 60))
        || x_cpl.as_deref().is_some_and(|v| !valid_tstring(v, 1, 60))
        || x_bairro
            .as_deref()
            .is_some_and(|v| !valid_tstring(v, 1, 60))
        || c_mun
            .as_deref()
            .is_some_and(|v| v.len() != 7 || !v.bytes().all(|b| b.is_ascii_digit()))
        || x_mun.as_deref().is_some_and(|v| !valid_tstring(v, 1, 60))
        || cep
            .as_deref()
            .is_some_and(|v| !(7..=8).contains(&v.len()) || !v.bytes().all(|b| b.is_ascii_digit()))
    {
        return Err(NfeError::InvalidSefazResponse);
    }
    Ok(NfeRegistrationAddress {
        x_lgr,
        nro,
        x_cpl,
        x_bairro,
        c_mun,
        x_mun,
        cep,
    })
}

fn parse_dist_dfe_response(response: &SefazResponse) -> Result<NfeDistDfeResult, NfeError> {
    parse_soap_body(
        response,
        SefazService::DfeDistribution,
        |fault| NfeDistDfeResult {
            environment: response.environment,
            http_status: response.status,
            version: None,
            tp_amb: None,
            ver_aplic: None,
            c_stat: None,
            x_motivo: None,
            dh_resp: None,
            ult_nsu: None,
            max_nsu: None,
            documents: Vec::new(),
            soap_fault: Some(fault),
        },
        |root| {
            let version = root
                .attribute("versao")
                .filter(|v| *v == "1.01")
                .map(str::to_owned)
                .ok_or(NfeError::InvalidSefazResponse)?;

            const EXPECTED_FIELDS: [&str; 8] = [
                "tpAmb",
                "verAplic",
                "cStat",
                "xMotivo",
                "dhResp",
                "ultNSU",
                "maxNSU",
                "loteDistDFeInt",
            ];
            let mut values: [Option<String>; 7] = [const { None }; 7];
            let mut documents = Vec::new();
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
                if idx == 7 {
                    for doc_node in child.children().filter(|n| n.is_element()) {
                        if doc_node.tag_name().name() != "docZip"
                            || doc_node.tag_name().namespace() != Some(NFE_NAMESPACE)
                        {
                            return Err(NfeError::InvalidSefazResponse);
                        }
                        if documents.len() >= 50 {
                            return Err(NfeError::InvalidSefazResponse);
                        }
                        documents.push(decode_doc_zip(doc_node)?);
                    }
                    if documents.is_empty() {
                        return Err(NfeError::InvalidSefazResponse);
                    }
                } else {
                    values[idx] = Some(child.text().unwrap_or("").to_owned());
                }
            }

            let [tp_amb, ver_aplic, c_stat, x_motivo, dh_resp, ult_nsu, max_nsu] = values;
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
                .filter(|v| v.len() == 3 && v.bytes().all(|b| b.is_ascii_digit()))
                .ok_or(NfeError::InvalidSefazResponse)?;
            let x_motivo = x_motivo
                .filter(|v| valid_tstring(v, 1, 255))
                .ok_or(NfeError::InvalidSefazResponse)?;
            let dh_resp = dh_resp
                .filter(|v| valid_event_datetime(v))
                .ok_or(NfeError::InvalidSefazResponse)?;
            let ult_nsu = ult_nsu
                .filter(|v| valid_nsu(v))
                .ok_or(NfeError::InvalidSefazResponse)?;
            let max_nsu = max_nsu
                .filter(|v| valid_nsu(v))
                .ok_or(NfeError::InvalidSefazResponse)?;

            Ok(NfeDistDfeResult {
                environment: response.environment,
                http_status: response.status,
                version: Some(version),
                tp_amb: Some(tp_amb),
                ver_aplic: Some(ver_aplic),
                c_stat: Some(c_stat),
                x_motivo: Some(x_motivo),
                dh_resp: Some(dh_resp),
                ult_nsu: Some(ult_nsu),
                max_nsu: Some(max_nsu),
                documents,
                soap_fault: None,
            })
        },
    )
}

fn decode_doc_zip(
    node: ua_cryptography_xml_c14n::roxmltree::Node<'_, '_>,
) -> Result<NfeDistDfeDocument, NfeError> {
    use base64::{engine::general_purpose::STANDARD, Engine as _};
    let nsu = match node.attribute("NSU") {
        Some(value) => {
            if !valid_nsu(value) {
                return Err(NfeError::InvalidSefazResponse);
            }
            Some(value.to_owned())
        }
        None => None,
    };
    let schema = node
        .attribute("schema")
        .filter(|s| !s.trim().is_empty() && !s.chars().any(char::is_control))
        .map(str::to_owned)
        .ok_or(NfeError::InvalidSefazResponse)?;
    let encoded: String = node
        .text()
        .unwrap_or("")
        .chars()
        .filter(|c| !c.is_ascii_whitespace())
        .collect();
    if encoded.is_empty() {
        return Err(NfeError::InvalidSefazResponse);
    }
    let compressed = STANDARD
        .decode(encoded)
        .map_err(|_| NfeError::InvalidSefazResponse)?;
    let decompressed = acbr_util::gunzip_with_limit(&compressed, MAX_RESPONSE_BYTES as usize)
        .map_err(|_| NfeError::InvalidSefazResponse)?;
    let xml = String::from_utf8(decompressed).map_err(|_| NfeError::InvalidSefazResponse)?;
    if ua_cryptography_xml_c14n::roxmltree::Document::parse(&xml).is_err() {
        return Err(NfeError::InvalidSefazResponse);
    }
    Ok(NfeDistDfeDocument { nsu, schema, xml })
}

fn valid_t_ch_nfe(value: &str) -> bool {
    let kb = value.as_bytes();
    kb.len() == 44
        && kb[..6].iter().all(u8::is_ascii_digit)
        && kb[6..18]
            .iter()
            .all(|b| b.is_ascii_digit() || b.is_ascii_uppercase())
        && kb[18..].iter().all(u8::is_ascii_digit)
}

fn valid_t_dec_1302(value: &str) -> bool {
    let (int_part, frac_part) = match value.split_once('.') {
        Some((int_p, frac_p)) => (int_p, Some(frac_p)),
        None => (value, None),
    };
    let int_valid = if int_part == "0" {
        true
    } else {
        (1..=13).contains(&int_part.len())
            && !int_part.starts_with('0')
            && int_part.bytes().all(|b| b.is_ascii_digit())
    };
    if !int_valid {
        return false;
    }
    match frac_part {
        Some(frac) => frac.len() == 2 && frac.bytes().all(|b| b.is_ascii_digit()),
        None => int_part != "0",
    }
}

fn valid_dig_val(value: &str) -> bool {
    use base64::{engine::general_purpose::STANDARD, Engine as _};
    !value.is_empty() && !value.chars().any(char::is_whitespace) && STANDARD.decode(value).is_ok()
}

fn parse_dist_actor(name: &str, text: &str) -> Result<NfeDistDfeActor, NfeError> {
    match name {
        "CNPJ" if valid_t_cnpj_var(text) => Ok(NfeDistDfeActor::Cnpj(text.to_owned())),
        "CPF" if text.len() == 11 && text.bytes().all(|b| b.is_ascii_digit()) => {
            Ok(NfeDistDfeActor::Cpf(text.to_owned()))
        }
        _ => Err(NfeError::InvalidSefazResponse),
    }
}

fn parse_event_sequence(raw: &str) -> Result<u8, NfeError> {
    let parsed = raw
        .parse::<u8>()
        .map_err(|_| NfeError::InvalidSefazResponse)?;
    if !(1..=99).contains(&parsed) || raw.starts_with('0') {
        return Err(NfeError::InvalidSefazResponse);
    }
    Ok(parsed)
}

fn parse_dist_dfe_document_payload(
    document: &NfeDistDfeDocument,
) -> Result<NfeDistDfePayload, NfeError> {
    use ua_cryptography_xml_c14n::roxmltree::Document;
    let doc = Document::parse(&document.xml).map_err(|_| NfeError::InvalidSefazResponse)?;
    let root = doc.root_element();
    if root.tag_name().namespace() != Some(NFE_NAMESPACE) {
        return Err(NfeError::InvalidSefazResponse);
    }
    match (document.schema.as_str(), root.tag_name().name()) {
        ("resNFe_v1.01.xsd", "resNFe") => {
            parse_res_nfe(root).map(NfeDistDfePayload::InvoiceSummary)
        }
        ("resEvento_v1.01.xsd", "resEvento") => {
            parse_res_evento(root).map(NfeDistDfePayload::EventSummary)
        }
        ("procEventoNFe_v1.00.xsd", "procEventoNFe") => {
            parse_proc_evento(root).map(NfeDistDfePayload::ProcessedEvent)
        }
        ("procNFe_v4.00.xsd", "nfeProc") => {
            parse_proc_nfe(root).map(NfeDistDfePayload::ProcessedInvoice)
        }
        _ => Err(NfeError::InvalidSefazResponse),
    }
}

fn parse_res_nfe(
    root: ua_cryptography_xml_c14n::roxmltree::Node<'_, '_>,
) -> Result<NfeDistDfeSummary, NfeError> {
    let version = root
        .attribute("versao")
        .filter(|v| *v == "1.01")
        .map(str::to_owned)
        .ok_or(NfeError::InvalidSefazResponse)?;

    const FIELDS: [&str; 11] = [
        "chNFe",
        "__ACTOR__",
        "xNome",
        "IE",
        "dhEmi",
        "tpNF",
        "vNF",
        "digVal",
        "dhRecbto",
        "nProt",
        "cSitNFe",
    ];
    let mut values: [Option<String>; 11] = [const { None }; 11];
    let mut issuer: Option<NfeDistDfeActor> = None;
    let mut last_idx: Option<usize> = None;

    for child in root.children().filter(|n| n.is_element()) {
        if child.tag_name().namespace() != Some(NFE_NAMESPACE) {
            return Err(NfeError::InvalidSefazResponse);
        }
        let name = child.tag_name().name();
        let idx = match name {
            "CNPJ" | "CPF" => 1,
            _ => FIELDS
                .iter()
                .position(|field| *field == name)
                .ok_or(NfeError::InvalidSefazResponse)?,
        };
        if last_idx.is_some_and(|prev| idx <= prev) {
            return Err(NfeError::InvalidSefazResponse);
        }
        last_idx = Some(idx);
        let text = child.text().unwrap_or("");
        if idx == 1 {
            issuer = Some(parse_dist_actor(name, text)?);
        } else {
            values[idx] = Some(text.to_owned());
        }
    }

    let access_key = values[0]
        .take()
        .filter(|v| valid_t_ch_nfe(v))
        .ok_or(NfeError::InvalidSefazResponse)?;
    let issuer = issuer.ok_or(NfeError::InvalidSefazResponse)?;
    let issuer_name = values[2]
        .take()
        .filter(|v| valid_tstring(v, 2, 60))
        .ok_or(NfeError::InvalidSefazResponse)?;
    let ie = values[3]
        .take()
        .filter(|v| valid_t_ie(v))
        .ok_or(NfeError::InvalidSefazResponse)?;
    let issued_at = values[4]
        .take()
        .filter(|v| valid_event_datetime(v))
        .ok_or(NfeError::InvalidSefazResponse)?;
    let operation_type = values[5]
        .take()
        .filter(|v| matches!(v.as_str(), "0" | "1"))
        .ok_or(NfeError::InvalidSefazResponse)?;
    let total_value = values[6]
        .take()
        .filter(|v| valid_t_dec_1302(v))
        .ok_or(NfeError::InvalidSefazResponse)?;
    let digest_value = values[7].take();
    if digest_value.as_deref().is_some_and(|v| !valid_dig_val(v)) {
        return Err(NfeError::InvalidSefazResponse);
    }
    let received_at = values[8]
        .take()
        .filter(|v| valid_event_datetime(v))
        .ok_or(NfeError::InvalidSefazResponse)?;
    let protocol = values[9]
        .take()
        .filter(|v| v.len() == 15 && v.bytes().all(|b| b.is_ascii_digit()))
        .ok_or(NfeError::InvalidSefazResponse)?;
    let status_code = values[10]
        .take()
        .filter(|v| matches!(v.as_str(), "1" | "2" | "3"))
        .ok_or(NfeError::InvalidSefazResponse)?;

    Ok(NfeDistDfeSummary {
        version,
        access_key,
        issuer,
        issuer_name,
        ie,
        issued_at,
        operation_type,
        total_value,
        digest_value,
        received_at,
        protocol,
        status_code,
    })
}

fn parse_res_evento(
    root: ua_cryptography_xml_c14n::roxmltree::Node<'_, '_>,
) -> Result<NfeDistDfeEventSummary, NfeError> {
    let version = root
        .attribute("versao")
        .filter(|v| *v == "1.01")
        .map(str::to_owned)
        .ok_or(NfeError::InvalidSefazResponse)?;

    const FIELDS: [&str; 9] = [
        "cOrgao",
        "__ACTOR__",
        "chNFe",
        "dhEvento",
        "tpEvento",
        "nSeqEvento",
        "xEvento",
        "dhRecbto",
        "nProt",
    ];
    let mut values: [Option<String>; 9] = [const { None }; 9];
    let mut author: Option<NfeDistDfeActor> = None;
    let mut last_idx: Option<usize> = None;

    for child in root.children().filter(|n| n.is_element()) {
        if child.tag_name().namespace() != Some(NFE_NAMESPACE) {
            return Err(NfeError::InvalidSefazResponse);
        }
        let name = child.tag_name().name();
        let idx = match name {
            "CNPJ" | "CPF" => 1,
            _ => FIELDS
                .iter()
                .position(|field| *field == name)
                .ok_or(NfeError::InvalidSefazResponse)?,
        };
        if last_idx.is_some_and(|prev| idx <= prev) {
            return Err(NfeError::InvalidSefazResponse);
        }
        last_idx = Some(idx);
        let text = child.text().unwrap_or("");
        if idx == 1 {
            author = Some(parse_dist_actor(name, text)?);
        } else {
            values[idx] = Some(text.to_owned());
        }
    }

    let c_orgao = values[0]
        .take()
        .filter(|v| valid_organ_code(v))
        .ok_or(NfeError::InvalidSefazResponse)?;
    let author = author.ok_or(NfeError::InvalidSefazResponse)?;
    let access_key = values[2]
        .take()
        .filter(|v| valid_t_ch_nfe(v))
        .ok_or(NfeError::InvalidSefazResponse)?;
    let occurred_at = values[3]
        .take()
        .filter(|v| valid_event_datetime(v))
        .ok_or(NfeError::InvalidSefazResponse)?;
    let tp_evento = values[4]
        .take()
        .filter(|v| v.len() == 6 && v.bytes().all(|b| b.is_ascii_digit()))
        .ok_or(NfeError::InvalidSefazResponse)?;
    let seq_raw = values[5].take().ok_or(NfeError::InvalidSefazResponse)?;
    let sequence = parse_event_sequence(&seq_raw)?;
    let event_description = values[6]
        .take()
        .filter(|v| valid_tstring(v, 5, 60))
        .ok_or(NfeError::InvalidSefazResponse)?;
    let received_at = values[7]
        .take()
        .filter(|v| valid_event_datetime(v))
        .ok_or(NfeError::InvalidSefazResponse)?;
    let protocol = values[8]
        .take()
        .filter(|v| v.len() == 15 && v.bytes().all(|b| b.is_ascii_digit()))
        .ok_or(NfeError::InvalidSefazResponse)?;

    Ok(NfeDistDfeEventSummary {
        version,
        c_orgao,
        author,
        access_key,
        occurred_at,
        tp_evento,
        sequence,
        event_description,
        received_at,
        protocol,
    })
}

fn parse_proc_evento(
    root: ua_cryptography_xml_c14n::roxmltree::Node<'_, '_>,
) -> Result<NfeDistDfeProcessedEvent, NfeError> {
    const XMLDSIG_NS: &str = "http://www.w3.org/2000/09/xmldsig#";
    let version = root
        .attribute("versao")
        .filter(|v| *v == "1.00")
        .map(str::to_owned)
        .ok_or(NfeError::InvalidSefazResponse)?;

    let mut children = root.children().filter(|n| n.is_element());
    let evento = children
        .next()
        .filter(|n| {
            n.tag_name().name() == "evento" && n.tag_name().namespace() == Some(NFE_NAMESPACE)
        })
        .ok_or(NfeError::InvalidSefazResponse)?;
    let ret_evento = children
        .next()
        .filter(|n| {
            n.tag_name().name() == "retEvento" && n.tag_name().namespace() == Some(NFE_NAMESPACE)
        })
        .ok_or(NfeError::InvalidSefazResponse)?;
    if children.next().is_some() {
        return Err(NfeError::InvalidSefazResponse);
    }

    if evento.attribute("versao") != Some("1.00") {
        return Err(NfeError::InvalidSefazResponse);
    }
    let mut ev_children = evento.children().filter(|n| n.is_element());
    let inf = ev_children
        .next()
        .filter(|n| {
            n.tag_name().name() == "infEvento" && n.tag_name().namespace() == Some(NFE_NAMESPACE)
        })
        .ok_or(NfeError::InvalidSefazResponse)?;
    let sig = ev_children
        .next()
        .filter(|n| {
            n.tag_name().name() == "Signature" && n.tag_name().namespace() == Some(XMLDSIG_NS)
        })
        .ok_or(NfeError::InvalidSefazResponse)?;
    if ev_children.next().is_some() {
        return Err(NfeError::InvalidSefazResponse);
    }
    let signed = sig.has_tag_name((XMLDSIG_NS, "Signature"));

    let event_id = inf
        .attribute("Id")
        .filter(|id| {
            id.strip_prefix("ID").is_some_and(|rest| {
                rest.len() == 52
                    && rest.as_bytes()[..12].iter().all(u8::is_ascii_digit)
                    && rest.as_bytes()[12..24]
                        .iter()
                        .all(|b| b.is_ascii_digit() || b.is_ascii_uppercase())
                    && rest.as_bytes()[24..].iter().all(u8::is_ascii_digit)
            })
        })
        .map(str::to_owned)
        .ok_or(NfeError::InvalidSefazResponse)?;

    const INF_FIELDS: [&str; 10] = [
        "cOrgao",
        "tpAmb",
        "__ACTOR__",
        "chNFe",
        "dhEvento",
        "tpEvento",
        "nSeqEvento",
        "verEvento",
        "detEvento",
        "infPAA",
    ];
    let mut values: [Option<String>; 8] = [const { None }; 8];
    let mut author: Option<NfeDistDfeActor> = None;
    let mut det_node = None;
    let mut last_idx: Option<usize> = None;

    for child in inf.children().filter(|n| n.is_element()) {
        if child.tag_name().namespace() != Some(NFE_NAMESPACE) {
            return Err(NfeError::InvalidSefazResponse);
        }
        let name = child.tag_name().name();
        let idx = match name {
            "CNPJ" | "CPF" => 2,
            _ => INF_FIELDS
                .iter()
                .position(|field| *field == name)
                .ok_or(NfeError::InvalidSefazResponse)?,
        };
        if last_idx.is_some_and(|prev| idx <= prev) {
            return Err(NfeError::InvalidSefazResponse);
        }
        last_idx = Some(idx);
        match idx {
            2 => {
                let text = child.text().unwrap_or("");
                if name == "CNPJ" && !text.is_empty() && !valid_t_cnpj_var(text) {
                    return Err(NfeError::InvalidSefazResponse);
                }
                author = Some(match name {
                    "CNPJ" if !text.is_empty() => NfeDistDfeActor::Cnpj(text.to_owned()),
                    "CPF" => parse_dist_actor("CPF", text)?,
                    _ => return Err(NfeError::InvalidSefazResponse),
                });
            }
            8 => det_node = Some(child),
            9 => {}
            _ => values[idx] = Some(child.text().unwrap_or("").to_owned()),
        }
    }

    let c_orgao = values[0]
        .take()
        .filter(|v| valid_organ_code(v))
        .ok_or(NfeError::InvalidSefazResponse)?;
    let tp_amb = values[1]
        .take()
        .filter(|v| matches!(v.as_str(), "1" | "2"))
        .ok_or(NfeError::InvalidSefazResponse)?;
    let author = author.ok_or(NfeError::InvalidSefazResponse)?;
    let access_key = values[3]
        .take()
        .filter(|v| valid_t_ch_nfe(v))
        .ok_or(NfeError::InvalidSefazResponse)?;
    let occurred_at = values[4]
        .take()
        .filter(|v| valid_event_datetime(v))
        .ok_or(NfeError::InvalidSefazResponse)?;
    let tp_evento = values[5]
        .take()
        .filter(|v| v.len() == 6 && v.bytes().all(|b| b.is_ascii_digit()))
        .ok_or(NfeError::InvalidSefazResponse)?;
    let seq_raw = values[6].take().ok_or(NfeError::InvalidSefazResponse)?;
    let sequence = parse_event_sequence(&seq_raw)?;
    let event_version = values[7]
        .take()
        .filter(|v| !v.is_empty() && !v.chars().any(char::is_control))
        .ok_or(NfeError::InvalidSefazResponse)?;
    let det_node = det_node.ok_or(NfeError::InvalidSefazResponse)?;
    let event_detail_desc = direct_child_text(det_node, "descEvento", &|n| {
        n.tag_name().namespace() == Some(NFE_NAMESPACE)
    });

    let result = parse_event_item_with_env(ret_evento, None)?;
    if result.tp_amb != tp_amb
        || result
            .access_key
            .as_deref()
            .is_some_and(|key| key != access_key)
        || result
            .tp_evento
            .as_deref()
            .is_some_and(|ev| ev != tp_evento)
    {
        return Err(NfeError::InvalidSefazResponse);
    }

    Ok(NfeDistDfeProcessedEvent {
        version,
        event_id,
        c_orgao,
        tp_amb,
        author,
        access_key,
        occurred_at,
        tp_evento,
        sequence,
        event_version,
        event_detail_desc,
        signed,
        result,
    })
}

fn parse_proc_nfe(
    root: ua_cryptography_xml_c14n::roxmltree::Node<'_, '_>,
) -> Result<NfeDistDfeProcessedInvoice, NfeError> {
    const XMLDSIG_NS: &str = "http://www.w3.org/2000/09/xmldsig#";
    let version = root
        .attribute("versao")
        .filter(|v| *v == "4.00")
        .map(str::to_owned)
        .ok_or(NfeError::InvalidSefazResponse)?;

    let mut children = root.children().filter(|n| n.is_element());
    let nfe = children
        .next()
        .filter(|n| n.tag_name().name() == "NFe" && n.tag_name().namespace() == Some(NFE_NAMESPACE))
        .ok_or(NfeError::InvalidSefazResponse)?;
    let prot_nfe = children
        .next()
        .filter(|n| {
            n.tag_name().name() == "protNFe" && n.tag_name().namespace() == Some(NFE_NAMESPACE)
        })
        .ok_or(NfeError::InvalidSefazResponse)?;
    if children.next().is_some() {
        return Err(NfeError::InvalidSefazResponse);
    }

    let mut nfe_children = nfe.children().filter(|n| n.is_element());
    let inf_nfe = nfe_children
        .next()
        .filter(|n| {
            n.tag_name().name() == "infNFe"
                && n.tag_name().namespace() == Some(NFE_NAMESPACE)
                && n.attribute("versao") == Some("4.00")
        })
        .ok_or(NfeError::InvalidSefazResponse)?;
    let inf_key = inf_nfe
        .attribute("Id")
        .and_then(|id| id.strip_prefix("NFe"))
        .filter(|k| valid_t_ch_nfe(k))
        .ok_or(NfeError::InvalidSefazResponse)?;

    let mut signed = false;
    let mut saw_supl = false;
    for extra in nfe_children {
        if extra.tag_name().name() == "infNFeSupl"
            && extra.tag_name().namespace() == Some(NFE_NAMESPACE)
            && !saw_supl
            && !signed
        {
            saw_supl = true;
        } else if extra.tag_name().name() == "Signature"
            && extra.tag_name().namespace() == Some(XMLDSIG_NS)
            && !signed
        {
            signed = true;
        } else {
            return Err(NfeError::InvalidSefazResponse);
        }
    }
    if !signed {
        return Err(NfeError::InvalidSefazResponse);
    }

    let same_ns = |n: ua_cryptography_xml_c14n::roxmltree::Node<'_, '_>| {
        n.tag_name().namespace() == Some(NFE_NAMESPACE)
    };
    let ide = inf_nfe
        .children()
        .find(|n| n.is_element() && n.tag_name().name() == "ide" && same_ns(*n))
        .ok_or(NfeError::InvalidSefazResponse)?;
    let emit = inf_nfe
        .children()
        .find(|n| n.is_element() && n.tag_name().name() == "emit" && same_ns(*n))
        .ok_or(NfeError::InvalidSefazResponse)?;
    let total = inf_nfe
        .children()
        .find(|n| n.is_element() && n.tag_name().name() == "total" && same_ns(*n))
        .ok_or(NfeError::InvalidSefazResponse)?;
    let icms_tot = total
        .children()
        .find(|n| n.is_element() && n.tag_name().name() == "ICMSTot" && same_ns(*n))
        .ok_or(NfeError::InvalidSefazResponse)?;

    let model = direct_child_text(ide, "mod", &same_ns)
        .filter(|v| matches!(v.as_str(), "55" | "65"))
        .ok_or(NfeError::InvalidSefazResponse)?;
    let series = direct_child_text(ide, "serie", &same_ns)
        .filter(|v| {
            v == "0"
                || ((1..=3).contains(&v.len())
                    && !v.starts_with('0')
                    && v.bytes().all(|b| b.is_ascii_digit()))
        })
        .ok_or(NfeError::InvalidSefazResponse)?;
    let number = direct_child_text(ide, "nNF", &same_ns)
        .filter(|v| {
            (1..=9).contains(&v.len())
                && !v.starts_with('0')
                && v.bytes().all(|b| b.is_ascii_digit())
        })
        .ok_or(NfeError::InvalidSefazResponse)?;
    let issued_at = direct_child_text(ide, "dhEmi", &same_ns)
        .filter(|v| valid_event_datetime(v))
        .ok_or(NfeError::InvalidSefazResponse)?;
    let ide_tp_amb = direct_child_text(ide, "tpAmb", &same_ns)
        .filter(|v| matches!(v.as_str(), "1" | "2"))
        .ok_or(NfeError::InvalidSefazResponse)?;

    let issuer = if let Some(cnpj) = direct_child_text(emit, "CNPJ", &same_ns) {
        parse_dist_actor("CNPJ", &cnpj)?
    } else if let Some(cpf) = direct_child_text(emit, "CPF", &same_ns) {
        parse_dist_actor("CPF", &cpf)?
    } else {
        return Err(NfeError::InvalidSefazResponse);
    };
    let issuer_name = direct_child_text(emit, "xNome", &same_ns)
        .filter(|v| valid_tstring(v, 2, 60))
        .ok_or(NfeError::InvalidSefazResponse)?;
    let total_value = direct_child_text(icms_tot, "vNF", &same_ns)
        .filter(|v| valid_t_dec_1302(v))
        .ok_or(NfeError::InvalidSefazResponse)?;

    let prot_result = parse_prot_nfe(prot_nfe, false, true)?;
    if prot_result.access_key != inf_key || prot_result.tp_amb != ide_tp_amb {
        return Err(NfeError::InvalidSefazResponse);
    }

    Ok(NfeDistDfeProcessedInvoice {
        version,
        access_key: prot_result.access_key,
        tp_amb: prot_result.tp_amb,
        model,
        series,
        number,
        issued_at,
        issuer,
        issuer_name,
        total_value,
        ver_aplic: prot_result.ver_aplic,
        received_at: prot_result.received_at,
        protocol: prot_result.protocol,
        digest_value: prot_result.digest_value,
        c_stat: prot_result.c_stat,
        x_motivo: prot_result.x_motivo,
        signed,
    })
}

fn valid_two_decimal_version(value: &str) -> bool {
    let b = value.as_bytes();
    b.len() == 4
        && (b'1'..=b'9').contains(&b[0])
        && b[1] == b'.'
        && b[2].is_ascii_digit()
        && b[3].is_ascii_digit()
}

fn valid_stat_code(value: &str) -> bool {
    (3..=4).contains(&value.len()) && value.bytes().all(|b| b.is_ascii_digit())
}

fn valid_protocol_id(value: &str) -> bool {
    matches!(value.len(), 15 | 17) && value.bytes().all(|b| b.is_ascii_digit())
}

fn valid_xml_id_attr(value: &str) -> bool {
    let mut chars = value.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    (first.is_ascii_alphabetic() || first == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
}

fn parse_prot_nfe(
    prot_nfe: ua_cryptography_xml_c14n::roxmltree::Node<'_, '_>,
    allow_xsd_datetime: bool,
    allow_msg_pairs: bool,
) -> Result<NfeProtocolResult, NfeError> {
    const XMLDSIG_NS: &str = "http://www.w3.org/2000/09/xmldsig#";
    let version = prot_nfe
        .attribute("versao")
        .filter(|v| {
            if allow_xsd_datetime {
                valid_two_decimal_version(v)
            } else {
                *v == "4.00"
            }
        })
        .map(str::to_owned)
        .ok_or(NfeError::InvalidSefazResponse)?;

    let same_ns = |n: ua_cryptography_xml_c14n::roxmltree::Node<'_, '_>| {
        n.tag_name().namespace() == Some(NFE_NAMESPACE)
    };
    let mut prot_children = prot_nfe.children().filter(|n| n.is_element());
    let inf_prot = prot_children
        .next()
        .filter(|n| n.tag_name().name() == "infProt" && same_ns(*n))
        .ok_or(NfeError::InvalidSefazResponse)?;
    let mut signed = false;
    if let Some(extra) = prot_children.next() {
        if !(extra.tag_name().name() == "Signature"
            && extra.tag_name().namespace() == Some(XMLDSIG_NS))
            || prot_children.next().is_some()
        {
            return Err(NfeError::InvalidSefazResponse);
        }
        signed = true;
    }

    let inf_id = match inf_prot.attribute("Id") {
        Some(id) if valid_xml_id_attr(id) => Some(id.to_owned()),
        Some(_) => return Err(NfeError::InvalidSefazResponse),
        None => None,
    };

    const PROT_FIELDS: [&str; 8] = [
        "tpAmb", "verAplic", "chNFe", "dhRecbto", "nProt", "digVal", "cStat", "xMotivo",
    ];
    let mut values: [Option<String>; 8] = [const { None }; 8];
    let mut last_idx: Option<usize> = None;
    let mut messages = Vec::new();
    let mut pending_c_msg: Option<String> = None;

    for child in inf_prot.children().filter(|n| n.is_element()) {
        if !same_ns(child) {
            return Err(NfeError::InvalidSefazResponse);
        }
        let name = child.tag_name().name();
        let text = child.text().unwrap_or("").to_owned();
        if let Some(code) = pending_c_msg.take() {
            if name != "xMsg" || !valid_tstring(&text, 1, 255) {
                return Err(NfeError::InvalidSefazResponse);
            }
            messages.push(NfeProtocolMessage { code, text });
            continue;
        }
        if name == "cMsg" {
            if !allow_msg_pairs
                || last_idx != Some(7)
                || messages.len() >= 5
                || !valid_numeric_identifier(&text, 4)
            {
                return Err(NfeError::InvalidSefazResponse);
            }
            pending_c_msg = Some(text);
            continue;
        }
        let idx = PROT_FIELDS
            .iter()
            .position(|field| *field == name)
            .ok_or(NfeError::InvalidSefazResponse)?;
        if last_idx.is_some_and(|prev| idx <= prev) {
            return Err(NfeError::InvalidSefazResponse);
        }
        last_idx = Some(idx);
        values[idx] = Some(text);
    }
    if pending_c_msg.is_some() {
        return Err(NfeError::InvalidSefazResponse);
    }

    let tp_amb = values[0]
        .take()
        .filter(|v| matches!(v.as_str(), "1" | "2"))
        .ok_or(NfeError::InvalidSefazResponse)?;
    let ver_aplic = values[1]
        .take()
        .filter(|v| valid_tstring(v, 1, 20))
        .ok_or(NfeError::InvalidSefazResponse)?;
    let access_key = values[2]
        .take()
        .filter(|v| valid_t_ch_nfe(v))
        .ok_or(NfeError::InvalidSefazResponse)?;
    let received_at = values[3]
        .take()
        .filter(|v| valid_event_datetime(v) || (allow_xsd_datetime && valid_xsd_datetime(v)))
        .ok_or(NfeError::InvalidSefazResponse)?;
    let protocol = values[4].take();
    if protocol.as_deref().is_some_and(|v| !valid_protocol_id(v)) {
        return Err(NfeError::InvalidSefazResponse);
    }
    let digest_value = values[5].take();
    if digest_value.as_deref().is_some_and(|v| !valid_dig_val(v)) {
        return Err(NfeError::InvalidSefazResponse);
    }
    let c_stat = values[6]
        .take()
        .filter(|v| valid_stat_code(v))
        .ok_or(NfeError::InvalidSefazResponse)?;
    let x_motivo = values[7]
        .take()
        .filter(|v| valid_tstring(v, 1, 255))
        .ok_or(NfeError::InvalidSefazResponse)?;

    Ok(NfeProtocolResult {
        version,
        inf_id,
        tp_amb,
        ver_aplic,
        access_key,
        received_at,
        protocol,
        digest_value,
        c_stat,
        x_motivo,
        messages,
        signed,
    })
}

fn parse_authorization_response(
    response: &SefazResponse,
) -> Result<NfeAuthorizationResult, NfeError> {
    parse_soap_body(
        response,
        SefazService::Authorization,
        |fault| NfeAuthorizationResult {
            environment: response.environment,
            http_status: response.status,
            version: None,
            tp_amb: None,
            ver_aplic: None,
            c_stat: None,
            x_motivo: None,
            c_uf: None,
            received_at: None,
            receipt: None,
            protocol: None,
            soap_fault: Some(fault),
        },
        |root| {
            let version = root
                .attribute("versao")
                .filter(|v| *v == "4.00")
                .map(str::to_owned)
                .ok_or(NfeError::InvalidSefazResponse)?;

            const HEADER_FIELDS: [&str; 6] =
                ["tpAmb", "verAplic", "cStat", "xMotivo", "cUF", "dhRecbto"];
            let mut values: [Option<String>; 6] = [const { None }; 6];
            let mut last_idx: Option<usize> = None;
            let mut receipt: Option<NfeBatchReceipt> = None;
            let mut protocol: Option<NfeProtocolResult> = None;

            for child in root.children().filter(|n| n.is_element()) {
                if child.tag_name().namespace() != Some(NFE_NAMESPACE) {
                    return Err(NfeError::InvalidSefazResponse);
                }
                let name = child.tag_name().name();
                if matches!(name, "infRec" | "protNFe") {
                    if last_idx != Some(5) || receipt.is_some() || protocol.is_some() {
                        return Err(NfeError::InvalidSefazResponse);
                    }
                    last_idx = Some(6);
                    if name == "infRec" {
                        let mut rec_children = child.children().filter(|n| n.is_element());
                        let n_rec = rec_children
                            .next()
                            .filter(|n| {
                                n.tag_name().name() == "nRec"
                                    && n.tag_name().namespace() == Some(NFE_NAMESPACE)
                            })
                            .and_then(|n| n.text())
                            .filter(|v| valid_exact_numeric_identifier(v, 15))
                            .map(str::to_owned)
                            .ok_or(NfeError::InvalidSefazResponse)?;
                        let t_med = rec_children
                            .next()
                            .filter(|n| {
                                n.tag_name().name() == "tMed"
                                    && n.tag_name().namespace() == Some(NFE_NAMESPACE)
                            })
                            .and_then(|n| n.text())
                            .filter(|v| valid_numeric_identifier(v, 4))
                            .map(str::to_owned)
                            .ok_or(NfeError::InvalidSefazResponse)?;
                        if rec_children.next().is_some() {
                            return Err(NfeError::InvalidSefazResponse);
                        }
                        receipt = Some(NfeBatchReceipt {
                            receipt_number: n_rec,
                            average_time_seconds: t_med,
                        });
                    } else {
                        let prot = parse_prot_nfe(child, false, true)?;
                        if prot.tp_amb != response.environment.tp_amb() {
                            return Err(NfeError::SefazEnvironmentMismatch);
                        }
                        protocol = Some(prot);
                    }
                    continue;
                }

                let idx = HEADER_FIELDS
                    .iter()
                    .position(|field| *field == name)
                    .ok_or(NfeError::InvalidSefazResponse)?;
                if last_idx.is_some_and(|prev| idx <= prev) {
                    return Err(NfeError::InvalidSefazResponse);
                }
                last_idx = Some(idx);
                values[idx] = Some(child.text().unwrap_or("").to_owned());
            }

            let [tp_amb, ver_aplic, c_stat, x_motivo, c_uf, received_at] = values;
            let tp_amb = tp_amb
                .filter(|v| matches!(v.as_str(), "1" | "2"))
                .ok_or(NfeError::InvalidSefazResponse)?;
            if tp_amb != response.environment.tp_amb() {
                return Err(NfeError::SefazEnvironmentMismatch);
            }
            let ver_aplic = ver_aplic
                .filter(|v| valid_tstring(v, 1, 20))
                .ok_or(NfeError::InvalidSefazResponse)?;
            let c_stat = c_stat
                .filter(|v| valid_stat_code(v))
                .ok_or(NfeError::InvalidSefazResponse)?;
            let x_motivo = x_motivo
                .filter(|v| valid_tstring(v, 1, 255))
                .ok_or(NfeError::InvalidSefazResponse)?;
            let c_uf = c_uf
                .filter(|v| valid_state_code(v))
                .ok_or(NfeError::InvalidSefazResponse)?;
            let received_at = received_at
                .filter(|v| valid_event_datetime(v))
                .ok_or(NfeError::InvalidSefazResponse)?;

            Ok(NfeAuthorizationResult {
                environment: response.environment,
                http_status: response.status,
                version: Some(version),
                tp_amb: Some(tp_amb),
                ver_aplic: Some(ver_aplic),
                c_stat: Some(c_stat),
                x_motivo: Some(x_motivo),
                c_uf: Some(c_uf),
                received_at: Some(received_at),
                receipt,
                protocol,
                soap_fault: None,
            })
        },
    )
}

fn parse_authorization_return_response(
    response: &SefazResponse,
) -> Result<NfeAuthorizationReturnResult, NfeError> {
    parse_soap_body(
        response,
        SefazService::AuthorizationReturn,
        |fault| NfeAuthorizationReturnResult {
            environment: response.environment,
            http_status: response.status,
            version: None,
            tp_amb: None,
            ver_aplic: None,
            receipt_number: None,
            c_stat: None,
            x_motivo: None,
            c_uf: None,
            received_at: None,
            batch_message: None,
            protocols: Vec::new(),
            soap_fault: Some(fault),
        },
        |root| {
            let version = root
                .attribute("versao")
                .filter(|v| *v == "4.00")
                .map(str::to_owned)
                .ok_or(NfeError::InvalidSefazResponse)?;

            const HEADER_FIELDS: [&str; 7] = [
                "tpAmb", "verAplic", "nRec", "cStat", "xMotivo", "cUF", "dhRecbto",
            ];
            let mut values: [Option<String>; 7] = [const { None }; 7];
            let mut last_idx: Option<usize> = None;
            let mut pending_c_msg: Option<String> = None;
            let mut batch_message: Option<NfeProtocolMessage> = None;
            let mut protocols = Vec::new();

            for child in root.children().filter(|n| n.is_element()) {
                if child.tag_name().namespace() != Some(NFE_NAMESPACE) {
                    return Err(NfeError::InvalidSefazResponse);
                }
                let name = child.tag_name().name();
                let text = child.text().unwrap_or("").to_owned();

                if let Some(code) = pending_c_msg.take() {
                    if name != "xMsg" || !valid_tstring(&text, 1, 200) {
                        return Err(NfeError::InvalidSefazResponse);
                    }
                    batch_message = Some(NfeProtocolMessage { code, text });
                    last_idx = Some(8);
                    continue;
                }
                if name == "cMsg" {
                    if last_idx != Some(6)
                        || batch_message.is_some()
                        || !protocols.is_empty()
                        || !valid_numeric_identifier(&text, 4)
                    {
                        return Err(NfeError::InvalidSefazResponse);
                    }
                    pending_c_msg = Some(text);
                    last_idx = Some(7);
                    continue;
                }
                if name == "protNFe" {
                    if last_idx.is_none_or(|prev| prev < 6) || protocols.len() >= 50 {
                        return Err(NfeError::InvalidSefazResponse);
                    }
                    last_idx = Some(9);
                    let prot = parse_prot_nfe(child, false, true)?;
                    if prot.tp_amb != response.environment.tp_amb() {
                        return Err(NfeError::SefazEnvironmentMismatch);
                    }
                    protocols.push(prot);
                    continue;
                }

                let idx = HEADER_FIELDS
                    .iter()
                    .position(|field| *field == name)
                    .ok_or(NfeError::InvalidSefazResponse)?;
                if last_idx.is_some_and(|prev| idx <= prev) {
                    return Err(NfeError::InvalidSefazResponse);
                }
                last_idx = Some(idx);
                values[idx] = Some(text);
            }
            if pending_c_msg.is_some() {
                return Err(NfeError::InvalidSefazResponse);
            }

            let [tp_amb, ver_aplic, receipt_number, c_stat, x_motivo, c_uf, received_at] = values;
            let tp_amb = tp_amb
                .filter(|v| matches!(v.as_str(), "1" | "2"))
                .ok_or(NfeError::InvalidSefazResponse)?;
            if tp_amb != response.environment.tp_amb() {
                return Err(NfeError::SefazEnvironmentMismatch);
            }
            let ver_aplic = ver_aplic
                .filter(|v| valid_tstring(v, 1, 20))
                .ok_or(NfeError::InvalidSefazResponse)?;
            let receipt_number = receipt_number
                .filter(|v| valid_exact_numeric_identifier(v, 15))
                .ok_or(NfeError::InvalidSefazResponse)?;
            let c_stat = c_stat
                .filter(|v| valid_stat_code(v))
                .ok_or(NfeError::InvalidSefazResponse)?;
            let x_motivo = x_motivo
                .filter(|v| valid_tstring(v, 1, 255))
                .ok_or(NfeError::InvalidSefazResponse)?;
            let c_uf = c_uf
                .filter(|v| valid_state_code(v))
                .ok_or(NfeError::InvalidSefazResponse)?;
            let received_at = received_at
                .filter(|v| valid_event_datetime(v))
                .ok_or(NfeError::InvalidSefazResponse)?;

            Ok(NfeAuthorizationReturnResult {
                environment: response.environment,
                http_status: response.status,
                version: Some(version),
                tp_amb: Some(tp_amb),
                ver_aplic: Some(ver_aplic),
                receipt_number: Some(receipt_number),
                c_stat: Some(c_stat),
                x_motivo: Some(x_motivo),
                c_uf: Some(c_uf),
                received_at: Some(received_at),
                batch_message,
                protocols,
                soap_fault: None,
            })
        },
    )
}

fn parse_ret_canc_nfe(
    ret_canc: ua_cryptography_xml_c14n::roxmltree::Node<'_, '_>,
) -> Result<NfeLegacyCancellationResult, NfeError> {
    const XMLDSIG_NS: &str = "http://www.w3.org/2000/09/xmldsig#";
    let version = ret_canc
        .attribute("versao")
        .filter(|v| valid_two_decimal_version(v))
        .map(str::to_owned)
        .ok_or(NfeError::InvalidSefazResponse)?;
    let same_ns = |n: ua_cryptography_xml_c14n::roxmltree::Node<'_, '_>| {
        n.tag_name().namespace() == Some(NFE_NAMESPACE)
    };
    let mut children = ret_canc.children().filter(|n| n.is_element());
    let inf_canc = children
        .next()
        .filter(|n| n.tag_name().name() == "infCanc" && same_ns(*n))
        .ok_or(NfeError::InvalidSefazResponse)?;
    let mut signed = false;
    if let Some(extra) = children.next() {
        if !(extra.tag_name().name() == "Signature"
            && extra.tag_name().namespace() == Some(XMLDSIG_NS))
            || children.next().is_some()
        {
            return Err(NfeError::InvalidSefazResponse);
        }
        signed = true;
    }

    let inf_id = match inf_canc.attribute("Id") {
        Some(id) if valid_xml_id_attr(id) => Some(id.to_owned()),
        Some(_) => return Err(NfeError::InvalidSefazResponse),
        None => None,
    };

    const FIELDS: [&str; 8] = [
        "tpAmb", "verAplic", "cStat", "xMotivo", "cUF", "chNFe", "dhRecbto", "nProt",
    ];
    let mut values: [Option<String>; 8] = [const { None }; 8];
    let mut last_idx: Option<usize> = None;
    for child in inf_canc.children().filter(|n| n.is_element()) {
        if !same_ns(child) {
            return Err(NfeError::InvalidSefazResponse);
        }
        let idx = FIELDS
            .iter()
            .position(|field| *field == child.tag_name().name())
            .ok_or(NfeError::InvalidSefazResponse)?;
        if last_idx.is_some_and(|prev| idx <= prev) {
            return Err(NfeError::InvalidSefazResponse);
        }
        last_idx = Some(idx);
        values[idx] = Some(child.text().unwrap_or("").to_owned());
    }

    let [tp_amb, ver_aplic, c_stat, x_motivo, c_uf, access_key, received_at, protocol] = values;
    let tp_amb = tp_amb
        .filter(|v| matches!(v.as_str(), "1" | "2"))
        .ok_or(NfeError::InvalidSefazResponse)?;
    let ver_aplic = ver_aplic
        .filter(|v| valid_tstring(v, 1, 20))
        .ok_or(NfeError::InvalidSefazResponse)?;
    let c_stat = c_stat
        .filter(|v| valid_stat_code(v))
        .ok_or(NfeError::InvalidSefazResponse)?;
    let x_motivo = x_motivo
        .filter(|v| valid_tstring(v, 1, 255))
        .ok_or(NfeError::InvalidSefazResponse)?;
    let c_uf = c_uf
        .filter(|v| valid_state_code(v))
        .ok_or(NfeError::InvalidSefazResponse)?;
    if access_key.as_deref().is_some_and(|v| !valid_t_ch_nfe(v)) {
        return Err(NfeError::InvalidSefazResponse);
    }
    if received_at
        .as_deref()
        .is_some_and(|v| !valid_event_datetime(v) && !valid_xsd_datetime(v))
    {
        return Err(NfeError::InvalidSefazResponse);
    }
    if protocol.as_deref().is_some_and(|v| !valid_protocol_id(v)) {
        return Err(NfeError::InvalidSefazResponse);
    }

    Ok(NfeLegacyCancellationResult {
        version,
        inf_id,
        tp_amb,
        ver_aplic,
        c_stat,
        x_motivo,
        c_uf,
        access_key,
        received_at,
        protocol,
        signed,
    })
}

fn parse_protocol_query_response(
    response: &SefazResponse,
) -> Result<NfeProtocolQueryResult, NfeError> {
    parse_soap_body(
        response,
        SefazService::ProtocolQuery,
        |fault| NfeProtocolQueryResult {
            environment: response.environment,
            http_status: response.status,
            version: None,
            tp_amb: None,
            ver_aplic: None,
            c_stat: None,
            x_motivo: None,
            c_uf: None,
            received_at: None,
            access_key: None,
            protocol: None,
            legacy_cancellation: None,
            events: Vec::new(),
            soap_fault: Some(fault),
        },
        |root| {
            let version = root
                .attribute("versao")
                .filter(|v| *v == "4.00")
                .map(str::to_owned)
                .ok_or(NfeError::InvalidSefazResponse)?;

            const HEADER_FIELDS: [&str; 7] = [
                "tpAmb", "verAplic", "cStat", "xMotivo", "cUF", "dhRecbto", "chNFe",
            ];
            let mut values: [Option<String>; 7] = [const { None }; 7];
            let mut last_idx: Option<usize> = None;
            let mut protocol: Option<NfeProtocolResult> = None;
            let mut legacy_cancellation: Option<NfeLegacyCancellationResult> = None;
            let mut events = Vec::new();

            for child in root.children().filter(|n| n.is_element()) {
                if child.tag_name().namespace() != Some(NFE_NAMESPACE) {
                    return Err(NfeError::InvalidSefazResponse);
                }
                match child.tag_name().name() {
                    "protNFe" => {
                        if last_idx.is_none_or(|prev| prev >= 7) || protocol.is_some() {
                            return Err(NfeError::InvalidSefazResponse);
                        }
                        last_idx = Some(7);
                        let prot = parse_prot_nfe(child, true, false)?;
                        if prot.tp_amb != response.environment.tp_amb() {
                            return Err(NfeError::SefazEnvironmentMismatch);
                        }
                        protocol = Some(prot);
                    }
                    "retCancNFe" => {
                        if last_idx.is_none_or(|prev| prev < 6 || prev >= 8)
                            || legacy_cancellation.is_some()
                        {
                            return Err(NfeError::InvalidSefazResponse);
                        }
                        last_idx = Some(8);
                        let canc = parse_ret_canc_nfe(child)?;
                        if canc.tp_amb != response.environment.tp_amb() {
                            return Err(NfeError::SefazEnvironmentMismatch);
                        }
                        legacy_cancellation = Some(canc);
                    }
                    "procEventoNFe" => {
                        if last_idx.is_none_or(|prev| prev < 6) {
                            return Err(NfeError::InvalidSefazResponse);
                        }
                        last_idx = Some(9);
                        let ev = parse_proc_evento(child)?;
                        if ev.tp_amb != response.environment.tp_amb() {
                            return Err(NfeError::SefazEnvironmentMismatch);
                        }
                        events.push(ev);
                    }
                    name => {
                        let idx = HEADER_FIELDS
                            .iter()
                            .position(|field| *field == name)
                            .ok_or(NfeError::InvalidSefazResponse)?;
                        if last_idx.is_some_and(|prev| idx <= prev) {
                            return Err(NfeError::InvalidSefazResponse);
                        }
                        last_idx = Some(idx);
                        values[idx] = Some(child.text().unwrap_or("").to_owned());
                    }
                }
            }

            let [tp_amb, ver_aplic, c_stat, x_motivo, c_uf, received_at, access_key] = values;
            let tp_amb = tp_amb
                .filter(|v| matches!(v.as_str(), "1" | "2"))
                .ok_or(NfeError::InvalidSefazResponse)?;
            if tp_amb != response.environment.tp_amb() {
                return Err(NfeError::SefazEnvironmentMismatch);
            }
            let ver_aplic = ver_aplic
                .filter(|v| valid_tstring(v, 1, 20))
                .ok_or(NfeError::InvalidSefazResponse)?;
            let c_stat = c_stat
                .filter(|v| valid_stat_code(v))
                .ok_or(NfeError::InvalidSefazResponse)?;
            let x_motivo = x_motivo
                .filter(|v| valid_tstring(v, 1, 255))
                .ok_or(NfeError::InvalidSefazResponse)?;
            let c_uf = c_uf
                .filter(|v| valid_state_code(v))
                .ok_or(NfeError::InvalidSefazResponse)?;
            let received_at = received_at
                .filter(|v| valid_event_datetime(v))
                .ok_or(NfeError::InvalidSefazResponse)?;
            let access_key = access_key
                .filter(|v| valid_t_ch_nfe(v))
                .ok_or(NfeError::InvalidSefazResponse)?;

            Ok(NfeProtocolQueryResult {
                environment: response.environment,
                http_status: response.status,
                version: Some(version),
                tp_amb: Some(tp_amb),
                ver_aplic: Some(ver_aplic),
                c_stat: Some(c_stat),
                x_motivo: Some(x_motivo),
                c_uf: Some(c_uf),
                received_at: Some(received_at),
                access_key: Some(access_key),
                protocol,
                legacy_cancellation,
                events,
                soap_fault: None,
            })
        },
    )
}

fn parse_inutilization_response(
    response: &SefazResponse,
) -> Result<NfeInutilizationResult, NfeError> {
    const XMLDSIG_NS: &str = "http://www.w3.org/2000/09/xmldsig#";
    parse_soap_body(
        response,
        SefazService::Inutilization,
        |fault| NfeInutilizationResult {
            environment: response.environment,
            http_status: response.status,
            version: None,
            inf_id: None,
            tp_amb: None,
            ver_aplic: None,
            c_stat: None,
            x_motivo: None,
            c_uf: None,
            year: None,
            issuer_cnpj: None,
            model: None,
            series: None,
            start_number: None,
            end_number: None,
            received_at: None,
            protocol: None,
            signed: false,
            soap_fault: Some(fault),
        },
        |root| {
            let version = root
                .attribute("versao")
                .filter(|v| *v == "4.00")
                .map(str::to_owned)
                .ok_or(NfeError::InvalidSefazResponse)?;
            let same_ns = |n: ua_cryptography_xml_c14n::roxmltree::Node<'_, '_>| {
                n.tag_name().namespace() == Some(NFE_NAMESPACE)
            };
            let mut children = root.children().filter(|n| n.is_element());
            let inf_inut = children
                .next()
                .filter(|n| n.tag_name().name() == "infInut" && same_ns(*n))
                .ok_or(NfeError::InvalidSefazResponse)?;
            let mut signed = false;
            if let Some(extra) = children.next() {
                if !(extra.tag_name().name() == "Signature"
                    && extra.tag_name().namespace() == Some(XMLDSIG_NS))
                    || children.next().is_some()
                {
                    return Err(NfeError::InvalidSefazResponse);
                }
                signed = true;
            }

            let inf_id = match inf_inut.attribute("Id") {
                Some(id) if valid_xml_id_attr(id) => Some(id.to_owned()),
                Some(_) => return Err(NfeError::InvalidSefazResponse),
                None => None,
            };

            const FIELDS: [&str; 13] = [
                "tpAmb", "verAplic", "cStat", "xMotivo", "cUF", "ano", "CNPJ", "mod", "serie",
                "nNFIni", "nNFFin", "dhRecbto", "nProt",
            ];
            let mut values: [Option<String>; 13] = [const { None }; 13];
            let mut last_idx: Option<usize> = None;
            for child in inf_inut.children().filter(|n| n.is_element()) {
                if !same_ns(child) {
                    return Err(NfeError::InvalidSefazResponse);
                }
                let idx = FIELDS
                    .iter()
                    .position(|field| *field == child.tag_name().name())
                    .ok_or(NfeError::InvalidSefazResponse)?;
                if last_idx.is_some_and(|prev| idx <= prev) {
                    return Err(NfeError::InvalidSefazResponse);
                }
                last_idx = Some(idx);
                values[idx] = Some(child.text().unwrap_or("").to_owned());
            }

            let [tp_amb, ver_aplic, c_stat, x_motivo, c_uf, year, issuer_cnpj, model, series, start_number, end_number, received_at, protocol] =
                values;
            let tp_amb = tp_amb
                .filter(|v| matches!(v.as_str(), "1" | "2"))
                .ok_or(NfeError::InvalidSefazResponse)?;
            if tp_amb != response.environment.tp_amb() {
                return Err(NfeError::SefazEnvironmentMismatch);
            }
            let ver_aplic = ver_aplic
                .filter(|v| valid_tstring(v, 1, 20))
                .ok_or(NfeError::InvalidSefazResponse)?;
            let c_stat = c_stat
                .filter(|v| valid_stat_code(v))
                .ok_or(NfeError::InvalidSefazResponse)?;
            let x_motivo = x_motivo
                .filter(|v| valid_tstring(v, 1, 255))
                .ok_or(NfeError::InvalidSefazResponse)?;
            let c_uf = c_uf
                .filter(|v| valid_state_code(v))
                .ok_or(NfeError::InvalidSefazResponse)?;
            if year
                .as_deref()
                .is_some_and(|v| !valid_exact_numeric_identifier(v, 2))
            {
                return Err(NfeError::InvalidSefazResponse);
            }
            if issuer_cnpj.as_deref().is_some_and(|v| !valid_t_cnpj_var(v)) {
                return Err(NfeError::InvalidSefazResponse);
            }
            if model.as_deref().is_some_and(|v| !matches!(v, "55" | "65")) {
                return Err(NfeError::InvalidSefazResponse);
            }
            if series.as_deref().is_some_and(|v| {
                v != "0"
                    && !((1..=3).contains(&v.len())
                        && !v.starts_with('0')
                        && v.bytes().all(|b| b.is_ascii_digit()))
            }) {
                return Err(NfeError::InvalidSefazResponse);
            }
            let valid_nf_num = |v: &str| {
                (1..=9).contains(&v.len())
                    && !v.starts_with('0')
                    && v.bytes().all(|b| b.is_ascii_digit())
            };
            if start_number.as_deref().is_some_and(|v| !valid_nf_num(v))
                || end_number.as_deref().is_some_and(|v| !valid_nf_num(v))
            {
                return Err(NfeError::InvalidSefazResponse);
            }
            let received_at = received_at
                .filter(|v| valid_event_datetime(v))
                .ok_or(NfeError::InvalidSefazResponse)?;
            if protocol.as_deref().is_some_and(|v| !valid_protocol_id(v)) {
                return Err(NfeError::InvalidSefazResponse);
            }

            Ok(NfeInutilizationResult {
                environment: response.environment,
                http_status: response.status,
                version: Some(version),
                inf_id,
                tp_amb: Some(tp_amb),
                ver_aplic: Some(ver_aplic),
                c_stat: Some(c_stat),
                x_motivo: Some(x_motivo),
                c_uf: Some(c_uf),
                year,
                issuer_cnpj,
                model,
                series,
                start_number,
                end_number,
                received_at: Some(received_at),
                protocol,
                signed,
                soap_fault: None,
            })
        },
    )
}

fn parse_event_reception_response(
    response: &SefazResponse,
) -> Result<NfeEventBatchResult, NfeError> {
    parse_soap_body(
        response,
        SefazService::EventReception,
        |fault| NfeEventBatchResult {
            environment: response.environment,
            http_status: response.status,
            version: None,
            batch_id: None,
            tp_amb: None,
            ver_aplic: None,
            c_orgao: None,
            c_stat: None,
            x_motivo: None,
            items: Vec::new(),
            soap_fault: Some(fault),
        },
        |root| {
            let version = root
                .attribute("versao")
                .filter(|v| *v == "1.00")
                .map(str::to_owned)
                .ok_or(NfeError::InvalidSefazResponse)?;

            const EXPECTED_FIELDS: [&str; 7] = [
                "idLote",
                "tpAmb",
                "verAplic",
                "cOrgao",
                "cStat",
                "xMotivo",
                "retEvento",
            ];
            let mut values: [Option<String>; 6] = [const { None }; 6];
            let mut items = Vec::new();
            let mut last_idx: Option<usize> = None;

            for child in root.children().filter(|n| n.is_element()) {
                if child.tag_name().namespace() != Some(NFE_NAMESPACE) {
                    return Err(NfeError::InvalidSefazResponse);
                }
                let idx = EXPECTED_FIELDS
                    .iter()
                    .position(|name| *name == child.tag_name().name())
                    .ok_or(NfeError::InvalidSefazResponse)?;
                if idx == 6 {
                    if last_idx.is_some_and(|prev| prev > 6) || items.len() >= 20 {
                        return Err(NfeError::InvalidSefazResponse);
                    }
                    last_idx = Some(6);
                    items.push(parse_event_item(child, response.environment)?);
                } else {
                    if last_idx.is_some_and(|prev| idx <= prev) {
                        return Err(NfeError::InvalidSefazResponse);
                    }
                    last_idx = Some(idx);
                    values[idx] = Some(child.text().unwrap_or("").to_owned());
                }
            }

            let [batch_id, tp_amb, ver_aplic, c_orgao, c_stat, x_motivo] = values;
            let batch_id = batch_id
                .filter(|v| valid_numeric_identifier(v, 15))
                .ok_or(NfeError::InvalidSefazResponse)?;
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
            let c_orgao = c_orgao
                .filter(|v| valid_organ_code(v))
                .ok_or(NfeError::InvalidSefazResponse)?;
            let c_stat = c_stat
                .filter(|v| (3..=4).contains(&v.len()) && v.bytes().all(|b| b.is_ascii_digit()))
                .ok_or(NfeError::InvalidSefazResponse)?;
            let x_motivo = x_motivo
                .filter(|v| valid_tstring(v, 1, 255))
                .ok_or(NfeError::InvalidSefazResponse)?;

            Ok(NfeEventBatchResult {
                environment: response.environment,
                http_status: response.status,
                version: Some(version),
                batch_id: Some(batch_id),
                tp_amb: Some(tp_amb),
                ver_aplic: Some(ver_aplic),
                c_orgao: Some(c_orgao),
                c_stat: Some(c_stat),
                x_motivo: Some(x_motivo),
                items,
                soap_fault: None,
            })
        },
    )
}

fn parse_event_item(
    node: ua_cryptography_xml_c14n::roxmltree::Node<'_, '_>,
    environment: SefazEnvironment,
) -> Result<NfeEventItemResult, NfeError> {
    parse_event_item_with_env(node, Some(environment))
}

fn parse_event_item_with_env(
    node: ua_cryptography_xml_c14n::roxmltree::Node<'_, '_>,
    environment: Option<SefazEnvironment>,
) -> Result<NfeEventItemResult, NfeError> {
    const XMLDSIG_NS: &str = "http://www.w3.org/2000/09/xmldsig#";
    let version = node
        .attribute("versao")
        .filter(|v| *v == "1.00")
        .map(str::to_owned)
        .ok_or(NfeError::InvalidSefazResponse)?;

    let mut inf_evento = None;
    let mut signed = false;
    for child in node.children().filter(|n| n.is_element()) {
        if child.tag_name().name() == "infEvento"
            && child.tag_name().namespace() == Some(NFE_NAMESPACE)
        {
            if inf_evento.is_some() || signed {
                return Err(NfeError::InvalidSefazResponse);
            }
            inf_evento = Some(child);
        } else if child.tag_name().name() == "Signature"
            && child.tag_name().namespace() == Some(XMLDSIG_NS)
        {
            if inf_evento.is_none() || signed {
                return Err(NfeError::InvalidSefazResponse);
            }
            signed = true;
        } else {
            return Err(NfeError::InvalidSefazResponse);
        }
    }
    let inf = inf_evento.ok_or(NfeError::InvalidSefazResponse)?;

    let event_id = match inf.attribute("Id") {
        Some(id) => {
            let digits = id
                .strip_prefix("ID")
                .ok_or(NfeError::InvalidSefazResponse)?;
            if digits.len() != 15 || !digits.bytes().all(|b| b.is_ascii_digit()) {
                return Err(NfeError::InvalidSefazResponse);
            }
            Some(id.to_owned())
        }
        None => None,
    };

    const INF_FIELDS: [&str; 14] = [
        "tpAmb",
        "verAplic",
        "cOrgao",
        "cStat",
        "xMotivo",
        "chNFe",
        "tpEvento",
        "xEvento",
        "nSeqEvento",
        "cOrgaoAutor",
        "__DEST__",
        "emailDest",
        "dhRegEvento",
        "nProt",
    ];
    let mut values: [Option<String>; 14] = [const { None }; 14];
    let mut dest_cnpj = None;
    let mut dest_cpf = None;
    let mut last_idx: Option<usize> = None;

    for child in inf.children().filter(|n| n.is_element()) {
        if child.tag_name().namespace() != Some(NFE_NAMESPACE) {
            return Err(NfeError::InvalidSefazResponse);
        }
        let name = child.tag_name().name();
        let idx = match name {
            "CNPJDest" | "CPFDest" => 10,
            _ => INF_FIELDS
                .iter()
                .position(|field| *field == name)
                .ok_or(NfeError::InvalidSefazResponse)?,
        };
        if last_idx.is_some_and(|prev| idx <= prev) {
            return Err(NfeError::InvalidSefazResponse);
        }
        last_idx = Some(idx);
        let text = child.text().unwrap_or("").to_owned();
        match name {
            "CNPJDest" => {
                if !text.is_empty() && !valid_t_cnpj_var(&text) {
                    return Err(NfeError::InvalidSefazResponse);
                }
                dest_cnpj = Some(text);
            }
            "CPFDest" => {
                if text.len() != 11 || !text.bytes().all(|b| b.is_ascii_digit()) {
                    return Err(NfeError::InvalidSefazResponse);
                }
                dest_cpf = Some(text);
            }
            _ => values[idx] = Some(text),
        }
    }

    let tp_amb = values[0].take().ok_or(NfeError::InvalidSefazResponse)?;
    if !matches!(tp_amb.as_str(), "1" | "2") {
        return Err(NfeError::InvalidSefazResponse);
    }
    if environment.is_some_and(|env| tp_amb != env.tp_amb()) {
        return Err(NfeError::SefazEnvironmentMismatch);
    }
    let ver_aplic = values[1]
        .take()
        .filter(|v| valid_tstring(v, 1, 20))
        .ok_or(NfeError::InvalidSefazResponse)?;
    let c_orgao = values[2]
        .take()
        .filter(|v| valid_organ_code(v))
        .ok_or(NfeError::InvalidSefazResponse)?;
    let c_stat = values[3]
        .take()
        .filter(|v| (3..=4).contains(&v.len()) && v.bytes().all(|b| b.is_ascii_digit()))
        .ok_or(NfeError::InvalidSefazResponse)?;
    let x_motivo = values[4]
        .take()
        .filter(|v| valid_tstring(v, 1, 255))
        .ok_or(NfeError::InvalidSefazResponse)?;

    let access_key = values[5].take();
    if access_key
        .as_deref()
        .is_some_and(|key| !valid_t_ch_nfe(key))
    {
        return Err(NfeError::InvalidSefazResponse);
    }

    let tp_evento = values[6].take();
    if tp_evento
        .as_deref()
        .is_some_and(|v| v.len() != 6 || !v.bytes().all(|b| b.is_ascii_digit()))
    {
        return Err(NfeError::InvalidSefazResponse);
    }

    let x_evento = values[7].take();
    if x_evento
        .as_deref()
        .is_some_and(|v| !valid_tstring(v, 5, 60))
    {
        return Err(NfeError::InvalidSefazResponse);
    }

    let sequence = match values[8].take() {
        Some(raw) => Some(parse_event_sequence(&raw)?),
        None => None,
    };

    let c_orgao_autor = values[9].take();
    if c_orgao_autor
        .as_deref()
        .is_some_and(|v| !valid_organ_code(v))
    {
        return Err(NfeError::InvalidSefazResponse);
    }

    let email_dest = values[11].take();
    if email_dest
        .as_deref()
        .is_some_and(|v| !valid_tstring(v, 1, 60))
    {
        return Err(NfeError::InvalidSefazResponse);
    }

    let registered_at = values[12]
        .take()
        .filter(|v| valid_ret_event_datetime(v))
        .ok_or(NfeError::InvalidSefazResponse)?;

    let protocol = values[13].take();
    if protocol
        .as_deref()
        .is_some_and(|v| !matches!(v.len(), 15 | 17) || !v.bytes().all(|b| b.is_ascii_digit()))
    {
        return Err(NfeError::InvalidSefazResponse);
    }

    Ok(NfeEventItemResult {
        version,
        event_id,
        tp_amb,
        ver_aplic,
        c_orgao,
        c_stat,
        x_motivo,
        access_key,
        tp_evento,
        x_evento,
        sequence,
        c_orgao_autor,
        dest_cnpj,
        dest_cpf,
        email_dest,
        registered_at,
        protocol,
        signed,
    })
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
            && matches!(
                n.tag_name().name(),
                "infProt" | "infEvento" | "infInut" | "infCons"
            )
            && is_nfe_node(*n)
    });
    let status = if matches!(
        service,
        SefazService::Inutilization | SefazService::RegistrationQuery
    ) {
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
fn valid_exact_numeric_identifier(value: &str, len: usize) -> bool {
    value.len() == len && value.bytes().all(|b| b.is_ascii_digit())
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
            let (result_root, root_attrs, include_tp_amb, status_xml) = if request
                .contains("<envEvento")
            {
                ("retEnvEvento", " versao=\"1.00\"", false, "<idLote>000000000000001</idLote><tpAmb>2</tpAmb><verAplic>SVRS2026</verAplic><cOrgao>35</cOrgao><cStat>128</cStat><xMotivo>Lote de Evento Processado</xMotivo><retEvento versao=\"1.00\"><infEvento><tpAmb>2</tpAmb><verAplic>SVRS2026</verAplic><cOrgao>35</cOrgao><cStat>135</cStat><xMotivo>Evento registrado e vinculado</xMotivo><chNFe>35261111222333000181550010000000011123456784</chNFe><tpEvento>110111</tpEvento><xEvento>Cancelamento homologado</xEvento><nSeqEvento>1</nSeqEvento><dhRegEvento>2026-12-01T12:00:00-03:00</dhRegEvento><nProt>135260000000003</nProt></infEvento></retEvento>")
            } else if request.contains("<inutNFe") {
                ("retInutNFe", "", true, "<infInut><tpAmb>2</tpAmb><verAplic>SVRS2026</verAplic><cStat>102</cStat><xMotivo>Inutilizacao homologada</xMotivo><cUF>35</cUF><ano>26</ano><CNPJ>11222333000181</CNPJ><mod>55</mod><serie>1</serie><nNFIni>123</nNFIni><nNFFin>125</nNFFin><dhRecbto>2026-12-01T12:00:00-03:00</dhRecbto><nProt>135260000000003</nProt></infInut>")
            } else if request.contains("<consStatServ") {
                ("retConsStatServ", " versao=\"4.00\"", true, "<verAplic>SVRS2026</verAplic><cStat>107</cStat><xMotivo>Servico em Operacao</xMotivo><cUF>35</cUF><dhRecbto>2026-12-01T12:00:00-03:00</dhRecbto><tMed>1</tMed>")
            } else if request.contains("<ConsCad") {
                ("retConsCad", " versao=\"2.00\"", false, "<infCons><verAplic>SP_NFE_PL009_V4</verAplic><cStat>111</cStat><xMotivo>Consulta cadastro com uma ocorrencia</xMotivo><UF>SP</UF><CNPJ>12ABC34501DE35</CNPJ><dhCons>2026-12-02T06:45:00-03:00</dhCons><cUF>35</cUF><infCad><IE>110042490114</IE><CNPJ>12ABC34501DE35</CNPJ><UF>SP</UF><cSit>1</cSit><indCredNFe>1</indCredNFe><indCredCTe>0</indCredCTe><xNome>EMPRESA TESTE LTDA</xNome><xFant>EMPRESA TESTE</xFant><xRegApur>NORMAL</xRegApur><CNAE>4711302</CNAE><dIniAtiv>2020-01-15</dIniAtiv><dUltSit>2025-05-01</dUltSit><ender><xLgr>RUA TESTE</xLgr><nro>100</nro><xBairro>CENTRO</xBairro><cMun>3550308</cMun><xMun>SAO PAULO</xMun><CEP>01001000</CEP></ender></infCad></infCons>")
            } else if request.contains("<distDFeInt") {
                use base64::{engine::general_purpose::STANDARD, Engine as _};
                let res_nfe = format!(
                    "<resNFe xmlns=\"{NFE_NAMESPACE}\" versao=\"1.01\"><chNFe>35261111222333000181550010000000011123456784</chNFe><CNPJ>12ABC34501DE35</CNPJ><xNome>EMPRESA TESTE LTDA</xNome><IE>110042490114</IE><dhEmi>2026-12-01T10:00:00-03:00</dhEmi><tpNF>1</tpNF><vNF>1500.00</vNF><dhRecbto>2026-12-01T10:05:00-03:00</dhRecbto><nProt>135260000000001</nProt><cSitNFe>1</cSitNFe></resNFe>"
                );
                let gz = STANDARD.encode(acbr_util::gzip(res_nfe.as_bytes()).unwrap());
                return format!(
                    "<s:Envelope xmlns:s=\"{SOAP12_NAMESPACE}\"><s:Body><nfeDistDFeInteresseResponse xmlns=\"http://www.portalfiscal.inf.br/nfe/wsdl/NFeDistribuicaoDFe\"><nfeDistDFeInteresseResult><retDistDFeInt xmlns=\"{NFE_NAMESPACE}\" versao=\"1.01\"><tpAmb>2</tpAmb><verAplic>1.0.0</verAplic><cStat>138</cStat><xMotivo>Documento localizado</xMotivo><dhResp>2026-12-02T10:00:00-03:00</dhResp><ultNSU>000000000000001</ultNSU><maxNSU>000000000000001</maxNSU><loteDistDFeInt><docZip NSU=\"000000000000001\" schema=\"resNFe_v1.01.xsd\">{gz}</docZip></loteDistDFeInt></retDistDFeInt></nfeDistDFeInteresseResult></nfeDistDFeInteresseResponse></s:Body></s:Envelope>"
                );
            } else if request.contains("<consReciNFe") {
                ("retConsReciNFe", "", true, "<cStat>104</cStat><xMotivo>Lote processado</xMotivo><protNFe><infProt><chNFe>35261111222333000181550010000000011234567890</chNFe><cStat>100</cStat><xMotivo>Autorizado</xMotivo><nProt>135260000000001</nProt></infProt></protNFe>")
            } else if request.contains("<consSitNFe") {
                ("retConsSitNFe", "", true, "<cStat>100</cStat><xMotivo>Autorizado</xMotivo><protNFe><infProt><chNFe>35261111222333000181550010000000011234567890</chNFe><cStat>100</cStat><xMotivo>Autorizado</xMotivo><nProt>135260000000002</nProt></infProt></protNFe>")
            } else {
                ("retEnviNFe", "", true, "<cStat>103</cStat><xMotivo>Lote recebido</xMotivo><infRec><nRec>123456789012345</nRec></infRec>")
            };
            let tp_amb_xml = if include_tp_amb {
                "<tpAmb>2</tpAmb>"
            } else {
                ""
            };
            format!(
                "<s:Envelope xmlns:s=\"{SOAP12_NAMESPACE}\"><s:Body><nfeResultMsg><{result_root} xmlns=\"{NFE_NAMESPACE}\"{root_attrs}>{tp_amb_xml}{status_xml}</{result_root}></nfeResultMsg></s:Body></s:Envelope>"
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
    fn registration_query_request_and_response_pass_official_schemas_over_local_mtls() {
        let (client, server) = local_mtls_client();
        let query = NfeRegistrationQuery::by_cnpj("SP", "12ABC34501DE35");
        let result = client.query_registration(&query).unwrap();
        let request = server.join().unwrap();

        assert!(result.has_matches());
        assert_eq!(result.environment, SefazEnvironment::Homologation);
        assert_eq!(result.http_status, 200);
        assert_eq!(result.version.as_deref(), Some("2.00"));
        assert_eq!(result.ver_aplic.as_deref(), Some("SP_NFE_PL009_V4"));
        assert_eq!(result.c_stat.as_deref(), Some("111"));
        assert_eq!(result.uf.as_deref(), Some("SP"));
        assert_eq!(
            result.filter,
            Some(NfeRegistrationFilter::Cnpj("12ABC34501DE35".into()))
        );
        assert_eq!(result.dh_cons.as_deref(), Some("2026-12-02T06:45:00-03:00"));
        assert_eq!(result.c_uf.as_deref(), Some("35"));
        assert_eq!(result.records.len(), 1);
        let rec = &result.records[0];
        assert!(rec.is_enabled());
        assert_eq!(rec.ie, "110042490114");
        assert_eq!(rec.cnpj.as_deref(), Some("12ABC34501DE35"));
        assert_eq!(rec.uf, "SP");
        assert_eq!(rec.ind_cred_nfe, 1);
        assert_eq!(rec.ind_cred_cte, 0);
        assert_eq!(rec.x_nome, "EMPRESA TESTE LTDA");
        assert_eq!(rec.cnae.as_deref(), Some("4711302"));
        assert_eq!(rec.d_ini_ativ.as_deref(), Some("2020-01-15"));
        assert_eq!(
            rec.ender.as_ref().and_then(|e| e.cep.as_deref()),
            Some("01001000")
        );

        assert!(request.contains("application/soap+xml"));
        assert!(request.contains("CadConsultaCadastro4/consultaCadastro"));
        let soap_request = request.split_once("\r\n\r\n").unwrap().1;
        let soap = ua_cryptography_xml_c14n::roxmltree::Document::parse(soap_request).unwrap();
        let envelope = soap.root_element();
        assert!(envelope.has_tag_name((SOAP12_NAMESPACE, "Envelope")));
        let body = envelope.first_element_child().unwrap();
        let message = body.first_element_child().unwrap();
        assert!(message.has_tag_name((
            SefazService::RegistrationQuery.service_namespace().as_str(),
            "nfeDadosMsg"
        )));
        let payload = message.first_element_child().unwrap();
        assert!(payload.has_tag_name((NFE_NAMESPACE, "ConsCad")));
        let request_xml = &soap_request[payload.range()];
        let request_schema = super::super::tests::validate_test_xsd(
            request_xml,
            "ConsultaCadastro_NFe_v2.00/consCad_v2.00.xsd",
        );
        assert!(
            request_schema.status.success(),
            "{}",
            String::from_utf8_lossy(&request_schema.stderr)
        );

        let response_xml = "<retConsCad xmlns=\"http://www.portalfiscal.inf.br/nfe\" versao=\"2.00\"><infCons><verAplic>SP_NFE_PL009_V4</verAplic><cStat>111</cStat><xMotivo>Consulta cadastro com uma ocorrencia</xMotivo><UF>SP</UF><CNPJ>12ABC34501DE35</CNPJ><dhCons>2026-12-02T06:45:00-03:00</dhCons><cUF>35</cUF><infCad><IE>110042490114</IE><CNPJ>12ABC34501DE35</CNPJ><UF>SP</UF><cSit>1</cSit><indCredNFe>1</indCredNFe><indCredCTe>0</indCredCTe><xNome>EMPRESA TESTE LTDA</xNome><xFant>EMPRESA TESTE</xFant><xRegApur>NORMAL</xRegApur><CNAE>4711302</CNAE><dIniAtiv>2020-01-15</dIniAtiv><dUltSit>2025-05-01</dUltSit><ender><xLgr>RUA TESTE</xLgr><nro>100</nro><xBairro>CENTRO</xBairro><cMun>3550308</cMun><xMun>SAO PAULO</xMun><CEP>01001000</CEP></ender></infCad></infCons></retConsCad>";
        let response_schema = super::super::tests::validate_test_xsd(
            response_xml,
            "ConsultaCadastro_NFe_v2.00/retConsCad_v2.00.xsd",
        );
        assert!(
            response_schema.status.success(),
            "{}",
            String::from_utf8_lossy(&response_schema.stderr)
        );

        for valid_query in [
            NfeRegistrationQuery::by_ie("SP", "110042490114"),
            NfeRegistrationQuery::by_cnpj("SU", "11222333000181"),
            NfeRegistrationQuery::by_cpf("RS", "11144477735"),
        ] {
            let xml = valid_query.to_xml().unwrap();
            let check = super::super::tests::validate_test_xsd(
                &xml,
                "ConsultaCadastro_NFe_v2.00/consCad_v2.00.xsd",
            );
            assert!(
                check.status.success(),
                "{}",
                String::from_utf8_lossy(&check.stderr)
            );
        }

        let multi_occurrence = "<retConsCad xmlns=\"http://www.portalfiscal.inf.br/nfe\" versao=\"2.00\"><infCons><verAplic>SVRS2026</verAplic><cStat>112</cStat><xMotivo>Mais de uma ocorrencia</xMotivo><UF>RS</UF><IE>ISENTO</IE><dhCons>2026-12-02T06:45:00Z</dhCons><cUF>43</cUF><infCad><IE>110042490114</IE><CPF>11144477735</CPF><UF>RS</UF><cSit>0</cSit><indCredNFe>4</indCredNFe><indCredCTe>4</indCredCTe><xNome>PRODUTOR RURAL A</xNome><dBaixa>2024-12-31</dBaixa><IEUnica>110042490114</IEUnica><IEAtual>110042490114</IEAtual></infCad><infCad><IE>ISENTO</IE><CNPJ>11222333000181</CNPJ><UF>RS</UF><cSit>1</cSit><indCredNFe>2</indCredNFe><indCredCTe>1</indCredCTe><xNome>FILIAL B</xNome></infCad></infCons></retConsCad>";
        assert!(super::super::tests::validate_test_xsd(
            multi_occurrence,
            "ConsultaCadastro_NFe_v2.00/retConsCad_v2.00.xsd",
        )
        .status
        .success());
        let multi_resp = SefazResponse {
            environment: SefazEnvironment::Production,
            status: 200,
            body: format!(
                "<s:Envelope xmlns:s=\"{SOAP12_NAMESPACE}\"><s:Body><consultaCadastro4Result xmlns=\"http://www.portalfiscal.inf.br/nfe/wsdl/CadConsultaCadastro4\">{}</consultaCadastro4Result></s:Body></s:Envelope>",
                xml_escape(multi_occurrence)
            ),
        };
        let parsed_multi = multi_resp.parse_registration_query().unwrap();
        assert!(parsed_multi.has_matches());
        assert_eq!(parsed_multi.records.len(), 2);
        assert!(!parsed_multi.records[0].is_enabled());
        assert!(parsed_multi.records[1].is_enabled());
        let generic = multi_resp.parse(SefazService::RegistrationQuery).unwrap();
        assert_eq!(generic.c_stat.as_deref(), Some("112"));
    }

    #[test]
    fn registration_query_rejects_invalid_inputs_and_malformed_responses() {
        for invalid_query in [
            NfeRegistrationQuery::by_cnpj("XX", "11222333000181"),
            NfeRegistrationQuery::by_cnpj("SP", "11222333000182"),
            NfeRegistrationQuery::by_cnpj("SP", "12ABC34501DE36"),
            NfeRegistrationQuery::by_cnpj("SP", "11.222.333/0001-81"),
            NfeRegistrationQuery::by_cpf("SP", "11144477736"),
            NfeRegistrationQuery::by_cpf("SP", "111.444.777-35"),
            NfeRegistrationQuery::by_ie("SP", "110042490115"),
            NfeRegistrationQuery::by_ie("SP", "ISENTO"),
            NfeRegistrationQuery::by_ie("SU", "123456789"),
        ] {
            assert_eq!(
                invalid_query.to_xml(),
                Err(NfeError::InvalidSefazRequest),
                "expected rejection for {invalid_query:?}"
            );
        }

        let bad_request_xsd = super::super::tests::validate_test_xsd(
            "<ConsCad xmlns=\"http://www.portalfiscal.inf.br/nfe\" versao=\"2.00\"><infCons><xServ>CONS-CAD</xServ><UF>XX</UF><CNPJ>11222333000181</CNPJ></infCons></ConsCad>",
            "ConsultaCadastro_NFe_v2.00/consCad_v2.00.xsd",
        );
        assert!(!bad_request_xsd.status.success());

        let (not_found_client, not_found_server) = local_mtls_client_with_responder(|_| {
            format!(
                "<s:Envelope xmlns:s=\"{SOAP12_NAMESPACE}\"><s:Body><nfeResultMsg><retConsCad xmlns=\"{NFE_NAMESPACE}\" versao=\"2.00\"><infCons><verAplic>SP_NFE</verAplic><cStat>259</cStat><xMotivo>CNPJ nao cadastrado</xMotivo><UF>SP</UF><CNPJ>11222333000181</CNPJ><dhCons>2026-12-02T06:45:00-03:00</dhCons><cUF>35</cUF></infCons></retConsCad></nfeResultMsg></s:Body></s:Envelope>"
            )
        });
        let not_found = not_found_client
            .query_registration(&NfeRegistrationQuery::by_cnpj("SP", "11222333000181"))
            .unwrap();
        let _ = not_found_server.join().unwrap();
        assert!(!not_found.has_matches());
        assert_eq!(not_found.c_stat.as_deref(), Some("259"));
        assert!(not_found.records.is_empty());

        let (fault_client, fault_server) = local_mtls_client_with_responder(|_| {
            format!(
                "<s:Envelope xmlns:s=\"{SOAP12_NAMESPACE}\"><s:Body><s:Fault><s:Code><s:Value>s:Receiver</s:Value></s:Code><s:Reason><s:Text xml:lang=\"pt\">Erro interno</s:Text></s:Reason></s:Fault></s:Body></s:Envelope>"
            )
        });
        let fault = fault_client
            .query_registration(&NfeRegistrationQuery::by_cnpj("SP", "11222333000181"))
            .unwrap();
        let _ = fault_server.join().unwrap();
        assert!(!fault.has_matches());
        assert_eq!(
            fault.soap_fault.as_ref().and_then(|f| f.reason.as_deref()),
            Some("Erro interno")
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
            format!("<retConsCad xmlns=\"{NFE_NAMESPACE}\" versao=\"4.00\"><infCons><verAplic>SP</verAplic><cStat>259</cStat><xMotivo>Nao</xMotivo><UF>SP</UF><CNPJ>11222333000181</CNPJ><dhCons>2026-12-02T06:45:00-03:00</dhCons><cUF>35</cUF></infCons></retConsCad>"),
            format!("<retConsCad xmlns=\"urn:attacker\" versao=\"2.00\"><infCons><verAplic>SP</verAplic><cStat>259</cStat><xMotivo>Nao</xMotivo><UF>SP</UF><CNPJ>11222333000181</CNPJ><dhCons>2026-12-02T06:45:00-03:00</dhCons><cUF>35</cUF></infCons></retConsCad>"),
            format!("<retConsCad xmlns=\"{NFE_NAMESPACE}\" versao=\"2.00\"><infCons><verAplic>SP</verAplic><cStat>25</cStat><xMotivo>Nao</xMotivo><UF>SP</UF><CNPJ>11222333000181</CNPJ><dhCons>2026-12-02T06:45:00-03:00</dhCons><cUF>35</cUF></infCons></retConsCad>"),
            format!("<retConsCad xmlns=\"{NFE_NAMESPACE}\" versao=\"2.00\"><infCons><verAplic>SP</verAplic><cStat>259</cStat><xMotivo>Nao</xMotivo><UF>SP</UF><CNPJ>11222333000181</CNPJ><CPF>11144477735</CPF><dhCons>2026-12-02T06:45:00-03:00</dhCons><cUF>35</cUF></infCons></retConsCad>"),
            format!("<retConsCad xmlns=\"{NFE_NAMESPACE}\" versao=\"2.00\"><infCons><verAplic>SP</verAplic><cStat>259</cStat><xMotivo>Nao</xMotivo><UF>SP</UF><CNPJ>11222333000181</CNPJ><dhCons>2026-02-30T06:45:00-03:00</dhCons><cUF>35</cUF></infCons></retConsCad>"),
            format!("<retConsCad xmlns=\"{NFE_NAMESPACE}\" versao=\"2.00\"><infCons><verAplic>SP</verAplic><cStat>111</cStat><xMotivo>Ok</xMotivo><UF>SP</UF><CNPJ>11222333000181</CNPJ><dhCons>2026-12-02T06:45:00-03:00</dhCons><cUF>35</cUF><infCad><IE>110042490114</IE><CNPJ>11222333000181</CNPJ><UF>SU</UF><cSit>1</cSit><indCredNFe>1</indCredNFe><indCredCTe>0</indCredCTe><xNome>TESTE</xNome></infCad></infCons></retConsCad>"),
            format!("<retConsCad xmlns=\"{NFE_NAMESPACE}\" versao=\"2.00\"><infCons><verAplic>SP</verAplic><cStat>111</cStat><xMotivo>Ok</xMotivo><UF>SP</UF><CNPJ>11222333000181</CNPJ><dhCons>2026-12-02T06:45:00-03:00</dhCons><cUF>35</cUF><infCad><IE>110042490114</IE><CNPJ>11222333000181</CNPJ><UF>SP</UF><cSit>9</cSit><indCredNFe>1</indCredNFe><indCredCTe>0</indCredCTe><xNome>TESTE</xNome></infCad></infCons></retConsCad>"),
            format!("<retConsCad xmlns=\"{NFE_NAMESPACE}\" versao=\"2.00\"><infCons><verAplic>SP</verAplic><cStat>111</cStat><xMotivo>Ok</xMotivo><UF>SP</UF><CNPJ>11222333000181</CNPJ><dhCons>2026-12-02T06:45:00-03:00</dhCons><cUF>35</cUF><infCad><IE>110042490114</IE><CNPJ>11222333000181</CNPJ><UF>SP</UF><cSit>1</cSit><indCredNFe>5</indCredNFe><indCredCTe>0</indCredCTe><xNome>TESTE</xNome></infCad></infCons></retConsCad>"),
            format!("<retConsCad xmlns=\"{NFE_NAMESPACE}\" versao=\"2.00\"><infCons><verAplic>SP</verAplic><cStat>111</cStat><xMotivo>Ok</xMotivo><UF>SP</UF><CNPJ>11222333000181</CNPJ><dhCons>2026-12-02T06:45:00-03:00</dhCons><cUF>35</cUF><infCad><IE>110042490114</IE><CNPJ>11222333000181</CNPJ><UF>SP</UF><cSit>1</cSit><indCredNFe>1</indCredNFe><indCredCTe>0</indCredCTe><xNome>TESTE</xNome><dIniAtiv>2026-02-30</dIniAtiv></infCad></infCons></retConsCad>"),
            format!("<retConsCad xmlns=\"{NFE_NAMESPACE}\" versao=\"2.00\"><infCons><verAplic>SP</verAplic><cStat>111</cStat><xMotivo>Ok</xMotivo><UF>SP</UF><CNPJ>11222333000181</CNPJ><dhCons>2026-12-02T06:45:00-03:00</dhCons><cUF>35</cUF><infCad><IE>110042490114</IE><CNPJ>11222333000181</CNPJ><UF>SP</UF><cSit>1</cSit><indCredNFe>1</indCredNFe><indCredCTe>0</indCredCTe><xNome>TESTE</xNome><ender><CEP>123</CEP></ender></infCad></infCons></retConsCad>"),
        ] {
            assert_eq!(
                wrap(&bad_payload).parse_registration_query(),
                Err(NfeError::InvalidSefazResponse),
                "expected rejection for payload={bad_payload}"
            );
        }
    }

    #[test]
    fn dist_dfe_request_and_response_pass_official_schemas_over_local_mtls() {
        use base64::{engine::general_purpose::STANDARD, Engine as _};
        let (client, server) = local_mtls_client();
        let query = NfeDistDfeQuery::from_last_nsu(
            Some("35".into()),
            NfeDistDfeActor::Cnpj("12ABC34501DE35".into()),
            "000000000000000",
        );
        let result = client.distribute_dfe(&query).unwrap();
        let request = server.join().unwrap();

        assert!(result.has_documents());
        assert!(!result.is_empty_result());
        assert_eq!(result.environment, SefazEnvironment::Homologation);
        assert_eq!(result.http_status, 200);
        assert_eq!(result.version.as_deref(), Some("1.01"));
        assert_eq!(result.tp_amb.as_deref(), Some("2"));
        assert_eq!(result.ver_aplic.as_deref(), Some("1.0.0"));
        assert_eq!(result.c_stat.as_deref(), Some("138"));
        assert_eq!(result.ult_nsu.as_deref(), Some("000000000000001"));
        assert_eq!(result.max_nsu.as_deref(), Some("000000000000001"));
        assert_eq!(result.documents.len(), 1);
        let doc = &result.documents[0];
        assert_eq!(doc.nsu.as_deref(), Some("000000000000001"));
        assert_eq!(doc.schema, "resNFe_v1.01.xsd");
        assert!(doc.xml.contains("<resNFe"));
        assert!(doc.xml.contains("<CNPJ>12ABC34501DE35</CNPJ>"));

        let res_nfe_schema = super::super::tests::validate_test_xsd(
            &doc.xml,
            "DistribuicaoDFe_NFe_v1.04/resNFe_v1.01.xsd",
        );
        assert!(
            res_nfe_schema.status.success(),
            "{}",
            String::from_utf8_lossy(&res_nfe_schema.stderr)
        );

        assert!(request.contains("application/soap+xml"));
        assert!(request.contains("NFeDistribuicaoDFe/nfeDistDFeInteresse"));
        let soap_request = request.split_once("\r\n\r\n").unwrap().1;
        let soap = ua_cryptography_xml_c14n::roxmltree::Document::parse(soap_request).unwrap();
        let envelope = soap.root_element();
        assert!(envelope.has_tag_name((SOAP12_NAMESPACE, "Envelope")));
        let body = envelope.first_element_child().unwrap();
        let op_wrapper = body.first_element_child().unwrap();
        assert!(op_wrapper.has_tag_name((
            SefazService::DfeDistribution.service_namespace().as_str(),
            "nfeDistDFeInteresse"
        )));
        let dados_msg = op_wrapper.first_element_child().unwrap();
        assert!(dados_msg.has_tag_name((
            SefazService::DfeDistribution.service_namespace().as_str(),
            "nfeDadosMsg"
        )));
        let payload = dados_msg.first_element_child().unwrap();
        assert!(payload.has_tag_name((NFE_NAMESPACE, "distDFeInt")));
        let request_xml = &soap_request[payload.range()];
        let request_schema = super::super::tests::validate_test_xsd(
            request_xml,
            "DistribuicaoDFe_NFe_v1.04/distDFeInt_v1.01.xsd",
        );
        assert!(
            request_schema.status.success(),
            "{}",
            String::from_utf8_lossy(&request_schema.stderr)
        );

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
        for valid_q in [
            NfeDistDfeQuery::by_nsu(
                None,
                NfeDistDfeActor::Cpf("11144477735".into()),
                "000000000000042",
            ),
            NfeDistDfeQuery::by_access_key(
                Some("35".into()),
                NfeDistDfeActor::Cnpj("11222333000181".into()),
                access_key.clone(),
            ),
        ] {
            let xml = valid_q.to_xml(SefazEnvironment::Production).unwrap();
            let check = super::super::tests::validate_test_xsd(
                &xml,
                "DistribuicaoDFe_NFe_v1.04/distDFeInt_v1.01.xsd",
            );
            assert!(
                check.status.success(),
                "{}",
                String::from_utf8_lossy(&check.stderr)
            );
        }

        let res_evento = format!(
            "<resEvento xmlns=\"{NFE_NAMESPACE}\" versao=\"1.01\"><cOrgao>91</cOrgao><CNPJ>12ABC34501DE35</CNPJ><chNFe>{access_key}</chNFe><dhEvento>2026-12-01T12:00:00-03:00</dhEvento><tpEvento>210210</tpEvento><nSeqEvento>1</nSeqEvento><xEvento>Ciencia da Operacao</xEvento><dhRecbto>2026-12-01T12:00:05-03:00</dhRecbto><nProt>891260000000001</nProt></resEvento>"
        );
        assert!(super::super::tests::validate_test_xsd(
            &res_evento,
            "DistribuicaoDFe_NFe_v1.04/resEvento_v1.01.xsd",
        )
        .status
        .success());
        let gz_ev = STANDARD.encode(acbr_util::gzip(res_evento.as_bytes()).unwrap());
        let ret_xml = format!(
            "<retDistDFeInt xmlns=\"{NFE_NAMESPACE}\" versao=\"1.01\"><tpAmb>1</tpAmb><verAplic>1.0.0</verAplic><cStat>138</cStat><xMotivo>Documento localizado</xMotivo><dhResp>2026-12-02T10:00:00-03:00</dhResp><ultNSU>000000000000005</ultNSU><maxNSU>000000000000005</maxNSU><loteDistDFeInt><docZip NSU=\"000000000000005\" schema=\"resEvento_v1.01.xsd\">{gz_ev}</docZip></loteDistDFeInt></retDistDFeInt>"
        );
        assert!(super::super::tests::validate_test_xsd(
            &ret_xml,
            "DistribuicaoDFe_NFe_v1.04/retDistDFeInt_v1.01.xsd",
        )
        .status
        .success());
        let embedded_resp = SefazResponse {
            environment: SefazEnvironment::Production,
            status: 200,
            body: format!(
                "<s:Envelope xmlns:s=\"{SOAP12_NAMESPACE}\"><s:Body><nfeDistDFeInteresseResult xmlns=\"http://www.portalfiscal.inf.br/nfe/wsdl/NFeDistribuicaoDFe\">{}</nfeDistDFeInteresseResult></s:Body></s:Envelope>",
                xml_escape(&ret_xml)
            ),
        };
        let parsed = embedded_resp.parse_dist_dfe().unwrap();
        assert!(parsed.has_documents());
        assert_eq!(parsed.documents[0].schema, "resEvento_v1.01.xsd");
        assert!(parsed.documents[0].xml.contains("Ciencia da Operacao"));
        let generic = embedded_resp.parse(SefazService::DfeDistribution).unwrap();
        assert_eq!(generic.c_stat.as_deref(), Some("138"));
    }

    #[test]
    fn dist_dfe_rejects_invalid_inputs_and_malformed_or_mismatched_responses() {
        use base64::{engine::general_purpose::STANDARD, Engine as _};
        let valid_key = crate::util::gerar_chave_acesso(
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
        for invalid in [
            NfeDistDfeQuery::from_last_nsu(
                Some("91".into()),
                NfeDistDfeActor::Cnpj("11222333000181".into()),
                "000000000000000",
            ),
            NfeDistDfeQuery::from_last_nsu(
                None,
                NfeDistDfeActor::Cnpj("11222333000182".into()),
                "000000000000000",
            ),
            NfeDistDfeQuery::from_last_nsu(
                None,
                NfeDistDfeActor::Cnpj("12ABC34501DE36".into()),
                "000000000000000",
            ),
            NfeDistDfeQuery::from_last_nsu(
                None,
                NfeDistDfeActor::Cpf("11144477736".into()),
                "000000000000000",
            ),
            NfeDistDfeQuery::from_last_nsu(
                None,
                NfeDistDfeActor::Cnpj("11222333000181".into()),
                "123",
            ),
            NfeDistDfeQuery::by_nsu(
                None,
                NfeDistDfeActor::Cnpj("11222333000181".into()),
                "00000000000000A",
            ),
            NfeDistDfeQuery::by_access_key(
                None,
                NfeDistDfeActor::Cnpj("11222333000181".into()),
                format!("{}0", &valid_key[..43]),
            ),
        ] {
            assert_eq!(
                invalid.to_xml(SefazEnvironment::Homologation),
                Err(NfeError::InvalidSefazRequest),
                "expected rejection for {invalid:?}"
            );
        }

        let (empty_client, empty_server) = local_mtls_client_with_responder(|_| {
            format!(
                "<s:Envelope xmlns:s=\"{SOAP12_NAMESPACE}\"><s:Body><nfeDistDFeInteresseResult><retDistDFeInt xmlns=\"{NFE_NAMESPACE}\" versao=\"1.01\"><tpAmb>2</tpAmb><verAplic>1.0.0</verAplic><cStat>137</cStat><xMotivo>Nenhum documento localizado</xMotivo><dhResp>2026-12-02T10:00:00-03:00</dhResp><ultNSU>000000000000010</ultNSU><maxNSU>000000000000010</maxNSU></retDistDFeInt></nfeDistDFeInteresseResult></s:Body></s:Envelope>"
            )
        });
        let empty = empty_client
            .distribute_dfe(&NfeDistDfeQuery::from_last_nsu(
                None,
                NfeDistDfeActor::Cnpj("11222333000181".into()),
                "000000000000010",
            ))
            .unwrap();
        let _ = empty_server.join().unwrap();
        assert!(empty.is_empty_result());
        assert!(!empty.has_documents());
        assert!(empty.documents.is_empty());

        let (mismatch_client, mismatch_server) = local_mtls_client_with_responder(|_| {
            format!(
                "<s:Envelope xmlns:s=\"{SOAP12_NAMESPACE}\"><s:Body><nfeDistDFeInteresseResult><retDistDFeInt xmlns=\"{NFE_NAMESPACE}\" versao=\"1.01\"><tpAmb>1</tpAmb><verAplic>1.0.0</verAplic><cStat>137</cStat><xMotivo>Nenhum documento localizado</xMotivo><dhResp>2026-12-02T10:00:00-03:00</dhResp><ultNSU>000000000000010</ultNSU><maxNSU>000000000000010</maxNSU></retDistDFeInt></nfeDistDFeInteresseResult></s:Body></s:Envelope>"
            )
        });
        assert_eq!(
            mismatch_client.distribute_dfe(&NfeDistDfeQuery::from_last_nsu(
                None,
                NfeDistDfeActor::Cnpj("11222333000181".into()),
                "000000000000010",
            )),
            Err(NfeError::SefazEnvironmentMismatch)
        );
        let _ = mismatch_server.join().unwrap();

        let (fault_client, fault_server) = local_mtls_client_with_responder(|_| {
            format!(
                "<s:Envelope xmlns:s=\"{SOAP12_NAMESPACE}\"><s:Body><s:Fault><s:Code><s:Value>s:Receiver</s:Value></s:Code><s:Reason><s:Text xml:lang=\"pt\">Indisponivel</s:Text></s:Reason></s:Fault></s:Body></s:Envelope>"
            )
        });
        let fault = fault_client
            .distribute_dfe(&NfeDistDfeQuery::from_last_nsu(
                None,
                NfeDistDfeActor::Cnpj("11222333000181".into()),
                "000000000000010",
            ))
            .unwrap();
        let _ = fault_server.join().unwrap();
        assert!(!fault.has_documents());
        assert_eq!(
            fault.soap_fault.as_ref().and_then(|f| f.reason.as_deref()),
            Some("Indisponivel")
        );

        let wrap = |inner: &str| {
            SefazResponse {
            environment: SefazEnvironment::Homologation,
            status: 200,
            body: format!(
                "<s:Envelope xmlns:s=\"{SOAP12_NAMESPACE}\"><s:Body><nfeDistDFeInteresseResult>{inner}</nfeDistDFeInteresseResult></s:Body></s:Envelope>"
            ),
        }
        };
        let gz_not_xml = STANDARD.encode(acbr_util::gzip(b"not xml at all").unwrap());
        let gz_non_utf8 = STANDARD.encode(acbr_util::gzip(&[0xff, 0xfe, 0xfd]).unwrap());
        let not_gzip = STANDARD.encode(b"plain text not gzip");
        for bad_payload in [
            format!("<retDistDFeInt xmlns=\"{NFE_NAMESPACE}\" versao=\"1.00\"><tpAmb>2</tpAmb><verAplic>1.0</verAplic><cStat>137</cStat><xMotivo>Ok</xMotivo><dhResp>2026-12-02T10:00:00-03:00</dhResp><ultNSU>000000000000000</ultNSU><maxNSU>000000000000000</maxNSU></retDistDFeInt>"),
            format!("<retDistDFeInt xmlns=\"urn:attacker\" versao=\"1.01\"><tpAmb>2</tpAmb><verAplic>1.0</verAplic><cStat>137</cStat><xMotivo>Ok</xMotivo><dhResp>2026-12-02T10:00:00-03:00</dhResp><ultNSU>000000000000000</ultNSU><maxNSU>000000000000000</maxNSU></retDistDFeInt>"),
            format!("<retDistDFeInt xmlns=\"{NFE_NAMESPACE}\" versao=\"1.01\"><tpAmb>2</tpAmb><verAplic>1.0</verAplic><cStat>137</cStat><xMotivo>Ok</xMotivo><dhResp>2026-12-02T10:00:00-03:00</dhResp><ultNSU>123</ultNSU><maxNSU>000000000000000</maxNSU></retDistDFeInt>"),
            format!("<retDistDFeInt xmlns=\"{NFE_NAMESPACE}\" versao=\"1.01\"><tpAmb>2</tpAmb><verAplic>1.0</verAplic><cStat>138</cStat><xMotivo>Ok</xMotivo><dhResp>2026-12-02T10:00:00-03:00</dhResp><ultNSU>000000000000000</ultNSU><maxNSU>000000000000000</maxNSU><loteDistDFeInt/></retDistDFeInt>"),
            format!("<retDistDFeInt xmlns=\"{NFE_NAMESPACE}\" versao=\"1.01\"><tpAmb>2</tpAmb><verAplic>1.0</verAplic><cStat>138</cStat><xMotivo>Ok</xMotivo><dhResp>2026-12-02T10:00:00-03:00</dhResp><ultNSU>000000000000000</ultNSU><maxNSU>000000000000000</maxNSU><loteDistDFeInt><docZip NSU=\"000000000000001\" schema=\"resNFe_v1.01.xsd\">!!!not-base64!!!</docZip></loteDistDFeInt></retDistDFeInt>"),
            format!("<retDistDFeInt xmlns=\"{NFE_NAMESPACE}\" versao=\"1.01\"><tpAmb>2</tpAmb><verAplic>1.0</verAplic><cStat>138</cStat><xMotivo>Ok</xMotivo><dhResp>2026-12-02T10:00:00-03:00</dhResp><ultNSU>000000000000000</ultNSU><maxNSU>000000000000000</maxNSU><loteDistDFeInt><docZip NSU=\"000000000000001\" schema=\"resNFe_v1.01.xsd\">{not_gzip}</docZip></loteDistDFeInt></retDistDFeInt>"),
            format!("<retDistDFeInt xmlns=\"{NFE_NAMESPACE}\" versao=\"1.01\"><tpAmb>2</tpAmb><verAplic>1.0</verAplic><cStat>138</cStat><xMotivo>Ok</xMotivo><dhResp>2026-12-02T10:00:00-03:00</dhResp><ultNSU>000000000000000</ultNSU><maxNSU>000000000000000</maxNSU><loteDistDFeInt><docZip NSU=\"000000000000001\" schema=\"resNFe_v1.01.xsd\">{gz_non_utf8}</docZip></loteDistDFeInt></retDistDFeInt>"),
            format!("<retDistDFeInt xmlns=\"{NFE_NAMESPACE}\" versao=\"1.01\"><tpAmb>2</tpAmb><verAplic>1.0</verAplic><cStat>138</cStat><xMotivo>Ok</xMotivo><dhResp>2026-12-02T10:00:00-03:00</dhResp><ultNSU>000000000000000</ultNSU><maxNSU>000000000000000</maxNSU><loteDistDFeInt><docZip NSU=\"000000000000001\" schema=\"resNFe_v1.01.xsd\">{gz_not_xml}</docZip></loteDistDFeInt></retDistDFeInt>"),
            format!("<retDistDFeInt xmlns=\"{NFE_NAMESPACE}\" versao=\"1.01\"><tpAmb>2</tpAmb><verAplic>1.0</verAplic><cStat>138</cStat><xMotivo>Ok</xMotivo><dhResp>2026-12-02T10:00:00-03:00</dhResp><ultNSU>000000000000000</ultNSU><maxNSU>000000000000000</maxNSU><loteDistDFeInt><docZip NSU=\"bad\" schema=\"resNFe_v1.01.xsd\">{gz_not_xml}</docZip></loteDistDFeInt></retDistDFeInt>"),
        ] {
            assert_eq!(
                wrap(&bad_payload).parse_dist_dfe(),
                Err(NfeError::InvalidSefazResponse),
                "expected rejection for payload={bad_payload}"
            );
        }
    }

    #[test]
    fn correction_letter_is_signed_validated_and_processed_over_local_mtls() {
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
        let ret_xml = format!(
            "<retEnvEvento xmlns=\"{NFE_NAMESPACE}\" versao=\"1.00\"><idLote>000000000000002</idLote><tpAmb>2</tpAmb><verAplic>SVRS2026</verAplic><cOrgao>35</cOrgao><cStat>128</cStat><xMotivo>Lote de Evento Processado</xMotivo><retEvento versao=\"1.00\"><infEvento><tpAmb>2</tpAmb><verAplic>SVRS2026</verAplic><cOrgao>35</cOrgao><cStat>135</cStat><xMotivo>Evento registrado e vinculado a NF-e</xMotivo><chNFe>{access_key}</chNFe><tpEvento>110110</tpEvento><xEvento>Carta de Correcao registrada</xEvento><nSeqEvento>2</nSeqEvento><dhRegEvento>2026-12-02T11:00:00-03:00</dhRegEvento><nProt>135260000000009</nProt></infEvento></retEvento></retEnvEvento>"
        );
        for (schema, xml) in [
            (
                "Evento_NFe_PL_010d_v1.03/retEnvEvento_v1.00.xsd",
                ret_xml.as_str(),
            ),
            ("Evento_CCe_PL_v1.01/retEnvCCe_v1.00.xsd", ret_xml.as_str()),
        ] {
            let res = super::super::tests::validate_test_xsd(xml, schema);
            assert!(
                res.status.success(),
                "{schema}: {}",
                String::from_utf8_lossy(&res.stderr)
            );
        }

        let ret_clone = ret_xml.clone();
        let (client, server) = local_mtls_client_with_responder(move |_| {
            format!(
                "<s:Envelope xmlns:s=\"{SOAP12_NAMESPACE}\"><s:Body><nfeResultMsg>{ret_clone}</nfeResultMsg></s:Body></s:Envelope>"
            )
        });
        let letter = NfeCorrectionLetter {
            c_uf: "35".into(),
            author: NfeEventAuthor::Cnpj("11222333000262".into()),
            access_key: access_key.clone(),
            sequence: 2,
            occurred_at: "2026-12-02T10:59:00-03:00".into(),
            correction: "Correcao do endereco de entrega para Rua Nova 200".into(),
        };
        let result = client
            .send_correction_letter("000000000000002", &letter)
            .unwrap();
        let request = server.join().unwrap();

        assert!(result.is_batch_processed());
        assert_eq!(result.batch_id.as_deref(), Some("000000000000002"));
        let item = result.first_item().unwrap();
        assert!(item.is_registered());
        assert_eq!(item.tp_evento.as_deref(), Some("110110"));
        assert_eq!(item.sequence, Some(2));
        assert_eq!(item.protocol.as_deref(), Some("135260000000009"));
        assert!(request.contains("NFeRecepcaoEvento4/nfeRecepcaoEvento"));
        assert!(request.contains("<tpEvento>110110</tpEvento>"));
        assert!(request.contains("<nSeqEvento>2</nSeqEvento>"));
        assert!(request.contains("<descEvento>Carta de Correcao</descEvento>"));
        assert!(request.contains("<xCondUso>A Carta de Correcao e disciplinada"));

        let soap_request = request.split_once("\r\n\r\n").unwrap().1;
        let soap = ua_cryptography_xml_c14n::roxmltree::Document::parse(soap_request).unwrap();
        let batch = soap
            .root_element()
            .first_element_child()
            .unwrap()
            .first_element_child()
            .unwrap()
            .first_element_child()
            .unwrap();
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
        let standalone_event = with_namespace(event);
        let standalone_detail = with_namespace(detail);
        for (schema, xml) in [
            ("Evento_CCe_PL_v1.01/envCCe_v1.00.xsd", batch_xml),
            (
                "Evento_CCe_PL_v1.01/CCe_v1.00.xsd",
                standalone_event.as_str(),
            ),
            (
                "Evento_CCe_PL_v1.01/e110110_v1.00.xsd",
                standalone_detail.as_str(),
            ),
        ] {
            let schema_result = super::super::tests::validate_test_xsd(xml, schema);
            assert!(
                schema_result.status.success(),
                "{schema}: {}",
                String::from_utf8_lossy(&schema_result.stderr)
            );
        }

        for xml in [batch_xml, soap_request] {
            let (valid, output) = independent_event_signature_check(xml);
            assert!(valid, "independent verifier: {output}");
        }

        let tampered_xml = batch_xml.replace("Rua Nova 200", "Rua Alterada 999");
        assert!(super::super::tests::validate_test_xsd(
            &tampered_xml,
            "Evento_CCe_PL_v1.01/envCCe_v1.00.xsd",
        )
        .status
        .success());
        assert!(!independent_event_signature_check(&tampered_xml).0);

        // NF-e emitida por produtor rural pessoa física (série 910) assinada com CPF
        let cpf_key = crate::util::gerar_chave_acesso(
            35,
            "2611",
            "00052998224725",
            55,
            910,
            1,
            1,
            12345678,
            None,
        )
        .unwrap();
        let cpf_letter = NfeCorrectionLetter {
            c_uf: "35".into(),
            author: NfeEventAuthor::Cpf("52998224725".into()),
            access_key: cpf_key,
            sequence: 20,
            occurred_at: "2026-12-02T10:59:00-03:00".into(),
            correction: "Ajuste de observacao complementar do produtor".into(),
        };
        let cpf_unsigned = cpf_letter
            .to_xml(SefazEnvironment::Homologation, "10")
            .unwrap();
        assert!(cpf_unsigned.contains("<CPF>52998224725</CPF>"));
        assert!(cpf_unsigned.contains("<nSeqEvento>20</nSeqEvento>"));
        let identity = A1Identity::from_pkcs12_der(TEST_P12, TEST_PASSWORD).unwrap();
        let cpf_signed = super::super::signature::sign_xml_fragment(
            &cpf_unsigned,
            "infEvento",
            &cpf_letter.event_id(),
            &identity.signing_key,
            &identity.certificate_der,
        )
        .unwrap();
        let cpf_xsd = super::super::tests::validate_test_xsd(
            &cpf_signed,
            "Evento_CCe_PL_v1.01/envCCe_v1.00.xsd",
        );
        assert!(
            cpf_xsd.status.success(),
            "{}",
            String::from_utf8_lossy(&cpf_xsd.stderr)
        );
    }

    #[test]
    fn correction_letter_rejects_invalid_contracts() {
        let nfe_key = crate::util::gerar_chave_acesso(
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
        let nfce_key = crate::util::gerar_chave_acesso(
            35,
            "2611",
            "11222333000181",
            65,
            1,
            1,
            1,
            12345678,
            None,
        )
        .unwrap();
        let valid = NfeCorrectionLetter {
            c_uf: "35".into(),
            author: NfeEventAuthor::Cnpj("11222333000181".into()),
            access_key: nfe_key.clone(),
            sequence: 1,
            occurred_at: "2026-12-02T10:59:00-03:00".into(),
            correction: "Correcao valida de dados adicionais".into(),
        };
        assert!(valid.to_xml(SefazEnvironment::Homologation, "1").is_ok());

        for mut invalid in [
            NfeCorrectionLetter {
                access_key: nfce_key,
                ..valid.clone()
            },
            NfeCorrectionLetter {
                c_uf: "33".into(),
                ..valid.clone()
            },
            NfeCorrectionLetter {
                author: NfeEventAuthor::Cnpj("99888777000100".into()),
                ..valid.clone()
            },
            NfeCorrectionLetter {
                author: NfeEventAuthor::Cpf("52998224725".into()),
                ..valid.clone()
            },
            NfeCorrectionLetter {
                sequence: 0,
                ..valid.clone()
            },
            NfeCorrectionLetter {
                sequence: 21,
                ..valid.clone()
            },
            NfeCorrectionLetter {
                correction: "curta".into(),
                ..valid.clone()
            },
            NfeCorrectionLetter {
                correction: "a".repeat(1001),
                ..valid.clone()
            },
            NfeCorrectionLetter {
                correction: " Correcao com espaco inicial".into(),
                ..valid.clone()
            },
            NfeCorrectionLetter {
                correction: "Correcao com simbolo invalido ✓".into(),
                ..valid.clone()
            },
            NfeCorrectionLetter {
                occurred_at: "2026-12-02T10:59:00Z".into(),
                ..valid.clone()
            },
        ] {
            assert_eq!(
                invalid.to_xml(SefazEnvironment::Homologation, "1"),
                Err(NfeError::InvalidSefazRequest)
            );
            invalid.sequence = 1;
        }
        assert_eq!(
            valid.to_xml(SefazEnvironment::Homologation, "bad"),
            Err(NfeError::InvalidSefazRequest)
        );
    }

    #[test]
    fn manifestation_all_kinds_are_signed_validated_and_processed_over_local_mtls() {
        let issuer_key = crate::util::gerar_chave_acesso(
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
        let identity = A1Identity::from_pkcs12_der(TEST_P12, TEST_PASSWORD).unwrap();

        let cases = [
            (
                NfeManifestationKind::Confirmation,
                NfeEventAuthor::Cnpj("99888777000100".into()),
                1u8,
                None,
                "e210200_v1.00.xsd",
                "Confirmacao da Operacao registrada",
            ),
            (
                NfeManifestationKind::Awareness,
                NfeEventAuthor::Cpf("52998224725".into()),
                1u8,
                None,
                "e210210_v1.00.xsd",
                "Ciencia da Operacao registrada",
            ),
            (
                NfeManifestationKind::UnknownOperation,
                NfeEventAuthor::Cnpj("99888777000100".into()),
                1u8,
                None,
                "e210220_v1.00.xsd",
                "Desconhecimento da Operacao registrada",
            ),
            (
                NfeManifestationKind::UnknownOperation,
                NfeEventAuthor::Cnpj("99888777000100".into()),
                2u8,
                Some("Destinatario desconhece a operacao comercial"),
                "e210220_v1.00.xsd",
                "Desconhecimento da Operacao registrada",
            ),
            (
                NfeManifestationKind::OperationNotPerformed,
                NfeEventAuthor::Cnpj("99888777000100".into()),
                2u8,
                Some("Mercadoria recusada no ato da entrega por divergencia"),
                "e210240_v1.00.xsd",
                "Operacao nao Realizada registrada",
            ),
        ];

        for (kind, author, sequence, justification, detail_xsd, x_evento) in cases {
            let manifestation = NfeRecipientManifestation {
                kind,
                author,
                access_key: issuer_key.clone(),
                sequence,
                occurred_at: "2026-12-02T11:10:00-03:00".into(),
                justification: justification.map(str::to_owned),
            };
            let unsigned = manifestation
                .to_xml(SefazEnvironment::Homologation, "15")
                .unwrap();
            let signed = super::super::signature::sign_xml_fragment(
                &unsigned,
                "infEvento",
                &manifestation.event_id(),
                &identity.signing_key,
                &identity.certificate_der,
            )
            .unwrap();
            let doc = ua_cryptography_xml_c14n::roxmltree::Document::parse(&signed).unwrap();
            let event = doc
                .root_element()
                .children()
                .find(|n| n.has_tag_name((NFE_NAMESPACE, "evento")))
                .unwrap();
            let detail = event
                .descendants()
                .find(|n| n.has_tag_name((NFE_NAMESPACE, "detEvento")))
                .unwrap();
            let with_namespace = |node: ua_cryptography_xml_c14n::roxmltree::Node<'_, '_>| {
                let tag = format!("<{} ", node.tag_name().name());
                signed[node.range()].replacen(&tag, &format!("{tag}xmlns=\"{NFE_NAMESPACE}\" "), 1)
            };
            let standalone_event = with_namespace(event);
            let standalone_detail = with_namespace(detail);
            for (schema, xml) in [
                (
                    "Evento_Manifestacao_PL_v1.01/envConfRecebto_v1.00.xsd",
                    signed.as_str(),
                ),
                (
                    "Evento_Manifestacao_PL_v1.01/confRecebto_v1.00.xsd",
                    standalone_event.as_str(),
                ),
                (
                    &format!("Evento_Manifestacao_PL_v1.01/{detail_xsd}"),
                    standalone_detail.as_str(),
                ),
            ] {
                let res = super::super::tests::validate_test_xsd(xml, schema);
                assert!(
                    res.status.success(),
                    "{schema}: {}",
                    String::from_utf8_lossy(&res.stderr)
                );
            }
            let (valid, out) = independent_event_signature_check(&signed);
            assert!(valid, "signature check failed: {out}");

            if kind == NfeManifestationKind::OperationNotPerformed {
                let ret_xml = format!(
                    "<retEnvEvento xmlns=\"{NFE_NAMESPACE}\" versao=\"1.00\"><idLote>15</idLote><tpAmb>2</tpAmb><verAplic>AN_EVENTO_1.0</verAplic><cOrgao>91</cOrgao><cStat>128</cStat><xMotivo>Lote de Evento Processado</xMotivo><retEvento versao=\"1.00\"><infEvento><tpAmb>2</tpAmb><verAplic>AN_EVENTO_1.0</verAplic><cOrgao>91</cOrgao><cStat>135</cStat><xMotivo>Evento registrado e vinculado a NF-e</xMotivo><chNFe>{issuer_key}</chNFe><tpEvento>{}</tpEvento><xEvento>{x_evento}</xEvento><nSeqEvento>{sequence}</nSeqEvento><dhRegEvento>2026-12-02T11:11:00-03:00</dhRegEvento><nProt>891260000000001</nProt></infEvento></retEvento></retEnvEvento>",
                    kind.code()
                );
                let ret_check = super::super::tests::validate_test_xsd(
                    &ret_xml,
                    "Evento_NFe_PL_010d_v1.03/retEnvEvento_v1.00.xsd",
                );
                assert!(
                    ret_check.status.success(),
                    "retEnvEvento_v1.00.xsd: {}",
                    String::from_utf8_lossy(&ret_check.stderr)
                );
                let ret_clone = ret_xml.clone();
                let (client, server) = local_mtls_client_with_responder(move |_| {
                    format!(
                        "<s:Envelope xmlns:s=\"{SOAP12_NAMESPACE}\"><s:Body><nfeResultMsg>{ret_clone}</nfeResultMsg></s:Body></s:Envelope>"
                    )
                });
                let batch = client.send_manifestation("15", &manifestation).unwrap();
                let wire = server.join().unwrap();
                assert!(batch.is_batch_processed());
                assert_eq!(batch.c_orgao.as_deref(), Some("91"));
                let item = batch.first_item().unwrap();
                assert!(item.is_registered());
                assert_eq!(item.tp_evento.as_deref(), Some("210240"));
                assert_eq!(item.sequence, Some(2));
                assert!(wire.contains("<cOrgao>91</cOrgao>"));
                assert!(wire.contains("<tpEvento>210240</tpEvento>"));
                assert!(wire.contains("<descEvento>Operacao nao Realizada</descEvento>"));
                assert!(wire.contains(
                    "<xJust>Mercadoria recusada no ato da entrega por divergencia</xJust>"
                ));
                let soap_req = wire.split_once("\r\n\r\n").unwrap().1;
                let (soap_valid, soap_out) = independent_event_signature_check(soap_req);
                assert!(soap_valid, "{soap_out}");
                let tampered = signed.replacen("Mercadoria recusada", "Mercadoria devolvida", 1);
                assert!(!independent_event_signature_check(&tampered).0);
            }
        }
    }

    #[test]
    fn manifestation_rejects_invalid_contracts() {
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
        let nfce_key = crate::util::gerar_chave_acesso(
            35,
            "2611",
            "11222333000181",
            65,
            1,
            1,
            1,
            12345678,
            None,
        )
        .unwrap();
        let base = NfeRecipientManifestation {
            kind: NfeManifestationKind::Confirmation,
            author: NfeEventAuthor::Cnpj("99888777000100".into()),
            access_key: key,
            sequence: 1,
            occurred_at: "2026-12-02T11:10:00-03:00".into(),
            justification: None,
        };
        assert!(base.to_xml(SefazEnvironment::Homologation, "1").is_ok());

        for bad in [
            NfeRecipientManifestation {
                access_key: nfce_key,
                ..base.clone()
            },
            NfeRecipientManifestation {
                sequence: 0,
                ..base.clone()
            },
            NfeRecipientManifestation {
                sequence: 3,
                ..base.clone()
            },
            NfeRecipientManifestation {
                kind: NfeManifestationKind::Confirmation,
                justification: Some("Justificativa indevida para confirmacao".into()),
                ..base.clone()
            },
            NfeRecipientManifestation {
                kind: NfeManifestationKind::Awareness,
                justification: Some("Justificativa indevida para ciencia".into()),
                ..base.clone()
            },
            NfeRecipientManifestation {
                kind: NfeManifestationKind::OperationNotPerformed,
                justification: None,
                ..base.clone()
            },
            NfeRecipientManifestation {
                kind: NfeManifestationKind::OperationNotPerformed,
                justification: Some("curta".into()),
                ..base.clone()
            },
            NfeRecipientManifestation {
                kind: NfeManifestationKind::UnknownOperation,
                justification: Some("curta".into()),
                ..base.clone()
            },
            NfeRecipientManifestation {
                author: NfeEventAuthor::Cnpj("12345678000100".into()),
                ..base.clone()
            },
            NfeRecipientManifestation {
                author: NfeEventAuthor::Cpf("11111111111".into()),
                ..base.clone()
            },
            NfeRecipientManifestation {
                occurred_at: "2026-12-02T11:10:00".into(),
                ..base.clone()
            },
        ] {
            assert_eq!(
                bad.to_xml(SefazEnvironment::Homologation, "1"),
                Err(NfeError::InvalidSefazRequest)
            );
        }
    }

    #[test]
    fn event_return_parser_validates_against_ret_env_evento_xsd_contract() {
        let key = "35261111222333000181550010000000011123456784";
        let wrap = |inner: &str| {
            SefazResponse {
                environment: SefazEnvironment::Homologation,
                status: 200,
                body: format!(
                    "<s:Envelope xmlns:s=\"{SOAP12_NAMESPACE}\"><s:Body><nfeResultMsg>{inner}</nfeResultMsg></s:Body></s:Envelope>"
                ),
            }
        };

        let multi_ret = format!(
            "<retEnvEvento xmlns=\"{NFE_NAMESPACE}\" versao=\"1.00\"><idLote>42</idLote><tpAmb>2</tpAmb><verAplic>SP_EVENTOS_PL100</verAplic><cOrgao>35</cOrgao><cStat>128</cStat><xMotivo>Lote de Evento Processado</xMotivo><retEvento versao=\"1.00\"><infEvento Id=\"ID135260000000011\"><tpAmb>2</tpAmb><verAplic>SP_EVENTOS_PL100</verAplic><cOrgao>35</cOrgao><cStat>135</cStat><xMotivo>Evento registrado e vinculado a NF-e</xMotivo><chNFe>{key}</chNFe><tpEvento>110110</tpEvento><xEvento>Carta de Correcao registrada</xEvento><nSeqEvento>1</nSeqEvento><cOrgaoAutor>35</cOrgaoAutor><CNPJDest>12ABC34501DE35</CNPJDest><emailDest>dest@example.com</emailDest><dhRegEvento>2026-12-02T12:00:00-03:00</dhRegEvento><nProt>13526000000001101</nProt></infEvento></retEvento><retEvento versao=\"1.00\"><infEvento><tpAmb>2</tpAmb><verAplic>SP_EVENTOS_PL100</verAplic><cOrgao>35</cOrgao><cStat>573</cStat><xMotivo>Rejeicao: Duplicidade de Evento</xMotivo><chNFe>{key}</chNFe><tpEvento>110110</tpEvento><nSeqEvento>2</nSeqEvento><CPFDest>52998224725</CPFDest><dhRegEvento>2026-12-02T12:00:01-03:00</dhRegEvento></infEvento></retEvento></retEnvEvento>"
        );
        let xsd_res = super::super::tests::validate_test_xsd(
            &multi_ret,
            "Evento_NFe_PL_010d_v1.03/retEnvEvento_v1.00.xsd",
        );
        assert!(
            xsd_res.status.success(),
            "{}",
            String::from_utf8_lossy(&xsd_res.stderr)
        );

        let parsed = wrap(&multi_ret).parse_event_reception().unwrap();
        assert!(parsed.is_batch_processed());
        assert_eq!(parsed.items.len(), 2);
        assert!(parsed.items[0].is_registered());
        assert_eq!(
            parsed.items[0].event_id.as_deref(),
            Some("ID135260000000011")
        );
        assert_eq!(parsed.items[0].dest_cnpj.as_deref(), Some("12ABC34501DE35"));
        assert_eq!(
            parsed.items[0].protocol.as_deref(),
            Some("13526000000001101")
        );
        assert!(!parsed.items[1].is_registered());
        assert_eq!(parsed.items[1].c_stat, "573");
        assert_eq!(parsed.items[1].dest_cpf.as_deref(), Some("52998224725"));

        // Rejeição de lote sem itens retEvento (minOccurs = 0)
        let batch_rejection = format!(
            "<retEnvEvento xmlns=\"{NFE_NAMESPACE}\" versao=\"1.00\"><idLote>42</idLote><tpAmb>2</tpAmb><verAplic>SP_EVENTOS_PL100</verAplic><cOrgao>91</cOrgao><cStat>215</cStat><xMotivo>Rejeicao: Falha no schema XML</xMotivo></retEnvEvento>"
        );
        let batch_rej_xsd = super::super::tests::validate_test_xsd(
            &batch_rejection,
            "Evento_NFe_PL_010d_v1.03/retEnvEvento_v1.00.xsd",
        );
        assert!(
            batch_rej_xsd.status.success(),
            "{}",
            String::from_utf8_lossy(&batch_rej_xsd.stderr)
        );
        let parsed_rej = wrap(&batch_rejection).parse_event_reception().unwrap();
        assert!(!parsed_rej.is_batch_processed());
        assert!(parsed_rej.items.is_empty());

        let env_mismatch = format!(
            "<retEnvEvento xmlns=\"{NFE_NAMESPACE}\" versao=\"1.00\"><idLote>42</idLote><tpAmb>1</tpAmb><verAplic>SP</verAplic><cOrgao>35</cOrgao><cStat>128</cStat><xMotivo>Ok</xMotivo></retEnvEvento>"
        );
        assert_eq!(
            wrap(&env_mismatch).parse_event_reception(),
            Err(NfeError::SefazEnvironmentMismatch)
        );

        let too_many_items = format!(
            "<retEnvEvento xmlns=\"{NFE_NAMESPACE}\" versao=\"1.00\"><idLote>42</idLote><tpAmb>2</tpAmb><verAplic>SP</verAplic><cOrgao>35</cOrgao><cStat>128</cStat><xMotivo>Ok</xMotivo>{}</retEnvEvento>",
            "<retEvento versao=\"1.00\"><infEvento><tpAmb>2</tpAmb><verAplic>SP</verAplic><cOrgao>35</cOrgao><cStat>135</cStat><xMotivo>Ok</xMotivo><dhRegEvento>2026-12-02T12:00:00-03:00</dhRegEvento></infEvento></retEvento>".repeat(21)
        );
        for bad_payload in [
            too_many_items,
            format!("<retEnvEvento xmlns=\"{NFE_NAMESPACE}\" versao=\"2.00\"><idLote>42</idLote><tpAmb>2</tpAmb><verAplic>SP</verAplic><cOrgao>35</cOrgao><cStat>128</cStat><xMotivo>Ok</xMotivo></retEnvEvento>"),
            format!("<retEnvEvento xmlns=\"urn:attacker\" versao=\"1.00\"><idLote>42</idLote><tpAmb>2</tpAmb><verAplic>SP</verAplic><cOrgao>35</cOrgao><cStat>128</cStat><xMotivo>Ok</xMotivo></retEnvEvento>"),
            format!("<retEnvEvento xmlns=\"{NFE_NAMESPACE}\" versao=\"1.00\"><tpAmb>2</tpAmb><idLote>42</idLote><verAplic>SP</verAplic><cOrgao>35</cOrgao><cStat>128</cStat><xMotivo>Ok</xMotivo></retEnvEvento>"),
            format!("<retEnvEvento xmlns=\"{NFE_NAMESPACE}\" versao=\"1.00\"><idLote>42</idLote><tpAmb>2</tpAmb><verAplic>SP</verAplic><cOrgao>99</cOrgao><cStat>128</cStat><xMotivo>Ok</xMotivo></retEnvEvento>"),
            format!("<retEnvEvento xmlns=\"{NFE_NAMESPACE}\" versao=\"1.00\"><idLote>42</idLote><tpAmb>2</tpAmb><verAplic>SP</verAplic><cOrgao>35</cOrgao><cStat>128</cStat><xMotivo>Ok</xMotivo><retEvento versao=\"1.00\"><infEvento><tpAmb>2</tpAmb><verAplic>SP</verAplic><cOrgao>35</cOrgao><cStat>135</cStat><xMotivo>Ok</xMotivo><CNPJDest>11222333000181</CNPJDest><CPFDest>52998224725</CPFDest><dhRegEvento>2026-12-02T12:00:00-03:00</dhRegEvento></infEvento></retEvento></retEnvEvento>"),
            format!("<retEnvEvento xmlns=\"{NFE_NAMESPACE}\" versao=\"1.00\"><idLote>42</idLote><tpAmb>2</tpAmb><verAplic>SP</verAplic><cOrgao>35</cOrgao><cStat>128</cStat><xMotivo>Ok</xMotivo><retEvento versao=\"1.00\"><infEvento><tpAmb>2</tpAmb><verAplic>SP</verAplic><cOrgao>35</cOrgao><cStat>135</cStat><xMotivo>Ok</xMotivo><nSeqEvento>01</nSeqEvento><dhRegEvento>2026-12-02T12:00:00-03:00</dhRegEvento></infEvento></retEvento></retEnvEvento>"),
            format!("<retEnvEvento xmlns=\"{NFE_NAMESPACE}\" versao=\"1.00\"><idLote>42</idLote><tpAmb>2</tpAmb><verAplic>SP</verAplic><cOrgao>35</cOrgao><cStat>128</cStat><xMotivo>Ok</xMotivo><retEvento versao=\"1.00\"><infEvento><tpAmb>2</tpAmb><verAplic>SP</verAplic><cOrgao>35</cOrgao><cStat>135</cStat><xMotivo>Ok</xMotivo><dhRegEvento>2026-12-02T12:00:00Z</dhRegEvento></infEvento></retEvento></retEnvEvento>"),
        ] {
            assert_eq!(
                wrap(&bad_payload).parse_event_reception(),
                Err(NfeError::InvalidSefazResponse),
                "expected rejection for payload={bad_payload}"
            );
            assert!(!super::super::tests::validate_test_xsd(
                &bad_payload,
                "Evento_NFe_PL_010d_v1.03/retEnvEvento_v1.00.xsd",
            )
            .status
            .success());
        }
    }

    #[test]
    fn parses_and_validates_all_four_dist_dfe_doc_zip_payloads_over_local_mtls() {
        use base64::{engine::general_purpose::STANDARD, Engine as _};

        let identity = A1Identity::from_pkcs12_der(TEST_P12, TEST_PASSWORD).unwrap();
        let invoice = super::super::tests::valid_invoice();
        let signed_nfe = invoice.to_xml_signed_with_a1(&identity).unwrap();
        let nfe_doc = ua_cryptography_xml_c14n::roxmltree::Document::parse(&signed_nfe).unwrap();
        let inf_nfe = nfe_doc
            .descendants()
            .find(|n| n.is_element() && n.tag_name().name() == "infNFe")
            .unwrap();
        let nfe_key = inf_nfe
            .attribute("Id")
            .and_then(|id| id.strip_prefix("NFe"))
            .unwrap()
            .to_owned();
        let dig_val = nfe_doc
            .descendants()
            .find(|n| n.is_element() && n.tag_name().name() == "DigestValue")
            .and_then(|n| n.text())
            .unwrap()
            .to_owned();
        let signed_nfe_body = signed_nfe
            .strip_prefix(r#"<?xml version="1.0" encoding="UTF-8"?>"#)
            .unwrap_or(&signed_nfe);

        let proc_nfe = format!(
            "<nfeProc xmlns=\"{NFE_NAMESPACE}\" versao=\"4.00\">{signed_nfe_body}<protNFe versao=\"4.00\"><infProt><tpAmb>2</tpAmb><verAplic>SP_NFE_PL009_V4</verAplic><chNFe>{nfe_key}</chNFe><dhRecbto>2026-12-02T12:00:00-03:00</dhRecbto><nProt>135260000000001</nProt><digVal>{dig_val}</digVal><cStat>100</cStat><xMotivo>Autorizado o uso da NF-e</xMotivo></infProt></protNFe></nfeProc>"
        );
        let proc_nfe_xsd =
            super::super::tests::validate_test_xsd(&proc_nfe, "PL_010h_v1.03/procNFe_v4.00.xsd");
        assert!(
            proc_nfe_xsd.status.success(),
            "procNFe XSD failed: {}",
            String::from_utf8_lossy(&proc_nfe_xsd.stderr)
        );

        let event_unsigned = NfeRecipientManifestation {
            author: NfeEventAuthor::Cnpj("99888777000100".into()),
            access_key: nfe_key.clone(),
            occurred_at: "2026-12-02T11:30:00-03:00".into(),
            kind: NfeManifestationKind::Confirmation,
            sequence: 1,
            justification: None,
        }
        .to_xml(SefazEnvironment::Homologation, "1")
        .unwrap();
        let ev_start = event_unsigned.find("<evento ").unwrap();
        let ev_end = event_unsigned.rfind("</envEvento>").unwrap();
        let raw_evento = format!(
            "<evento xmlns=\"{NFE_NAMESPACE}\" {}",
            &event_unsigned[ev_start + "<evento ".len()..ev_end]
        );
        let ev_id = ua_cryptography_xml_c14n::roxmltree::Document::parse(&raw_evento)
            .unwrap()
            .descendants()
            .find(|n| n.is_element() && n.tag_name().name() == "infEvento")
            .and_then(|n| n.attribute("Id"))
            .unwrap()
            .to_owned();
        let signed_evento = super::super::signature::sign_xml_fragment(
            &raw_evento,
            "infEvento",
            &ev_id,
            &identity.signing_key,
            &identity.certificate_der,
        )
        .unwrap();
        let proc_evento = format!(
            "<procEventoNFe xmlns=\"{NFE_NAMESPACE}\" versao=\"1.00\">{signed_evento}<retEvento versao=\"1.00\"><infEvento><tpAmb>2</tpAmb><verAplic>AN_EVENTOS_1.0</verAplic><cOrgao>91</cOrgao><cStat>135</cStat><xMotivo>Evento registrado e vinculado a NF-e</xMotivo><chNFe>{nfe_key}</chNFe><tpEvento>210200</tpEvento><xEvento>Confirmacao da Operacao</xEvento><nSeqEvento>1</nSeqEvento><dhRegEvento>2026-12-02T11:31:00-03:00</dhRegEvento><nProt>891260000000099</nProt></infEvento></retEvento></procEventoNFe>"
        );
        let proc_evento_xsd = super::super::tests::validate_test_xsd(
            &proc_evento,
            "Evento_NFe_PL_010d_v1.03/procEventoNFe_v1.00.xsd",
        );
        assert!(
            proc_evento_xsd.status.success(),
            "procEventoNFe XSD failed: {}",
            String::from_utf8_lossy(&proc_evento_xsd.stderr)
        );

        let res_nfe = format!(
            "<resNFe xmlns=\"{NFE_NAMESPACE}\" versao=\"1.01\"><chNFe>{nfe_key}</chNFe><CNPJ>11222333000181</CNPJ><xNome>Emitente Homologacao</xNome><IE>110042490114</IE><dhEmi>2026-12-02T10:00:00-03:00</dhEmi><tpNF>1</tpNF><vNF>150.00</vNF><dhRecbto>2026-12-02T10:01:00-03:00</dhRecbto><nProt>135260000000001</nProt><cSitNFe>1</cSitNFe></resNFe>"
        );
        let res_nfe_xsd = super::super::tests::validate_test_xsd(
            &res_nfe,
            "DistribuicaoDFe_NFe_v1.04/resNFe_v1.01.xsd",
        );
        assert!(res_nfe_xsd.status.success());

        let res_evento = format!(
            "<resEvento xmlns=\"{NFE_NAMESPACE}\" versao=\"1.01\"><cOrgao>91</cOrgao><CPF>52998224725</CPF><chNFe>{nfe_key}</chNFe><dhEvento>2026-12-02T11:30:00-03:00</dhEvento><tpEvento>210210</tpEvento><nSeqEvento>1</nSeqEvento><xEvento>Ciencia da Operacao</xEvento><dhRecbto>2026-12-02T11:30:05-03:00</dhRecbto><nProt>891260000000010</nProt></resEvento>"
        );
        let res_evento_xsd = super::super::tests::validate_test_xsd(
            &res_evento,
            "DistribuicaoDFe_NFe_v1.04/resEvento_v1.01.xsd",
        );
        assert!(res_evento_xsd.status.success());

        let gz = |xml: &str| STANDARD.encode(acbr_util::gzip(xml.as_bytes()).unwrap());
        let ret_xml = format!(
            "<retDistDFeInt xmlns=\"{NFE_NAMESPACE}\" versao=\"1.01\"><tpAmb>2</tpAmb><verAplic>AN_DIST_1.0</verAplic><cStat>138</cStat><xMotivo>Documento localizado</xMotivo><dhResp>2026-12-02T12:05:00-03:00</dhResp><ultNSU>000000000000004</ultNSU><maxNSU>000000000000004</maxNSU><loteDistDFeInt><docZip NSU=\"000000000000001\" schema=\"resNFe_v1.01.xsd\">{}</docZip><docZip NSU=\"000000000000002\" schema=\"resEvento_v1.01.xsd\">{}</docZip><docZip NSU=\"000000000000003\" schema=\"procEventoNFe_v1.00.xsd\">{}</docZip><docZip NSU=\"000000000000004\" schema=\"procNFe_v4.00.xsd\">{}</docZip></loteDistDFeInt></retDistDFeInt>",
            gz(&res_nfe),
            gz(&res_evento),
            gz(&proc_evento),
            gz(&proc_nfe)
        );
        let ret_xsd = super::super::tests::validate_test_xsd(
            &ret_xml,
            "DistribuicaoDFe_NFe_v1.04/retDistDFeInt_v1.01.xsd",
        );
        assert!(
            ret_xsd.status.success(),
            "retDistDFeInt XSD failed: {}",
            String::from_utf8_lossy(&ret_xsd.stderr)
        );

        let soap_resp = format!(
            "<s:Envelope xmlns:s=\"{SOAP12_NAMESPACE}\"><s:Body><nfeDistDFeInteresseResult xmlns=\"http://www.portalfiscal.inf.br/nfe/wsdl/NFeDistribuicaoDFe\">{}</nfeDistDFeInteresseResult></s:Body></s:Envelope>",
            xml_escape(&ret_xml)
        );
        let (client, server) = local_mtls_client_with_responder(move |_| soap_resp);
        let result = client
            .distribute_dfe(&NfeDistDfeQuery::from_last_nsu(
                None,
                NfeDistDfeActor::Cnpj("11222333000181".into()),
                "000000000000000",
            ))
            .unwrap();
        let _ = server.join().unwrap();

        let payloads = result.parse_payloads().unwrap();
        assert_eq!(payloads.len(), 4);

        match &payloads[0] {
            NfeDistDfePayload::InvoiceSummary(summary) => {
                assert_eq!(summary.version, "1.01");
                assert_eq!(summary.access_key, nfe_key);
                assert_eq!(
                    summary.issuer,
                    NfeDistDfeActor::Cnpj("11222333000181".into())
                );
                assert_eq!(summary.digest_value, None);
                assert_eq!(summary.total_value, "150.00");
                assert_eq!(summary.status_code, "1");
            }
            other => panic!("expected InvoiceSummary, got {other:?}"),
        }

        match &payloads[1] {
            NfeDistDfePayload::EventSummary(ev) => {
                assert_eq!(ev.c_orgao, "91");
                assert_eq!(ev.author, NfeDistDfeActor::Cpf("52998224725".into()));
                assert_eq!(ev.tp_evento, "210210");
                assert_eq!(ev.sequence, 1);
            }
            other => panic!("expected EventSummary, got {other:?}"),
        }

        match &payloads[2] {
            NfeDistDfePayload::ProcessedEvent(ev) => {
                assert_eq!(ev.event_id, ev_id);
                assert_eq!(ev.tp_amb, "2");
                assert_eq!(ev.tp_evento, "210200");
                assert_eq!(
                    ev.event_detail_desc.as_deref(),
                    Some("Confirmacao da Operacao")
                );
                assert!(ev.signed);
                assert!(ev.result.is_registered());
            }
            other => panic!("expected ProcessedEvent, got {other:?}"),
        }

        match &payloads[3] {
            NfeDistDfePayload::ProcessedInvoice(inv) => {
                assert_eq!(inv.version, "4.00");
                assert_eq!(inv.access_key, nfe_key);
                assert_eq!(inv.tp_amb, "2");
                assert_eq!(inv.model, "55");
                assert_eq!(inv.c_stat, "100");
                assert_eq!(inv.protocol.as_deref(), Some("135260000000001"));
                assert_eq!(inv.digest_value.as_deref(), Some(dig_val.as_str()));
                assert!(inv.signed);
            }
            other => panic!("expected ProcessedInvoice, got {other:?}"),
        }
    }

    #[test]
    fn rejects_invalid_mismatched_or_unknown_dist_dfe_doc_zip_payloads() {
        let doc = |schema: &str, xml: &str| NfeDistDfeDocument {
            nsu: Some("000000000000001".into()),
            schema: schema.to_owned(),
            xml: xml.to_owned(),
        };

        let key = "35261111222333000181550010000000011123456784";
        let valid_res_ev = format!(
            "<resEvento xmlns=\"{NFE_NAMESPACE}\" versao=\"1.01\"><cOrgao>91</cOrgao><CNPJ>11222333000181</CNPJ><chNFe>{key}</chNFe><dhEvento>2026-12-02T11:30:00-03:00</dhEvento><tpEvento>210210</tpEvento><nSeqEvento>1</nSeqEvento><xEvento>Ciencia da Operacao</xEvento><dhRecbto>2026-12-02T11:30:05-03:00</dhRecbto><nProt>891260000000010</nProt></resEvento>"
        );

        assert_eq!(
            doc("unknown_v1.00.xsd", &valid_res_ev).parse_payload(),
            Err(NfeError::InvalidSefazResponse)
        );
        assert_eq!(
            doc("resNFe_v1.01.xsd", &valid_res_ev).parse_payload(),
            Err(NfeError::InvalidSefazResponse)
        );
        assert_eq!(
            doc(
                "resEvento_v1.01.xsd",
                &valid_res_ev.replace(NFE_NAMESPACE, "urn:wrong")
            )
            .parse_payload(),
            Err(NfeError::InvalidSefazResponse)
        );

        let bad_res_nfe_order = format!(
            "<resNFe xmlns=\"{NFE_NAMESPACE}\" versao=\"1.01\"><CNPJ>11222333000181</CNPJ><chNFe>{key}</chNFe><xNome>Emitente</xNome><IE>ISENTO</IE><dhEmi>2026-12-02T10:00:00-03:00</dhEmi><tpNF>1</tpNF><vNF>10.00</vNF><dhRecbto>2026-12-02T10:01:00-03:00</dhRecbto><nProt>135260000000001</nProt><cSitNFe>1</cSitNFe></resNFe>"
        );
        assert!(!super::super::tests::validate_test_xsd(
            &bad_res_nfe_order,
            "DistribuicaoDFe_NFe_v1.04/resNFe_v1.01.xsd",
        )
        .status
        .success());
        assert_eq!(
            doc("resNFe_v1.01.xsd", &bad_res_nfe_order).parse_payload(),
            Err(NfeError::InvalidSefazResponse)
        );

        let identity = A1Identity::from_pkcs12_der(TEST_P12, TEST_PASSWORD).unwrap();
        let invoice = super::super::tests::valid_invoice();
        let signed_nfe = invoice.to_xml_signed_with_a1(&identity).unwrap();
        let nfe_doc = ua_cryptography_xml_c14n::roxmltree::Document::parse(&signed_nfe).unwrap();
        let inf_nfe = nfe_doc
            .descendants()
            .find(|n| n.is_element() && n.tag_name().name() == "infNFe")
            .unwrap();
        let nfe_key = inf_nfe
            .attribute("Id")
            .and_then(|id| id.strip_prefix("NFe"))
            .unwrap()
            .to_owned();
        let signed_nfe_body = signed_nfe
            .strip_prefix(r#"<?xml version="1.0" encoding="UTF-8"?>"#)
            .unwrap_or(&signed_nfe);

        let key_mismatch_proc_nfe = format!(
            "<nfeProc xmlns=\"{NFE_NAMESPACE}\" versao=\"4.00\">{signed_nfe_body}<protNFe versao=\"4.00\"><infProt><tpAmb>2</tpAmb><verAplic>SP_V4</verAplic><chNFe>{key}</chNFe><dhRecbto>2026-12-02T12:00:00-03:00</dhRecbto><nProt>135260000000001</nProt><cStat>100</cStat><xMotivo>Autorizado</xMotivo></infProt></protNFe></nfeProc>"
        );
        assert_ne!(key, nfe_key);
        assert_eq!(
            doc("procNFe_v4.00.xsd", &key_mismatch_proc_nfe).parse_payload(),
            Err(NfeError::InvalidSefazResponse)
        );

        let valid_proc_nfe_hom = format!(
            "<nfeProc xmlns=\"{NFE_NAMESPACE}\" versao=\"4.00\">{signed_nfe_body}<protNFe versao=\"4.00\"><infProt><tpAmb>2</tpAmb><verAplic>SP_V4</verAplic><chNFe>{nfe_key}</chNFe><dhRecbto>2026-12-02T12:00:00-03:00</dhRecbto><nProt>135260000000001</nProt><cStat>100</cStat><xMotivo>Autorizado</xMotivo></infProt></protNFe></nfeProc>"
        );
        let prod_result_with_hom_doc = NfeDistDfeResult {
            environment: SefazEnvironment::Production,
            http_status: 200,
            version: Some("1.01".into()),
            tp_amb: Some("1".into()),
            ver_aplic: Some("AN".into()),
            c_stat: Some("138".into()),
            x_motivo: Some("Ok".into()),
            dh_resp: Some("2026-12-02T12:00:00-03:00".into()),
            ult_nsu: Some("000000000000001".into()),
            max_nsu: Some("000000000000001".into()),
            documents: vec![doc("procNFe_v4.00.xsd", &valid_proc_nfe_hom)],
            soap_fault: None,
        };
        assert_eq!(
            prod_result_with_hom_doc.parse_payloads(),
            Err(NfeError::SefazEnvironmentMismatch)
        );
    }

    #[test]
    fn authorization_detailed_async_and_sync_pass_official_xsds_over_local_mtls() {
        let invoice = super::super::tests::valid_invoice();
        let identity = A1Identity::from_pkcs12_der(TEST_P12, TEST_PASSWORD).unwrap();
        let signed = invoice.to_xml_signed_with_a1(&identity).unwrap();
        let doc = ua_cryptography_xml_c14n::roxmltree::Document::parse(&signed).unwrap();
        let inf_nfe = doc
            .descendants()
            .find(|n| n.is_element() && n.tag_name().name() == "infNFe")
            .unwrap();
        let key = inf_nfe
            .attribute("Id")
            .and_then(|id| id.strip_prefix("NFe"))
            .unwrap()
            .to_owned();
        let dig_val = doc
            .descendants()
            .find(|n| n.is_element() && n.tag_name().name() == "DigestValue")
            .and_then(|n| n.text())
            .unwrap()
            .to_owned();

        let async_ret = format!(
            "<retEnviNFe xmlns=\"{NFE_NAMESPACE}\" versao=\"4.00\"><tpAmb>2</tpAmb><verAplic>SP_NFE_PL009_V4</verAplic><cStat>103</cStat><xMotivo>Lote recebido com sucesso</xMotivo><cUF>35</cUF><dhRecbto>2026-12-02T12:10:00-03:00</dhRecbto><infRec><nRec>351000000000123</nRec><tMed>1</tMed></infRec></retEnviNFe>"
        );
        assert!(super::super::tests::validate_test_xsd(
            &async_ret,
            "PL_010h_v1.03/retEnviNFe_v4.00.xsd",
        )
        .status
        .success());
        let async_soap = format!(
            "<s:Envelope xmlns:s=\"{SOAP12_NAMESPACE}\"><s:Body><nfeResultMsg>{async_ret}</nfeResultMsg></s:Body></s:Envelope>"
        );
        let mut invoice2 = invoice.clone();
        invoice2.ide.numero += 1;
        let (async_client, async_server) = local_mtls_client_with_responder(move |_| async_soap);
        let async_res = async_client
            .authorize_detailed("42", false, &[invoice.clone(), invoice2])
            .unwrap();
        let async_req = async_server.join().unwrap();

        let req_soap = async_req.split_once("\r\n\r\n").unwrap().1;
        let req_doc = ua_cryptography_xml_c14n::roxmltree::Document::parse(req_soap).unwrap();
        let envi_node = req_doc
            .descendants()
            .find(|n| n.is_element() && n.tag_name().name() == "enviNFe")
            .unwrap();
        let envi_xsd = super::super::tests::validate_test_xsd(
            &req_soap[envi_node.range()],
            "PL_010h_v1.03/enviNFe_v4.00.xsd",
        );
        assert!(
            envi_xsd.status.success(),
            "enviNFe XSD failed: {}",
            String::from_utf8_lossy(&envi_xsd.stderr)
        );
        assert!(async_res.is_batch_received());
        assert!(!async_res.is_batch_processed());
        assert_eq!(async_res.c_uf.as_deref(), Some("35"));
        assert_eq!(
            async_res.receipt,
            Some(NfeBatchReceipt {
                receipt_number: "351000000000123".into(),
                average_time_seconds: "1".into(),
            })
        );
        assert_eq!(async_res.protocol, None);

        let sync_ret = format!(
            "<retEnviNFe xmlns=\"{NFE_NAMESPACE}\" versao=\"4.00\"><tpAmb>2</tpAmb><verAplic>SP_NFE_PL009_V4</verAplic><cStat>104</cStat><xMotivo>Lote processado</xMotivo><cUF>35</cUF><dhRecbto>2026-12-02T12:11:00-03:00</dhRecbto><protNFe versao=\"4.00\"><infProt Id=\"ID135260000000001\"><tpAmb>2</tpAmb><verAplic>SP_NFE_PL009_V4</verAplic><chNFe>{key}</chNFe><dhRecbto>2026-12-02T12:11:00-03:00</dhRecbto><nProt>135260000000001</nProt><digVal>{dig_val}</digVal><cStat>100</cStat><xMotivo>Autorizado o uso da NF-e</xMotivo><cMsg>1</cMsg><xMsg>Observacao fiscal de teste</xMsg></infProt></protNFe></retEnviNFe>"
        );
        let sync_xsd =
            super::super::tests::validate_test_xsd(&sync_ret, "PL_010h_v1.03/retEnviNFe_v4.00.xsd");
        assert!(
            sync_xsd.status.success(),
            "sync retEnviNFe XSD failed: {}",
            String::from_utf8_lossy(&sync_xsd.stderr)
        );
        let sync_soap = format!(
            "<s:Envelope xmlns:s=\"{SOAP12_NAMESPACE}\"><s:Body><nfeResultMsg>{sync_ret}</nfeResultMsg></s:Body></s:Envelope>"
        );
        let (sync_client, sync_server) = local_mtls_client_with_responder(move |_| sync_soap);
        let sync_res = sync_client
            .authorize_detailed("43", true, &[invoice])
            .unwrap();
        let _ = sync_server.join().unwrap();

        assert!(sync_res.is_batch_processed());
        assert!(sync_res.is_authorized());
        let prot = sync_res.protocol.unwrap();
        assert_eq!(prot.inf_id.as_deref(), Some("ID135260000000001"));
        assert_eq!(prot.protocol.as_deref(), Some("135260000000001"));
        assert_eq!(prot.digest_value.as_deref(), Some(dig_val.as_str()));
        assert_eq!(
            prot.messages,
            vec![NfeProtocolMessage {
                code: "1".into(),
                text: "Observacao fiscal de teste".into(),
            }]
        );
    }

    #[test]
    fn authorization_return_and_protocol_query_pass_official_xsds_over_local_mtls() {
        let key1 = "35261111222333000181550010000000011123456784";
        let key2 = "35261112ABC34501DE35550010000000021123456787";
        let key2_checked = crate::util::gerar_chave_acesso(
            35,
            "2611",
            "12ABC34501DE35",
            55,
            1,
            2,
            1,
            12345678,
            None,
        )
        .unwrap();
        assert_eq!(key2_checked.len(), 44);
        assert_ne!(key2, "unused");

        let ret_reci = format!(
            "<retConsReciNFe xmlns=\"{NFE_NAMESPACE}\" versao=\"4.00\"><tpAmb>2</tpAmb><verAplic>SP_NFE_PL009_V4</verAplic><nRec>351000000000123</nRec><cStat>104</cStat><xMotivo>Lote processado</xMotivo><cUF>35</cUF><dhRecbto>2026-12-02T12:15:00-03:00</dhRecbto><cMsg>10</cMsg><xMsg>Aviso de processamento em lote</xMsg><protNFe versao=\"4.00\"><infProt><tpAmb>2</tpAmb><verAplic>SP_NFE_PL009_V4</verAplic><chNFe>{key1}</chNFe><dhRecbto>2026-12-02T12:15:00-03:00</dhRecbto><nProt>135260000000010</nProt><digVal>MDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMA==</digVal><cStat>100</cStat><xMotivo>Autorizado o uso da NF-e</xMotivo></infProt></protNFe><protNFe versao=\"4.00\"><infProt><tpAmb>2</tpAmb><verAplic>SP_NFE_PL009_V4</verAplic><chNFe>{key2_checked}</chNFe><dhRecbto>2026-12-02T12:15:00-03:00</dhRecbto><cStat>215</cStat><xMotivo>Rejeicao: Falha no schema XML</xMotivo><cMsg>215</cMsg><xMsg>Detalhe de falha</xMsg></infProt></protNFe></retConsReciNFe>"
        );
        let reci_xsd = super::super::tests::validate_test_xsd(
            &ret_reci,
            "PL_010h_v1.03/retConsReciNFe_v4.00.xsd",
        );
        assert!(
            reci_xsd.status.success(),
            "retConsReciNFe XSD failed: {}",
            String::from_utf8_lossy(&reci_xsd.stderr)
        );
        let reci_soap = format!(
            "<s:Envelope xmlns:s=\"{SOAP12_NAMESPACE}\"><s:Body><nfeResultMsg>{ret_reci}</nfeResultMsg></s:Body></s:Envelope>"
        );
        let (reci_client, reci_server) = local_mtls_client_with_responder(move |_| reci_soap);
        let reci_res = reci_client
            .query_authorization_return("351000000000123")
            .unwrap();
        let reci_req = reci_server.join().unwrap();

        let reci_soap_req = reci_req.split_once("\r\n\r\n").unwrap().1;
        let reci_doc = ua_cryptography_xml_c14n::roxmltree::Document::parse(reci_soap_req).unwrap();
        let cons_reci_node = reci_doc
            .descendants()
            .find(|n| n.is_element() && n.tag_name().name() == "consReciNFe")
            .unwrap();
        assert!(super::super::tests::validate_test_xsd(
            &reci_soap_req[cons_reci_node.range()],
            "PL_010h_v1.03/consReciNFe_v4.00.xsd",
        )
        .status
        .success());
        assert!(reci_res.is_batch_processed());
        assert_eq!(
            reci_res.batch_message,
            Some(NfeProtocolMessage {
                code: "10".into(),
                text: "Aviso de processamento em lote".into(),
            })
        );
        assert_eq!(reci_res.protocols.len(), 2);
        assert!(reci_res.protocols[0].is_authorized());
        assert!(!reci_res.protocols[1].is_authorized());
        assert_eq!(reci_res.protocols[1].c_stat, "215");
        assert_eq!(reci_res.protocols[1].protocol, None);

        let alnum_cons_sit = SefazOperation::protocol_query()
            .request_payload(SefazEnvironment::Homologation, &key2_checked);
        assert!(super::super::tests::validate_test_xsd(
            &alnum_cons_sit,
            "Situacao_NFe_PL_010d_v1.03/consSitNFe_v4.00.xsd",
        )
        .status
        .success());

        let identity = A1Identity::from_pkcs12_der(TEST_P12, TEST_PASSWORD).unwrap();
        let event_unsigned = NfeRecipientManifestation {
            author: NfeEventAuthor::Cnpj("99888777000100".into()),
            access_key: key1.into(),
            occurred_at: "2026-12-02T12:20:00-03:00".into(),
            kind: NfeManifestationKind::Confirmation,
            sequence: 1,
            justification: None,
        }
        .to_xml(SefazEnvironment::Homologation, "1")
        .unwrap();
        let ev_start = event_unsigned.find("<evento ").unwrap();
        let ev_end = event_unsigned.rfind("</envEvento>").unwrap();
        let raw_evento = format!(
            "<evento xmlns=\"{NFE_NAMESPACE}\" {}",
            &event_unsigned[ev_start + "<evento ".len()..ev_end]
        );
        let ev_id = ua_cryptography_xml_c14n::roxmltree::Document::parse(&raw_evento)
            .unwrap()
            .descendants()
            .find(|n| n.is_element() && n.tag_name().name() == "infEvento")
            .and_then(|n| n.attribute("Id"))
            .unwrap()
            .to_owned();
        let signed_evento = super::super::signature::sign_xml_fragment(
            &raw_evento,
            "infEvento",
            &ev_id,
            &identity.signing_key,
            &identity.certificate_der,
        )
        .unwrap();

        let ret_sit = format!(
            "<retConsSitNFe xmlns=\"{NFE_NAMESPACE}\" versao=\"4.00\"><tpAmb>2</tpAmb><verAplic>SP_NFE_PL009_V4</verAplic><cStat>101</cStat><xMotivo>Cancelamento de NF-e homologado</xMotivo><cUF>35</cUF><dhRecbto>2026-12-02T12:25:00-03:00</dhRecbto><chNFe>{key1}</chNFe><protNFe versao=\"4.00\"><infProt Id=\"ID135260000000020\"><tpAmb>2</tpAmb><verAplic>SP_NFE_PL009_V4</verAplic><chNFe>{key1}</chNFe><dhRecbto>2026-12-02T12:00:00-03:00</dhRecbto><nProt>135260000000020</nProt><digVal>MDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMA==</digVal><cStat>100</cStat><xMotivo>Autorizado o uso da NF-e</xMotivo></infProt></protNFe><retCancNFe versao=\"2.00\"><infCanc Id=\"ID135260000000021\"><tpAmb>2</tpAmb><verAplic>SP_NFE_PL009_V4</verAplic><cStat>101</cStat><xMotivo>Cancelamento de NF-e homologado</xMotivo><cUF>35</cUF><chNFe>{key1}</chNFe><dhRecbto>2026-12-02T12:10:00-03:00</dhRecbto><nProt>135260000000021</nProt></infCanc></retCancNFe><procEventoNFe versao=\"1.00\">{signed_evento}<retEvento versao=\"1.00\"><infEvento><tpAmb>2</tpAmb><verAplic>AN_EVENTOS_1.0</verAplic><cOrgao>91</cOrgao><cStat>135</cStat><xMotivo>Evento registrado e vinculado a NF-e</xMotivo><chNFe>{key1}</chNFe><tpEvento>210200</tpEvento><xEvento>Confirmacao da Operacao</xEvento><nSeqEvento>1</nSeqEvento><dhRegEvento>2026-12-02T12:21:00-03:00</dhRegEvento><nProt>891260000000099</nProt></infEvento></retEvento></procEventoNFe></retConsSitNFe>"
        );
        let sit_xsd = super::super::tests::validate_test_xsd(
            &ret_sit,
            "Situacao_NFe_PL_010d_v1.03/retConsSitNFe_v4.00.xsd",
        );
        assert!(
            sit_xsd.status.success(),
            "retConsSitNFe XSD failed: {}",
            String::from_utf8_lossy(&sit_xsd.stderr)
        );
        let sit_soap = format!(
            "<s:Envelope xmlns:s=\"{SOAP12_NAMESPACE}\"><s:Body><nfeResultMsg>{ret_sit}</nfeResultMsg></s:Body></s:Envelope>"
        );
        let (sit_client, sit_server) = local_mtls_client_with_responder(move |_| sit_soap);
        let sit_res = sit_client.query_protocol_detailed(key1).unwrap();
        let sit_req = sit_server.join().unwrap();

        let sit_soap_req = sit_req.split_once("\r\n\r\n").unwrap().1;
        let sit_doc = ua_cryptography_xml_c14n::roxmltree::Document::parse(sit_soap_req).unwrap();
        let cons_sit_node = sit_doc
            .descendants()
            .find(|n| n.is_element() && n.tag_name().name() == "consSitNFe")
            .unwrap();
        assert!(super::super::tests::validate_test_xsd(
            &sit_soap_req[cons_sit_node.range()],
            "Situacao_NFe_PL_010d_v1.03/consSitNFe_v4.00.xsd",
        )
        .status
        .success());
        assert!(sit_res.is_cancelled());
        assert_eq!(sit_res.access_key.as_deref(), Some(key1));
        assert!(sit_res.protocol.as_ref().unwrap().is_authorized());
        assert_eq!(
            sit_res
                .legacy_cancellation
                .as_ref()
                .and_then(|c| c.protocol.as_deref()),
            Some("135260000000021")
        );
        assert_eq!(sit_res.events.len(), 1);
        assert_eq!(sit_res.events[0].tp_evento, "210200");
    }

    #[test]
    fn inutilization_detailed_and_negative_core_return_cases_match_schemas() {
        let wrap = |inner: &str| {
            SefazResponse {
            environment: SefazEnvironment::Homologation,
            status: 200,
            body: format!(
                "<s:Envelope xmlns:s=\"{SOAP12_NAMESPACE}\"><s:Body><nfeResultMsg>{inner}</nfeResultMsg></s:Body></s:Envelope>"
            ),
        }
        };

        let ret_inut = format!(
            "<retInutNFe xmlns=\"{NFE_NAMESPACE}\" versao=\"4.00\"><infInut Id=\"ID135260000000003\"><tpAmb>2</tpAmb><verAplic>SP_NFE_PL009_V4</verAplic><cStat>102</cStat><xMotivo>Inutilizacao de numero homologado</xMotivo><cUF>35</cUF><ano>26</ano><CNPJ>11222333000181</CNPJ><mod>55</mod><serie>1</serie><nNFIni>123</nNFIni><nNFFin>125</nNFFin><dhRecbto>2026-12-01T12:00:00-03:00</dhRecbto><nProt>135260000000003</nProt></infInut></retInutNFe>"
        );
        let inut_xsd = super::super::tests::validate_test_xsd(
            &ret_inut,
            "Inutilizacao_NFe_v4.00/retInutNFe_v4.00.xsd",
        );
        assert!(
            inut_xsd.status.success(),
            "retInutNFe XSD failed: {}",
            String::from_utf8_lossy(&inut_xsd.stderr)
        );
        let (inut_client, inut_server) = local_mtls_client_with_responder(|_| {
            format!(
                "<s:Envelope xmlns:s=\"{SOAP12_NAMESPACE}\"><s:Body><nfeResultMsg><retInutNFe xmlns=\"{NFE_NAMESPACE}\" versao=\"4.00\"><infInut Id=\"ID135260000000003\"><tpAmb>2</tpAmb><verAplic>SP_NFE_PL009_V4</verAplic><cStat>102</cStat><xMotivo>Inutilizacao de numero homologado</xMotivo><cUF>35</cUF><ano>26</ano><CNPJ>11222333000181</CNPJ><mod>55</mod><serie>1</serie><nNFIni>123</nNFIni><nNFFin>125</nNFFin><dhRecbto>2026-12-01T12:00:00-03:00</dhRecbto><nProt>135260000000003</nProt></infInut></retInutNFe></nfeResultMsg></s:Body></s:Envelope>"
            )
        });
        let inut_res = inut_client
            .inutilize_detailed(&valid_inutilization())
            .unwrap();
        let _ = inut_server.join().unwrap();
        assert!(inut_res.is_authorized());
        assert_eq!(inut_res.inf_id.as_deref(), Some("ID135260000000003"));
        assert_eq!(inut_res.year.as_deref(), Some("26"));
        assert_eq!(inut_res.issuer_cnpj.as_deref(), Some("11222333000181"));
        assert_eq!(inut_res.model.as_deref(), Some("55"));
        assert_eq!(inut_res.series.as_deref(), Some("1"));
        assert_eq!(inut_res.start_number.as_deref(), Some("123"));
        assert_eq!(inut_res.end_number.as_deref(), Some("125"));
        assert_eq!(inut_res.protocol.as_deref(), Some("135260000000003"));

        let (short_rec_client, _srv) = local_mtls_client_with_responder(|_| String::new());
        assert_eq!(
            short_rec_client.query_authorization_return("123"),
            Err(NfeError::InvalidSefazRequest)
        );
        assert_eq!(
            short_rec_client.query_protocol_detailed("invalid-key"),
            Err(NfeError::InvalidAccessKey)
        );

        let key = "35261111222333000181550010000000011123456784";
        let both_rec_and_prot = format!(
            "<retEnviNFe xmlns=\"{NFE_NAMESPACE}\" versao=\"4.00\"><tpAmb>2</tpAmb><verAplic>SP</verAplic><cStat>104</cStat><xMotivo>Ok</xMotivo><cUF>35</cUF><dhRecbto>2026-12-02T12:00:00-03:00</dhRecbto><infRec><nRec>351000000000123</nRec><tMed>1</tMed></infRec><protNFe versao=\"4.00\"><infProt><tpAmb>2</tpAmb><verAplic>SP</verAplic><chNFe>{key}</chNFe><dhRecbto>2026-12-02T12:00:00-03:00</dhRecbto><cStat>100</cStat><xMotivo>Ok</xMotivo></infProt></protNFe></retEnviNFe>"
        );
        assert!(!super::super::tests::validate_test_xsd(
            &both_rec_and_prot,
            "PL_010h_v1.03/retEnviNFe_v4.00.xsd",
        )
        .status
        .success());
        assert_eq!(
            wrap(&both_rec_and_prot).parse_authorization(),
            Err(NfeError::InvalidSefazResponse)
        );

        let unclosed_msg = format!(
            "<retConsReciNFe xmlns=\"{NFE_NAMESPACE}\" versao=\"4.00\"><tpAmb>2</tpAmb><verAplic>SP</verAplic><nRec>351000000000123</nRec><cStat>104</cStat><xMotivo>Ok</xMotivo><cUF>35</cUF><dhRecbto>2026-12-02T12:00:00-03:00</dhRecbto><cMsg>1</cMsg></retConsReciNFe>"
        );
        assert!(!super::super::tests::validate_test_xsd(
            &unclosed_msg,
            "PL_010h_v1.03/retConsReciNFe_v4.00.xsd",
        )
        .status
        .success());
        assert_eq!(
            wrap(&unclosed_msg).parse_authorization_return(),
            Err(NfeError::InvalidSefazResponse)
        );

        let mismatched_sit = format!(
            "<retConsSitNFe xmlns=\"{NFE_NAMESPACE}\" versao=\"4.00\"><tpAmb>2</tpAmb><verAplic>SP</verAplic><cStat>100</cStat><xMotivo>Ok</xMotivo><cUF>35</cUF><dhRecbto>2026-12-02T12:00:00-03:00</dhRecbto><chNFe>{key}</chNFe><protNFe versao=\"4.00\"><infProt><tpAmb>1</tpAmb><verAplic>SP</verAplic><chNFe>{key}</chNFe><dhRecbto>2026-12-02T12:00:00-03:00</dhRecbto><cStat>100</cStat><xMotivo>Ok</xMotivo></infProt></protNFe></retConsSitNFe>"
        );
        assert_eq!(
            wrap(&mismatched_sit).parse_protocol_query(),
            Err(NfeError::SefazEnvironmentMismatch)
        );

        let bad_inut_order = format!(
            "<retInutNFe xmlns=\"{NFE_NAMESPACE}\" versao=\"4.00\"><infInut><tpAmb>2</tpAmb><cStat>102</cStat><verAplic>SP</verAplic><xMotivo>Ok</xMotivo><cUF>35</cUF><dhRecbto>2026-12-02T12:00:00-03:00</dhRecbto></infInut></retInutNFe>"
        );
        assert!(!super::super::tests::validate_test_xsd(
            &bad_inut_order,
            "Inutilizacao_NFe_v4.00/retInutNFe_v4.00.xsd",
        )
        .status
        .success());
        assert_eq!(
            wrap(&bad_inut_order).parse_inutilization(),
            Err(NfeError::InvalidSefazResponse)
        );
    }

    #[test]
    fn rejects_invalid_receipt_and_access_key_inputs() {
        assert!(!valid_numeric_identifier("12<script>", 15));
        assert!(!valid_numeric_identifier("", 15));
    }
}
