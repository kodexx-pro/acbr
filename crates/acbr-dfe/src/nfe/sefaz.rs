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

use reqwest::{
    blocking::{Client, ClientBuilder},
    header::{HeaderValue, ACCEPT, CONTENT_TYPE},
    redirect::Policy,
    tls::{Identity, Version},
    Url,
};

use super::NfeError;

const MAX_CERTIFICATE_BYTES: u64 = 16 * 1024 * 1024;
const MAX_RESPONSE_BYTES: u64 = 2 * 1024 * 1024;
const SOAP12_NAMESPACE: &str = "http://www.w3.org/2003/05/soap-envelope";

/// Ambiente explicitamente escolhido. Não há ambiente padrão.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SefazEnvironment {
    Homologation,
    Production,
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
}

impl A1Identity {
    /// Importa `.pfx`/`.p12` codificado em DER. A senha é usada somente durante
    /// a importação e não é retida nem incluída em mensagens de erro.
    pub fn from_pkcs12_der(container: &[u8], password: &str) -> Result<Self, NfeError> {
        if container.is_empty() || container.len() as u64 > MAX_CERTIFICATE_BYTES {
            return Err(NfeError::InvalidPkcs12);
        }
        let identity =
            Identity::from_pkcs12_der(container, password).map_err(|_| NfeError::InvalidPkcs12)?;
        Ok(Self { identity })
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
}

/// Metadados exigidos pelo cabeçalho de serviço do MOC. Namespaces e ação
/// variam por WSDL, portanto são parâmetros explícitos e nunca adivinhados.
pub struct SefazOperation {
    action: String,
    header_namespace: String,
    body_namespace: String,
    data_version: String,
    c_uf: String,
}

impl SefazOperation {
    pub fn new(
        action: &str,
        header_namespace: &str,
        body_namespace: &str,
        data_version: &str,
        c_uf: &str,
    ) -> Result<Self, NfeError> {
        if !is_http_uri(action)
            || !is_http_uri(header_namespace)
            || !is_http_uri(body_namespace)
            || data_version.is_empty()
            || data_version.len() > 16
            || !data_version
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'.')
            || c_uf.len() != 2
            || !c_uf.bytes().all(|b| b.is_ascii_digit())
        {
            return Err(NfeError::InvalidSefazRequest);
        }
        Ok(Self {
            action: action.to_owned(),
            header_namespace: header_namespace.to_owned(),
            body_namespace: body_namespace.to_owned(),
            data_version: data_version.to_owned(),
            c_uf: c_uf.to_owned(),
        })
    }

    fn soap_envelope(&self, payload_xml: &str) -> Result<String, NfeError> {
        ua_cryptography_xml_c14n::roxmltree::Document::parse(payload_xml)
            .map_err(|_| NfeError::InvalidSefazRequest)?;
        Ok(format!(
            "<soap12:Envelope xmlns:soap12=\"{SOAP12_NAMESPACE}\"><soap12:Header><nfeCabecMsg xmlns=\"{}\"><versaoDados>{}</versaoDados><cUF>{}</cUF></nfeCabecMsg></soap12:Header><soap12:Body><nfeDadosMsg xmlns=\"{}\">{}</nfeDadosMsg></soap12:Body></soap12:Envelope>",
            xml_escape(&self.header_namespace),
            xml_escape(&self.data_version),
            self.c_uf,
            xml_escape(&self.body_namespace),
            payload_xml
        ))
    }

    fn content_type(&self) -> Result<HeaderValue, NfeError> {
        HeaderValue::from_str(&format!(
            "application/soap+xml; charset=utf-8; action=\"{}\"",
            self.action
        ))
        .map_err(|_| NfeError::InvalidSefazRequest)
    }
}

/// Cliente sem operação implícita: endpoint, ambiente, certificado e timeout
/// precisam ser escolhidos pelo chamador. Redirecionamentos são desativados
/// para impedir o encaminhamento da identidade mTLS a outro host.
pub struct SefazClient {
    endpoint: SefazEndpoint,
    client: Client,
}

impl SefazClient {
    pub fn new(
        endpoint: SefazEndpoint,
        identity: A1Identity,
        timeout: Duration,
    ) -> Result<Self, NfeError> {
        if timeout.is_zero() || timeout > Duration::from_secs(300) {
            return Err(NfeError::SefazClientConfiguration);
        }
        let client = ClientBuilder::new()
            .identity(identity.identity)
            .https_only(true)
            .min_tls_version(Version::TLS_1_2)
            .redirect(Policy::none())
            .timeout(timeout)
            .build()
            .map_err(|_| NfeError::SefazClientConfiguration)?;
        Ok(Self { endpoint, client })
    }

    pub fn endpoint(&self) -> &SefazEndpoint {
        &self.endpoint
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

/// Resposta bruta do serviço. Pode conter dados fiscais; evite imprimi-la em
/// logs e não a exponha em erros de aplicação.
pub struct SefazResponse {
    pub environment: SefazEnvironment,
    pub status: u16,
    pub body: String,
}

fn is_http_uri(value: &str) -> bool {
    (value.starts_with("https://") || value.starts_with("http://"))
        && !value.bytes().any(|b| b.is_ascii_control() || b == b'"')
}

fn xml_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('"', "&quot;")
        .replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEST_P12: &[u8] = include_bytes!("testdata/test-identity.p12");
    const TEST_PASSWORD: &str = "fixture-password";

    #[test]
    fn reads_test_pkcs12_and_hides_bad_password_details() {
        assert!(A1Identity::from_pkcs12_der(TEST_P12, TEST_PASSWORD).is_ok());
        let fixture_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("src")
            .join("nfe")
            .join("testdata")
            .join("test-identity.p12");
        assert!(A1Identity::from_pkcs12_file(&fixture_path, TEST_PASSWORD).is_ok());
        let error = A1Identity::from_pkcs12_der(TEST_P12, "wrong-password")
            .err()
            .unwrap();
        assert_eq!(error, NfeError::InvalidPkcs12);
        assert!(!error.to_string().contains("wrong-password"));
        let error = A1Identity::from_pkcs12_file(&fixture_path, "wrong-password")
            .err()
            .unwrap();
        assert_eq!(error, NfeError::InvalidPkcs12);
        assert!(!error.to_string().contains("wrong-password"));
    }

    #[test]
    fn rejects_invalid_pkcs12_without_echoing_input() {
        let error = A1Identity::from_pkcs12_der(b"not a certificate", "secret")
            .err()
            .unwrap();
        assert_eq!(error, NfeError::InvalidPkcs12);
        assert!(!error.to_string().contains("secret"));
    }

    #[test]
    fn endpoint_requires_https_and_explicit_environment() {
        assert!(SefazEndpoint::new(
            SefazEnvironment::Homologation,
            "http://homolog.example.gov.br/ws"
        )
        .is_err());
        assert!(SefazEndpoint::new(
            SefazEnvironment::Production,
            "https://user:password@nfe.example.gov.br/ws"
        )
        .is_err());
        let endpoint = SefazEndpoint::new(
            SefazEnvironment::Homologation,
            "https://homolog.example.gov.br/ws",
        )
        .unwrap();
        assert_eq!(endpoint.environment(), SefazEnvironment::Homologation);
        assert_eq!(endpoint.url().host_str(), Some("homolog.example.gov.br"));
        let production = SefazEndpoint::new(
            SefazEnvironment::Production,
            "https://nfe.example.gov.br/ws",
        )
        .unwrap();
        assert_eq!(production.environment(), SefazEnvironment::Production);
    }

    #[test]
    fn creates_soap12_envelope_with_explicit_service_namespaces() {
        let operation = SefazOperation::new(
            "https://nfe.example.gov.br/NFeAutorizacao4",
            "http://www.portalfiscal.inf.br/nfe/wsdl/NFeAutorizacao4",
            "http://www.portalfiscal.inf.br/nfe/wsdl/NFeAutorizacao4",
            "4.00",
            "35",
        )
        .unwrap();
        let body = operation
            .soap_envelope("<enviNFe versao=\"4.00\"/>")
            .unwrap();
        assert!(body.contains("http://www.w3.org/2003/05/soap-envelope"));
        assert!(body.contains("<versaoDados>4.00</versaoDados><cUF>35</cUF>"));
        assert!(body.contains("<nfeDadosMsg xmlns=\"http://www.portalfiscal.inf.br/nfe/wsdl/NFeAutorizacao4\"><enviNFe"));
        assert!(operation.soap_envelope("<invalid>").is_err());
    }

    #[test]
    fn soap_action_is_quoted_in_soap12_content_type() {
        let operation = SefazOperation::new(
            "https://nfe.example.gov.br/NFeStatusServico4",
            "https://nfe.example.gov.br/wsdl",
            "https://nfe.example.gov.br/wsdl",
            "4.00",
            "35",
        )
        .unwrap();
        assert_eq!(
            operation.content_type().unwrap(),
            "application/soap+xml; charset=utf-8; action=\"https://nfe.example.gov.br/NFeStatusServico4\""
        );
        assert!(
            SefazOperation::new("bad\r\naction", "http://a", "http://b", "4.00", "35").is_err()
        );
    }
}
