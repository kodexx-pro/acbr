// SPDX-License-Identifier: LGPL-2.1-or-later
//! Seleção de URL e cliente OAuth comum de serviços de boleto.
//! O transporte HTTP é injetado pelo consumidor.

use crate::conversion::{ambiente_boleto_ws_to_str, AmbienteWebService};
use std::cell::Cell;
use std::time::{Duration, SystemTime};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WebServiceError {
    UrlNaoDefinida(AmbienteWebService),
    ClientIdAusente,
    ClientSecretAusente,
    ScopeAusente,
    FalhaTransporte(String),
    JsonInvalido(String),
    TokenAusente,
    Http { status: u16, mensagem: String },
}
impl std::fmt::Display for WebServiceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UrlNaoDefinida(env) => write!(
                f,
                "A URL {} não foi definida para o método",
                ambiente_boleto_ws_to_str(*env)
            ),
            Self::ClientIdAusente => f.write_str("Client_ID não Informado"),
            Self::ClientSecretAusente => f.write_str("Client_Secret não Informado"),
            Self::ScopeAusente => f.write_str("Scope não Informado"),
            Self::FalhaTransporte(s) => write!(f, "Falha OAuth: {s}"),
            Self::JsonInvalido(s) => write!(f, "Resposta OAuth não é JSON válido: {s}"),
            Self::TokenAusente => f.write_str("Resposta OAuth sem access_token"),
            Self::Http { status, mensagem } => write!(f, "HTTP_Code={status} Erro={mensagem}"),
        }
    }
}
impl std::error::Error for WebServiceError {}

/// Base URLs por ambiente e path adicional, equivalente à classe TACBrBoletoWebServiceURL.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WebServiceUrls {
    pub producao: String,
    pub homologacao: String,
    pub sandbox: String,
    path_uri: String,
}
impl WebServiceUrls {
    pub fn clear(&mut self) {
        *self = Self::default();
    }
    pub fn set_path_uri(&mut self, path: impl Into<String>) {
        self.path_uri = path.into();
    }
    pub fn path_uri(&self) -> &str {
        &self.path_uri
    }
    /// Concatena sem normalizar barras, preservando o comportamento Pascal.
    pub fn get_url(&self, env: AmbienteWebService) -> Result<String, WebServiceError> {
        let base = match env {
            AmbienteWebService::Producao => &self.producao,
            AmbienteWebService::Homologacao => &self.homologacao,
            AmbienteWebService::Sandbox => &self.sandbox,
        };
        if base.trim().is_empty() {
            return Err(WebServiceError::UrlNaoDefinida(env));
        }
        Ok(format!("{base}{}", self.path_uri))
    }
}

/// Contexto mínimo equivalente ao `TACBrWebService` referenciado pela unit Pascal.
/// `Cell` preserva a leitura dinâmica do ambiente enquanto o URL object está vivo.
#[derive(Debug)]
pub struct ConfiguracaoAmbienteWebService {
    ambiente: Cell<AmbienteWebService>,
}
impl ConfiguracaoAmbienteWebService {
    pub fn new(ambiente: AmbienteWebService) -> Self {
        Self {
            ambiente: Cell::new(ambiente),
        }
    }
    pub fn ambiente(&self) -> AmbienteWebService {
        self.ambiente.get()
    }
    pub fn set_ambiente(&self, ambiente: AmbienteWebService) {
        self.ambiente.set(ambiente);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WebServiceUrlError {
    UrlNaoDefinida(AmbienteWebService),
}
impl std::fmt::Display for WebServiceUrlError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UrlNaoDefinida(env) => write!(
                f,
                "A URL {} não foi definida para o metodo",
                ambiente_boleto_ws_to_str(*env)
            ),
        }
    }
}
impl std::error::Error for WebServiceUrlError {}

/// Port integral da unit `ACBrBoletoWS.URL.pas`.
/// Guarda uma referência ao contexto, como a classe Delphi, para observar troca de ambiente.
#[derive(Debug)]
pub struct BoletoWebServiceUrl<'a> {
    boleto_ws: &'a ConfiguracaoAmbienteWebService,
    urls: WebServiceUrls,
}
impl<'a> BoletoWebServiceUrl<'a> {
    pub fn new(boleto_ws: &'a ConfiguracaoAmbienteWebService) -> Self {
        Self {
            boleto_ws,
            urls: WebServiceUrls::default(),
        }
    }
    pub fn clear(&mut self) {
        self.urls.clear();
    }
    pub fn set_path_uri(&mut self, path: impl Into<String>) {
        self.urls.set_path_uri(path);
    }
    pub fn path_uri(&self) -> &str {
        self.urls.path_uri()
    }
    pub fn url_producao(&self) -> &str {
        &self.urls.producao
    }
    pub fn set_url_producao(&mut self, url: impl Into<String>) {
        self.urls.producao = url.into();
    }
    pub fn url_homologacao(&self) -> &str {
        &self.urls.homologacao
    }
    pub fn set_url_homologacao(&mut self, url: impl Into<String>) {
        self.urls.homologacao = url.into();
    }
    pub fn url_sandbox(&self) -> &str {
        &self.urls.sandbox
    }
    pub fn set_url_sandbox(&mut self, url: impl Into<String>) {
        self.urls.sandbox = url.into();
    }
    pub fn get_url(&self) -> Result<String, WebServiceUrlError> {
        let env = self.boleto_ws.ambiente();
        self.urls
            .get_url(env)
            .map_err(|_| WebServiceUrlError::UrlNaoDefinida(env))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeaderOAuth {
    pub nome: String,
    pub valor: String,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequisicaoOAuth {
    pub url: String,
    pub content_type: String,
    pub authorization: Option<String>,
    pub headers: Vec<HeaderOAuth>,
    pub body: Option<String>,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RespostaOAuth {
    pub status: u16,
    pub body: String,
}
pub trait TransporteOAuth {
    fn post(&mut self, request: &RequisicaoOAuth) -> Result<RespostaOAuth, String>;
}
#[derive(Debug, Clone)]
pub struct ConfiguracaoOAuth {
    pub urls: WebServiceUrls,
    pub ambiente: AmbienteWebService,
    pub client_id: String,
    pub client_secret: String,
    pub exigir_client_secret: bool,
    pub grant_type: String,
    pub scope: String,
    pub parametros: String,
    pub content_type: String,
    pub payload: bool,
    pub authorization: Option<String>,
    pub headers: Vec<HeaderOAuth>,
}
impl Default for ConfiguracaoOAuth {
    fn default() -> Self {
        Self {
            urls: WebServiceUrls::default(),
            ambiente: AmbienteWebService::Homologacao,
            client_id: String::new(),
            client_secret: String::new(),
            exigir_client_secret: true,
            grant_type: "client_credentials".into(),
            scope: String::new(),
            parametros: String::new(),
            content_type: "application/x-www-form-urlencoded".into(),
            payload: false,
            authorization: None,
            headers: Vec::new(),
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenOAuth {
    pub valor: String,
    pub expira_em: Option<SystemTime>,
}
impl TokenOAuth {
    pub fn valido_em(&self, now: SystemTime) -> bool {
        !self.valor.is_empty() && self.expira_em.map(|d| d > now).unwrap_or(false)
    }
}
#[derive(Debug, Clone)]
pub struct ClienteOAuth {
    pub configuracao: ConfiguracaoOAuth,
    token: Option<TokenOAuth>,
    erro_comunicacao: Option<String>,
}
impl ClienteOAuth {
    pub fn new(configuracao: ConfiguracaoOAuth) -> Self {
        Self {
            configuracao,
            token: None,
            erro_comunicacao: None,
        }
    }
    pub fn token(&self) -> Option<&TokenOAuth> {
        self.token.as_ref()
    }
    pub fn erro_comunicacao(&self) -> Option<&str> {
        self.erro_comunicacao.as_deref()
    }
    pub fn force_new_token(&mut self) {
        self.token = None;
    }

    /// Constrói POST OAuth. Parâmetros explícitos do banco têm precedência.
    pub fn preparar_requisicao(&self) -> Result<RequisicaoOAuth, WebServiceError> {
        if self.configuracao.client_id.trim().is_empty() {
            return Err(WebServiceError::ClientIdAusente);
        }
        if self.configuracao.exigir_client_secret && self.configuracao.client_secret.is_empty() {
            return Err(WebServiceError::ClientSecretAusente);
        }
        let mut url = self.configuracao.urls.get_url(self.configuracao.ambiente)?;
        let params = if !self.configuracao.parametros.is_empty() {
            self.configuracao.parametros.clone()
        } else {
            if self.configuracao.scope.trim().is_empty() {
                return Err(WebServiceError::ScopeAusente);
            }
            let mut entries = vec![(
                "grant_type".to_owned(),
                self.configuracao.grant_type.clone(),
            )];
            let scope = decode_scope(&self.configuracao.scope);
            if !scope.is_empty() {
                entries.push(("scope".into(), scope));
            }
            entries
                .iter()
                .map(|(k, v)| format!("{}={}", encode(k), encode(v)))
                .collect::<Vec<_>>()
                .join("&")
        };
        let body = if self.configuracao.payload {
            Some(params)
        } else {
            url.push(if url.contains('?') { '&' } else { '?' });
            url.push_str(&params);
            None
        };
        Ok(RequisicaoOAuth {
            url,
            content_type: self.configuracao.content_type.clone(),
            authorization: Some(self.configuracao.authorization.clone().unwrap_or_else(|| {
                format!(
                    "Basic {}",
                    base64_encode(
                        format!(
                            "{}:{}",
                            self.configuracao.client_id, self.configuracao.client_secret
                        )
                        .as_bytes()
                    )
                )
            })),
            headers: self.configuracao.headers.clone(),
            body,
        })
    }

    /// Solicita e guarda token; cache e relógio podem ser controlados em testes.
    pub fn gerar_token<T: TransporteOAuth>(
        &mut self,
        transport: &mut T,
        now: SystemTime,
        force: bool,
    ) -> Result<&TokenOAuth, WebServiceError> {
        if !force
            && self
                .token
                .as_ref()
                .map(|t| t.valido_em(now))
                .unwrap_or(false)
        {
            return Ok(self.token.as_ref().expect("token valid"));
        }
        self.token = None;
        self.erro_comunicacao = None;
        let request = self.preparar_requisicao()?;
        let response = match transport.post(&request) {
            Ok(v) => v,
            Err(message) => {
                self.erro_comunicacao = Some(message.clone());
                return Err(WebServiceError::FalhaTransporte(message));
            }
        };
        let json = serde_json::from_str::<serde_json::Value>(response.body.trim());
        if !(200..=205).contains(&response.status) {
            let msg = json
                .as_ref()
                .ok()
                .and_then(|v| {
                    v.get("error_description")
                        .and_then(|x| x.as_str())
                        .or_else(|| v.get("error_title").and_then(|x| x.as_str()))
                })
                .unwrap_or(&response.body)
                .to_owned();
            let error = WebServiceError::Http {
                status: response.status,
                mensagem: msg,
            };
            self.erro_comunicacao = Some(error.to_string());
            return Err(error);
        }
        let json = match json {
            Ok(v) => v,
            Err(_) => {
                self.erro_comunicacao = Some(response.body.clone());
                return Err(WebServiceError::JsonInvalido(response.body));
            }
        };
        let value = json
            .get("access_token")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        if value.is_empty() {
            self.erro_comunicacao = Some("Resposta OAuth sem access_token".into());
            return Err(WebServiceError::TokenAusente);
        }
        let expiry = json
            .get("expires_in")
            .and_then(|v| v.as_u64())
            .and_then(|secs| now.checked_add(Duration::from_secs(secs)));
        self.token = Some(TokenOAuth {
            valor: value.into(),
            expira_em: expiry,
        });
        Ok(self.token.as_ref().unwrap())
    }
}

fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let a = chunk[0] as u32;
        let b = chunk.get(1).copied().unwrap_or(0) as u32;
        let c = chunk.get(2).copied().unwrap_or(0) as u32;
        let value = (a << 16) | (b << 8) | c;
        out.push(TABLE[((value >> 18) & 63) as usize] as char);
        out.push(TABLE[((value >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((value >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(value & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}

fn decode_scope(scope: &str) -> String {
    let b = scope.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let (Some(a), Some(c)) = (hex(b[i + 1]), hex(b[i + 2])) {
                out.push(a * 16 + c);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}
fn hex(v: u8) -> Option<u8> {
    match v {
        b'0'..=b'9' => Some(v - b'0'),
        b'a'..=b'f' => Some(v - b'a' + 10),
        b'A'..=b'F' => Some(v - b'A' + 10),
        _ => None,
    }
}
fn encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn complete_pascal_url_unit_tracks_environment_and_clears_all_urls() {
        let config = ConfiguracaoAmbienteWebService::new(AmbienteWebService::Producao);
        let mut urls = BoletoWebServiceUrl::new(&config);
        assert_eq!(urls.url_producao(), "");
        assert_eq!(
            urls.get_url().unwrap_err(),
            WebServiceUrlError::UrlNaoDefinida(AmbienteWebService::Producao)
        );
        assert_eq!(
            urls.get_url().unwrap_err().to_string(),
            "A URL Produção não foi definida para o metodo"
        );

        urls.set_url_producao("https://prod.test/");
        urls.set_url_homologacao("https://hml.test");
        urls.set_url_sandbox("https://sandbox.test");
        urls.set_path_uri("/oauth/token");
        assert_eq!(urls.get_url().unwrap(), "https://prod.test//oauth/token");
        config.set_ambiente(AmbienteWebService::Homologacao);
        assert_eq!(urls.get_url().unwrap(), "https://hml.test/oauth/token");
        config.set_ambiente(AmbienteWebService::Sandbox);
        assert_eq!(urls.get_url().unwrap(), "https://sandbox.test/oauth/token");

        urls.clear();
        assert_eq!(urls.url_producao(), "");
        assert_eq!(urls.url_homologacao(), "");
        assert_eq!(urls.url_sandbox(), "");
        assert_eq!(urls.path_uri(), "");
        assert_eq!(
            urls.get_url().unwrap_err(),
            WebServiceUrlError::UrlNaoDefinida(AmbienteWebService::Sandbox)
        );
    }

    #[test]
    fn url_selection_and_pascal_concatenation() {
        let mut urls = WebServiceUrls {
            producao: "https://api.test".into(),
            homologacao: "https://hml.test/".into(),
            sandbox: String::new(),
            path_uri: String::new(),
        };
        urls.set_path_uri("/token");
        assert_eq!(
            urls.get_url(AmbienteWebService::Producao).unwrap(),
            "https://api.test/token"
        );
        assert_eq!(
            urls.get_url(AmbienteWebService::Homologacao).unwrap(),
            "https://hml.test//token"
        );
        assert_eq!(
            urls.get_url(AmbienteWebService::Sandbox),
            Err(WebServiceError::UrlNaoDefinida(AmbienteWebService::Sandbox))
        );
        urls.clear();
        assert_eq!(urls.path_uri(), "");
    }
    #[test]
    fn requires_scope_unless_full_parameters_are_supplied() {
        let mut c = ConfiguracaoOAuth::default();
        c.urls.homologacao = "https://api.test/token".into();
        c.client_id = "id".into();
        c.client_secret = "secret".into();
        assert_eq!(
            ClienteOAuth::new(c.clone())
                .preparar_requisicao()
                .unwrap_err(),
            WebServiceError::ScopeAusente
        );
        c.parametros = "grant_type=client_credentials&assertion=jwt".into();
        assert_eq!(
            ClienteOAuth::new(c).preparar_requisicao().unwrap().url,
            "https://api.test/token?grant_type=client_credentials&assertion=jwt"
        );
    }

    #[test]
    fn builds_query_or_payload_and_decodes_scope() {
        let mut c = ConfiguracaoOAuth::default();
        c.urls.producao = "https://api.test/token".into();
        c.ambiente = AmbienteWebService::Producao;
        c.client_id = "id".into();
        c.client_secret = "secret".into();
        c.scope = "boleto%20read".into();
        let req = ClienteOAuth::new(c.clone()).preparar_requisicao().unwrap();
        assert_eq!(req.authorization.as_deref(), Some("Basic aWQ6c2VjcmV0"));
        assert_eq!(
            req.url,
            "https://api.test/token?grant_type=client_credentials&scope=boleto%20read"
        );
        assert_eq!(req.body, None);
        c.payload = true;
        let req = ClienteOAuth::new(c).preparar_requisicao().unwrap();
        assert_eq!(
            req.body.as_deref(),
            Some("grant_type=client_credentials&scope=boleto%20read")
        );
        assert_eq!(base64_encode(b"f"), "Zg==");
        assert_eq!(base64_encode(b"fo"), "Zm8=");
        assert_eq!(base64_encode(b"foo"), "Zm9v");
    }
    struct Stub {
        response: Option<RespostaOAuth>,
        request: Option<RequisicaoOAuth>,
    }
    impl TransporteOAuth for Stub {
        fn post(&mut self, request: &RequisicaoOAuth) -> Result<RespostaOAuth, String> {
            self.request = Some(request.clone());
            self.response
                .take()
                .ok_or_else(|| "missing response".into())
        }
    }
    #[test]
    fn caches_tokens_and_refreshes_when_forced() {
        let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1000);
        let mut c = ConfiguracaoOAuth::default();
        c.urls.producao = "https://api.test/token".into();
        c.ambiente = AmbienteWebService::Producao;
        c.client_id = "id".into();
        c.client_secret = "secret".into();
        c.scope = "boleto".into();
        let mut client = ClienteOAuth::new(c);
        let mut stub = Stub {
            response: Some(RespostaOAuth {
                status: 201,
                body: r#"{"access_token":"a","expires_in":60}"#.into(),
            }),
            request: None,
        };
        assert_eq!(
            client.gerar_token(&mut stub, now, false).unwrap().valor,
            "a"
        );
        assert_eq!(
            client
                .gerar_token(&mut stub, now + Duration::from_secs(2), false)
                .unwrap()
                .valor,
            "a"
        );
        stub.response = Some(RespostaOAuth {
            status: 200,
            body: r#"{"access_token":"b","expires_in":60}"#.into(),
        });
        assert_eq!(
            client
                .gerar_token(&mut stub, now + Duration::from_secs(2), true)
                .unwrap()
                .valor,
            "b"
        );
    }
    #[test]
    fn maps_http_errors_and_invalid_json() {
        let mut c = ConfiguracaoOAuth::default();
        c.urls.homologacao = "https://api.test/token".into();
        c.client_id = "id".into();
        c.client_secret = "secret".into();
        c.scope = "boleto".into();
        let mut client = ClienteOAuth::new(c);
        let mut stub = Stub {
            response: Some(RespostaOAuth {
                status: 401,
                body: r#"{"error_description":"unauthorized"}"#.into(),
            }),
            request: None,
        };
        assert_eq!(
            client
                .gerar_token(&mut stub, SystemTime::now(), false)
                .unwrap_err(),
            WebServiceError::Http {
                status: 401,
                mensagem: "unauthorized".into()
            }
        );
        stub.response = Some(RespostaOAuth {
            status: 500,
            body: "not-json".into(),
        });
        assert_eq!(
            client
                .gerar_token(&mut stub, SystemTime::now(), true)
                .unwrap_err(),
            WebServiceError::Http {
                status: 500,
                mensagem: "not-json".into()
            }
        );
        stub.response = Some(RespostaOAuth {
            status: 200,
            body: "not-json".into(),
        });
        assert!(matches!(
            client.gerar_token(&mut stub, SystemTime::now(), true),
            Err(WebServiceError::JsonInvalido(_))
        ));
    }
}
