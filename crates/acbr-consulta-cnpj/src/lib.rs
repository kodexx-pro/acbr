// SPDX-License-Identifier: LGPL-2.1-or-later
//! Consulta CNPJ por provedores compatíveis com a unit ACBrConsultaCNPJ.
//! O consumidor fornece o transporte HTTP; a crate não depende de runtime ou TLS específico.
use acbr_validador::validar_cnpj;
use serde_json::Value;
use std::collections::BTreeMap;

pub const BRASIL_API_URL: &str = "https://brasilapi.com.br/api/cnpj/v1/";
pub const RECEITA_WS_URL: &str = "https://receitaws.com.br/v1/cnpj/";
pub const CNPJ_WS_PUBLIC_URL: &str = "https://publica.cnpj.ws/cnpj/";
pub const CNPJ_WS_COMMERCIAL_URL: &str = "https://comercial.cnpj.ws/cnpj/";
pub const MINHA_RECEITA_URL: &str = "https://minhareceita.org/";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Provider {
    #[default]
    None,
    BrasilApi,
    ReceitaWs,
    CnpjWs,
    MinhaReceita,
}
impl Provider {
    pub fn as_pascal_name(self) -> &'static str {
        match self {
            Self::None => "cwsNenhum",
            Self::BrasilApi => "cwsBrasilAPI",
            Self::ReceitaWs => "cwsReceitaWS",
            Self::CnpjWs => "cwsCNPJWS",
            Self::MinhaReceita => "cwsMinhaReceita",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpRequest {
    pub method: String,
    pub url: String,
    pub headers: BTreeMap<String, String>,
    pub proxy_host: String,
    pub proxy_port: String,
    pub proxy_user: String,
    pub proxy_password: String,
}
impl HttpRequest {
    pub fn add_header_param(
        &mut self,
        name: impl Into<String>,
        value: impl Into<String>,
    ) -> &mut Self {
        self.headers.insert(name.into(), value.into());
        self
    }
    pub fn clear_header_params(&mut self) {
        self.headers.clear();
    }
    fn get(url: String) -> Self {
        Self {
            method: "GET".into(),
            url,
            headers: BTreeMap::new(),
            proxy_host: String::new(),
            proxy_port: String::new(),
            proxy_user: String::new(),
            proxy_password: String::new(),
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpResponse {
    pub status: u16,
    pub body: String,
    pub status_text: String,
}
pub trait HttpTransport {
    fn send(&mut self, request: &HttpRequest) -> Result<HttpResponse, String>;
}
impl<F> HttpTransport for F
where
    F: FnMut(&HttpRequest) -> Result<HttpResponse, String>,
{
    fn send(&mut self, request: &HttpRequest) -> Result<HttpResponse, String> {
        self(request)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConsultaError {
    InvalidCnpj(String),
    ProviderNotSelected,
    Transport(String),
    Json(String),
    ProviderResponse { status: u16, message: String },
}
impl std::fmt::Display for ConsultaError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidCnpj(s) => write!(f, "CNPJ inválido: {s}"),
            Self::ProviderNotSelected => write!(f, "selecione um provedor de consulta CNPJ"),
            Self::Transport(s) => write!(f, "falha HTTP: {s}"),
            Self::Json(s) => write!(f, "resposta JSON inválida: {s}"),
            Self::ProviderResponse { status, message } => {
                write!(f, "erro HTTP {status}: {message}")
            }
        }
    }
}
impl std::error::Error for ConsultaError {}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CivilDate {
    pub year: i32,
    pub month: u8,
    pub day: u8,
}
impl CivilDate {
    pub fn parse(s: &str) -> Option<Self> {
        let s = s.trim();
        if !s.is_ascii() {
            return None;
        }
        let (y, m, d) = if s.len() >= 10 && s.as_bytes().get(4) == Some(&b'-') {
            (&s[0..4], &s[5..7], &s[8..10])
        } else if s.len() >= 10 && s.as_bytes().get(2) == Some(&b'/') {
            (&s[6..10], &s[3..5], &s[0..2])
        } else {
            return None;
        };
        let date = Self {
            year: y.parse().ok()?,
            month: m.parse().ok()?,
            day: d.parse().ok()?,
        };
        if date.year < 1
            || !(1..=12).contains(&date.month)
            || date.day < 1
            || date.day > days_in_month(date.year, date.month)
        {
            None
        } else {
            Some(date)
        }
    }
}
fn days_in_month(y: i32, m: u8) -> u8 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if y % 400 == 0 || (y % 4 == 0 && y % 100 != 0) {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Shareholder {
    pub code: String,
    pub name: String,
    pub qualification: String,
    pub representative_code: String,
    pub representative: String,
    pub representative_qualification: String,
}
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Company {
    pub natureza_juridica: String,
    pub empresa_tipo: String,
    pub abertura: Option<CivilDate>,
    pub razao_social: String,
    pub fantasia: String,
    pub porte: String,
    pub cnae_principal: String,
    pub cnaes_secundarios: Vec<String>,
    pub endereco: String,
    pub numero: String,
    pub complemento: String,
    pub cep: String,
    pub bairro: String,
    pub cidade: String,
    pub uf: String,
    pub situacao: String,
    pub situacao_especial: String,
    pub cnpj: String,
    pub data_situacao: Option<CivilDate>,
    pub data_situacao_especial: Option<CivilDate>,
    pub email: String,
    pub telefone: String,
    pub efr: String,
    pub motivo_situacao_cadastral: String,
    pub codigo_ibge: String,
    pub inscricao_estadual: String,
    pub capital_social: f64,
    pub simples: bool,
    pub data_opcao_simples: Option<CivilDate>,
    pub data_exclusao_simples: Option<CivilDate>,
    pub mei: bool,
    pub data_opcao_mei: Option<CivilDate>,
    pub data_exclusao_mei: Option<CivilDate>,
    pub qsa: Vec<Shareholder>,
}
impl Company {
    pub fn ibge_uf(&self) -> String {
        self.codigo_ibge.chars().take(2).collect()
    }
    fn clear(&mut self) {
        *self = Self::default();
    }
}

pub struct ConsultaCnpj<T: HttpTransport> {
    pub provider: Provider,
    pub username: String,
    pub password: String,
    pub max_data_lag_days: i32,
    pub proxy_host: String,
    pub proxy_port: String,
    pub proxy_user: String,
    pub proxy_password: String,
    pub pesquisar_ibge: bool,
    pub cnpj: String,
    pub ini_servicos: String,
    pub remover_espacos_duplos: bool,
    pub captcha: String,
    pub company: Company,
    pub http_response: String,
    pub http_result_code: u16,
    transport: T,
}
impl<T: HttpTransport> ConsultaCnpj<T> {
    pub fn new(transport: T) -> Self {
        Self {
            provider: Provider::None,
            username: String::new(),
            password: String::new(),
            max_data_lag_days: 999,
            proxy_host: String::new(),
            proxy_port: String::new(),
            proxy_user: String::new(),
            proxy_password: String::new(),
            pesquisar_ibge: false,
            cnpj: String::new(),
            ini_servicos: String::new(),
            remover_espacos_duplos: false,
            captcha: String::new(),
            company: Company::default(),
            http_response: String::new(),
            http_result_code: 0,
            transport,
        }
    }
    pub fn clear(&mut self) {
        self.company.clear();
        self.cnpj.clear();
        self.http_response.clear();
        self.http_result_code = 0;
    }
    pub fn consulta(&mut self, cnpj: &str) -> Result<bool, ConsultaError> {
        let normalized: String = cnpj.chars().filter(|c| c.is_ascii_digit()).collect();
        if let Err(err) = validar_cnpj(cnpj) {
            return Err(ConsultaError::InvalidCnpj(format!("{err:?}")));
        }
        if self.provider == Provider::None {
            return Err(ConsultaError::ProviderNotSelected);
        }
        self.clear();
        self.cnpj = normalized.clone();
        let mut request = self.make_request(&normalized);
        request.proxy_host = self.proxy_host.clone();
        request.proxy_port = self.proxy_port.clone();
        request.proxy_user = self.proxy_user.clone();
        request.proxy_password = self.proxy_password.clone();
        let response = self
            .transport
            .send(&request)
            .map_err(ConsultaError::Transport)?;
        self.http_response = response.body.clone();
        self.http_result_code = response.status;
        let parsed = parse_provider(
            self.provider,
            response.status,
            &response.body,
            &response.status_text,
        )?;
        if let Some(company) = parsed {
            self.cnpj = company.cnpj.clone();
            self.company = company;
            Ok(true)
        } else {
            Ok(false)
        }
    }
    pub fn make_request(&self, cnpj: &str) -> HttpRequest {
        let id: String = cnpj.chars().filter(|c| c.is_ascii_digit()).collect();
        let mut req = match self.provider {
            Provider::BrasilApi => HttpRequest::get(format!("{BRASIL_API_URL}{id}")),
            Provider::ReceitaWs => {
                let mut r = HttpRequest::get(format!("{RECEITA_WS_URL}{id}"));
                if !self.username.is_empty() {
                    r.url.push_str(&format!("/days/{}", self.max_data_lag_days));
                    r.headers
                        .insert("Authorization".into(), format!("Bearer {}", self.username));
                }
                r
            }
            Provider::CnpjWs => {
                let mut r = HttpRequest::get(format!(
                    "{}{id}",
                    if self.username.is_empty() {
                        CNPJ_WS_PUBLIC_URL
                    } else {
                        CNPJ_WS_COMMERCIAL_URL
                    }
                ));
                if !self.username.is_empty() {
                    r.headers
                        .insert("x_api_token".into(), self.username.clone());
                }
                r
            }
            Provider::MinhaReceita => HttpRequest::get(format!("{MINHA_RECEITA_URL}{id}")),
            Provider::None => HttpRequest::get(String::new()),
        };
        req.headers
            .entry("Accept".into())
            .or_insert_with(|| "application/json".into());
        req
    }
}
fn field<'a>(v: &'a Value, key: &str) -> &'a Value {
    &v[key]
}
fn text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        _ => String::new(),
    }
}
fn strf(v: &Value, key: &str) -> String {
    text(field(v, key))
}
fn obj<'a>(v: &'a Value, key: &str) -> &'a Value {
    field(v, key)
}
fn date(v: &Value, key: &str) -> Option<CivilDate> {
    CivilDate::parse(&strf(v, key))
}
fn float(v: &Value, key: &str) -> f64 {
    field(v, key)
        .as_f64()
        .or_else(|| text(field(v, key)).replace(',', ".").parse().ok())
        .unwrap_or(0.0)
}
fn boolean(v: &Value, key: &str) -> bool {
    match field(v, key) {
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_i64().unwrap_or(0) != 0,
        Value::String(s) => matches!(s.to_ascii_lowercase().as_str(), "true" | "sim" | "1"),
        _ => false,
    }
}
fn array<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    field(v, key).as_array().map(Vec::as_slice).unwrap_or(&[])
}
fn digits(s: &str) -> String {
    s.chars().filter(|c| c.is_ascii_digit()).collect()
}
fn cnae(code: &Value, description: &Value) -> String {
    let a = text(code);
    let b = text(description);
    if a.is_empty() {
        b
    } else if b.is_empty() {
        a
    } else {
        format!("{a} {b}")
    }
}
fn error_text(body: &Value, fallback: &str) -> String {
    for k in ["message", "detalhes", "detail", "error", "titulo", "status"] {
        let s = strf(body, k);
        if !s.trim().is_empty() {
            return s;
        }
    }
    fallback.to_owned()
}
fn parse_provider(
    provider: Provider,
    status: u16,
    body: &str,
    status_text: &str,
) -> Result<Option<Company>, ConsultaError> {
    let v: Value = serde_json::from_str(body).map_err(|e| {
        if status >= 300 {
            ConsultaError::ProviderResponse {
                status,
                message: if status_text.is_empty() {
                    body.to_owned()
                } else {
                    status_text.to_owned()
                },
            }
        } else {
            ConsultaError::Json(e.to_string())
        }
    })?;
    if status >= 300 {
        return Err(ConsultaError::ProviderResponse {
            status,
            message: error_text(&v, status_text),
        });
    }
    let parsed = match provider {
        Provider::BrasilApi | Provider::MinhaReceita => {
            if status != 200 {
                return Ok(None);
            }
            let mut c = Company::default();
            c.razao_social = strf(&v, "razao_social");
            c.cnpj = strf(&v, "cnpj");
            c.fantasia = strf(&v, "nome_fantasia");
            c.abertura = date(&v, "data_inicio_atividade");
            c.porte = strf(&v, "porte");
            c.cnae_principal = cnae(field(&v, "cnae_fiscal"), field(&v, "cnae_fiscal_descricao"));
            c.cnaes_secundarios = array(&v, "cnaes_secundarios")
                .iter()
                .map(|x| cnae(field(x, "codigo"), field(x, "descricao")))
                .collect();
            c.qsa = array(&v, "qsa")
                .iter()
                .map(|x| Shareholder {
                    code: strf(x, "identificador_de_socio"),
                    name: strf(x, "nome_socio"),
                    qualification: strf(x, "qualificacao_socio"),
                    representative_code: strf(x, "codigo_qualificacao_representante_legal"),
                    representative: strf(x, "nome_representante_legal"),
                    representative_qualification: strf(x, "qualificacao_representante_legal"),
                })
                .collect();
            c.empresa_tipo = strf(&v, "descricao_identificador_matriz_filial");
            let logradouro = [
                strf(&v, "descricao_tipo_de_logradouro"),
                strf(&v, "logradouro"),
            ]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
            c.endereco = logradouro.trim().to_owned();
            c.numero = strf(&v, "numero");
            c.complemento = strf(&v, "complemento");
            c.cep = digits(&strf(&v, "cep"));
            if !c.cep.is_empty() {
                c.cep = format!("{:0>8}", c.cep);
            }
            c.bairro = strf(&v, "bairro");
            c.cidade = strf(&v, "municipio");
            c.codigo_ibge = strf(&v, "codigo_municipio_ibge");
            c.uf = strf(&v, "uf");
            c.situacao = strf(&v, "descricao_situacao_cadastral");
            c.situacao_especial = strf(&v, "situacao_especial");
            c.data_situacao = date(&v, "data_situacao_cadastral");
            c.data_situacao_especial = date(&v, "data_situacao_especial");
            c.natureza_juridica = text(field(&v, "codigo_natureza_juridica"));
            c.email = strf(&v, "email");
            c.telefone = strf(&v, "ddd_telefone_1");
            c.capital_social = float(&v, "capital_social");
            c.simples = boolean(&v, "opcao_pelo_simples");
            c.data_opcao_simples = date(&v, "data_opcao_pelo_simples");
            c.data_exclusao_simples = date(&v, "data_exclusao_do_simples");
            c.mei = boolean(&v, "opcao_pelo_mei");
            c.data_opcao_mei = date(&v, "data_opcao_pelo_mei");
            c.data_exclusao_mei = date(&v, "data_exclusao_do_mei");
            c.motivo_situacao_cadastral = strf(&v, "descricao_motivo_situacao_cadastral");
            Some(c)
        }
        Provider::ReceitaWs => {
            if strf(&v, "status") != "OK" {
                return Err(ConsultaError::ProviderResponse {
                    status,
                    message: error_text(&v, "status diferente de OK"),
                });
            }
            let mut c = Company::default();
            c.razao_social = strf(&v, "nome");
            c.cnpj = strf(&v, "cnpj");
            c.fantasia = strf(&v, "fantasia");
            c.abertura = CivilDate::parse(&strf(&v, "abertura"));
            c.porte = strf(&v, "porte");
            c.cnae_principal = array(&v, "atividade_principal")
                .first()
                .map(|x| cnae(field(x, "code"), field(x, "text")))
                .unwrap_or_default();
            c.cnaes_secundarios = array(&v, "atividades_secundarias")
                .iter()
                .map(|x| cnae(field(x, "code"), field(x, "text")))
                .collect();
            c.qsa = array(&v, "qsa")
                .iter()
                .map(|x| Shareholder {
                    name: strf(x, "nome"),
                    qualification: strf(x, "qual"),
                    ..Default::default()
                })
                .collect();
            c.empresa_tipo = strf(&v, "tipo");
            c.endereco = strf(&v, "logradouro");
            c.numero = strf(&v, "numero");
            c.complemento = strf(&v, "complemento");
            c.cep = digits(&strf(&v, "cep"));
            c.bairro = strf(&v, "bairro");
            c.cidade = strf(&v, "municipio");
            c.uf = strf(&v, "uf");
            c.situacao = strf(&v, "situacao");
            c.situacao_especial = strf(&v, "situacao_especial");
            c.data_situacao = CivilDate::parse(&strf(&v, "data_situacao"));
            c.data_situacao_especial = CivilDate::parse(&strf(&v, "data_situacao_especial"));
            c.natureza_juridica = strf(&v, "natureza_juridica");
            c.email = strf(&v, "email");
            c.telefone = strf(&v, "telefone");
            c.efr = strf(&v, "efr");
            c.motivo_situacao_cadastral = strf(&v, "motivo_situacao");
            c.capital_social = float(&v, "capital_social");
            let simples = obj(&v, "simples");
            c.simples = boolean(simples, "optante");
            c.data_opcao_simples = date(simples, "data_opcao");
            c.data_exclusao_simples = date(simples, "data_exclusao");
            let mei = obj(&v, "simei");
            c.mei = boolean(mei, "optante");
            c.data_opcao_mei = date(mei, "data_opcao");
            c.data_exclusao_mei = date(mei, "data_exclusao");
            Some(c)
        }
        Provider::CnpjWs => {
            if !strf(&v, "status").is_empty() {
                let title = strf(&v, "titulo");
                if !title.trim().is_empty() {
                    return Err(ConsultaError::ProviderResponse {
                        status,
                        message: format!("{} {}", strf(&v, "status"), error_text(&v, "")),
                    });
                }
                return Ok(None);
            }
            let mut c = Company::default();
            c.razao_social = strf(&v, "razao_social");
            c.porte = strf(obj(&v, "porte"), "descricao");
            c.natureza_juridica = strf(obj(&v, "natureza_juridica"), "descricao");
            let est = obj(&v, "estabelecimento");
            c.cnpj = strf(est, "cnpj");
            c.fantasia = strf(est, "nome_fantasia");
            c.abertura = date(est, "data_inicio_atividade");
            c.endereco = strf(est, "logradouro");
            let tipo = strf(est, "tipo_logradouro");
            if !tipo.is_empty()
                && !c
                    .endereco
                    .to_ascii_uppercase()
                    .starts_with(&tipo.to_ascii_uppercase())
            {
                c.endereco = format!("{tipo} {}", c.endereco).trim().to_owned();
            }
            c.numero = strf(est, "numero");
            c.complemento = strf(est, "complemento");
            c.cep = digits(&strf(est, "cep"));
            c.bairro = strf(est, "bairro");
            c.email = strf(est, "email");
            c.telefone = format!("{}{}", strf(est, "ddd1"), strf(est, "telefone1"));
            c.situacao = strf(est, "situacao_cadastral");
            c.data_situacao = date(est, "data_situacao_cadastral");
            c.empresa_tipo = strf(est, "tipo");
            c.situacao_especial = strf(est, "situacao_especial");
            c.data_situacao_especial = date(est, "data_situacao_especial");
            c.cidade = strf(obj(est, "cidade"), "nome");
            c.uf = strf(obj(est, "estado"), "sigla");
            c.codigo_ibge = strf(obj(est, "cidade"), "ibge_id");
            c.capital_social = float(&v, "capital_social");
            let simples = obj(&v, "simples");
            c.simples = strf(simples, "simples") == "Sim";
            c.data_opcao_simples = date(simples, "data_opcao_simples");
            c.data_exclusao_simples = date(simples, "data_exclusao_simples");
            c.mei = strf(simples, "mei") == "Sim";
            c.data_opcao_mei = date(simples, "data_opcao_mei");
            c.data_exclusao_mei = date(simples, "data_exclusao_mei");
            let principal = obj(est, "atividade_principal");
            c.cnae_principal = cnae(field(principal, "id"), field(principal, "descricao"));
            c.cnaes_secundarios = array(est, "atividades_secundarias")
                .iter()
                .map(|x| cnae(field(x, "id"), field(x, "descricao")))
                .collect();
            for ie in array(est, "inscricoes_estaduais") {
                if boolean(ie, "ativo") && strf(obj(ie, "estado"), "sigla") == c.uf {
                    c.inscricao_estadual = strf(ie, "inscricao_estadual");
                }
            }
            let motivo = obj(&v, "motivo_situacao_cadastral");
            if !motivo.is_null() {
                c.motivo_situacao_cadastral =
                    format!("{} {}", strf(motivo, "id"), strf(motivo, "descricao"))
                        .trim()
                        .to_owned();
            }
            c.qsa = array(&v, "socios")
                .iter()
                .map(|x| {
                    let q = obj(x, "qualificacao_socio");
                    let qr = obj(x, "qualificacao_representante");
                    Shareholder {
                        code: strf(q, "id"),
                        name: strf(x, "nome"),
                        qualification: strf(q, "descricao"),
                        representative_code: strf(qr, "id"),
                        representative: strf(x, "nome_representante"),
                        representative_qualification: strf(qr, "descricao"),
                    }
                })
                .collect();
            Some(c)
        }
        Provider::None => return Err(ConsultaError::ProviderNotSelected),
    };
    Ok(parsed)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn client(
        provider: Provider,
        body: &'static str,
        status: u16,
    ) -> ConsultaCnpj<impl HttpTransport> {
        let mut c = ConsultaCnpj::new(move |_req: &HttpRequest| {
            Ok(HttpResponse {
                status,
                body: body.into(),
                status_text: "OK".into(),
            })
        });
        c.provider = provider;
        c
    }
    const CNPJ: &str = "11222333000181";
    #[test]
    fn validates_input_and_requires_provider() {
        let mut c = ConsultaCnpj::new(|_: &HttpRequest| Err("should not be called".into()));
        assert!(matches!(
            c.consulta("123").unwrap_err(),
            ConsultaError::InvalidCnpj(_)
        ));
        assert!(matches!(
            c.consulta("abc11.222.333/0001-81").unwrap_err(),
            ConsultaError::InvalidCnpj(_)
        ));
        assert_eq!(
            c.consulta("11.222.333/0001-81").unwrap_err(),
            ConsultaError::ProviderNotSelected
        );
    }
    #[test]
    fn parses_brasil_api_fields() {
        let body = r#"{"cnpj":"11222333000181","razao_social":"Empresa Exemplo","nome_fantasia":"Loja","data_inicio_atividade":"2001-02-03","porte":"ME","cnae_fiscal":4711302,"cnae_fiscal_descricao":"Comércio","cnaes_secundarios":[{"codigo":123,"descricao":"Outro"}],"descricao_tipo_de_logradouro":"Rua","logradouro":"das Flores","cep":89801000,"codigo_municipio_ibge":4204202,"municipio":"Chapecó","uf":"SC","opcao_pelo_simples":true,"qsa":[{"nome_socio":"Sócio","qualificacao_socio":"Administrador"}]}"#;
        let mut c = client(Provider::BrasilApi, body, 200);
        assert!(c.consulta(CNPJ).unwrap());
        assert_eq!(c.company.endereco, "Rua das Flores");
        assert_eq!(c.company.cep, "89801000");
        assert_eq!(c.company.ibge_uf(), "42");
        assert_eq!(c.company.qsa[0].name, "Sócio");
        assert_eq!(
            c.company.abertura,
            Some(CivilDate {
                year: 2001,
                month: 2,
                day: 3
            })
        );
    }
    #[test]
    fn parses_receita_ws_dates_and_simple() {
        let body = r#"{"status":"OK","nome":"Empresa","cnpj":"11222333000181","abertura":"03/02/2001","atividade_principal":[{"code":"47","text":"Varejo"}],"simples":{"optante":true,"data_opcao":"01/01/2020"},"simei":{"optante":false}}"#;
        let mut c = client(Provider::ReceitaWs, body, 200);
        assert!(c.consulta(CNPJ).unwrap());
        assert_eq!(c.company.abertura.unwrap().day, 3);
        assert!(c.company.simples);
    }
    #[test]
    fn parses_cnpjws_nested_response() {
        let body = r#"{"razao_social":"Empresa","porte":{"descricao":"Pequena"},"natureza_juridica":{"descricao":"Sociedade"},"capital_social":"1200.50","estabelecimento":{"cnpj":"11222333000181","logradouro":"Rua A","tipo_logradouro":"Rua","cep":"89801000","cidade":{"nome":"Chapecó","ibge_id":"4204202"},"estado":{"sigla":"SC"},"atividade_principal":{"id":"47","descricao":"Varejo"},"inscricoes_estaduais":[{"ativo":true,"estado":{"sigla":"SC"},"inscricao_estadual":"123"}]},"simples":{"simples":"Sim","mei":"Não"},"socios":[]}"#;
        let mut c = client(Provider::CnpjWs, body, 200);
        assert!(c.consulta(CNPJ).unwrap());
        assert_eq!(c.company.uf, "SC");
        assert_eq!(c.company.inscricao_estadual, "123");
        assert_eq!(c.company.capital_social, 1200.50);
    }
    #[test]
    fn parses_minha_receita_response() {
        let body = r#"{"razao_social":"Empresa MR","cnpj":"11222333000181","nome_fantasia":"MR","data_inicio_atividade":"2001-02-03","cnae_fiscal":4711302,"cnae_fiscal_descricao":"Varejo","codigo_municipio_ibge":4204202,"municipio":"Chapecó","uf":"SC","natureza_juridica":"natureza","codigo_natureza_juridica":2062,"opcao_pelo_simples":true,"opcao_pelo_mei":false,"qsa":[]}"#;
        let mut c = client(Provider::MinhaReceita, body, 200);
        assert!(c.consulta(CNPJ).unwrap());
        assert_eq!(c.company.natureza_juridica, "2062");
        assert_eq!(c.company.cidade, "Chapecó");
        assert!(c.company.simples);
    }
    #[test]
    fn builds_auth_headers_and_urls() {
        let mut c = ConsultaCnpj::new(|_: &HttpRequest| Err("unused".into()));
        c.provider = Provider::CnpjWs;
        c.username = "token".into();
        let req = c.make_request(CNPJ);
        assert_eq!(req.url, format!("{CNPJ_WS_COMMERCIAL_URL}{CNPJ}"));
        assert_eq!(req.headers["x_api_token"], "token");
        c.provider = Provider::ReceitaWs;
        c.username = "secret".into();
        c.max_data_lag_days = 30;
        let req = c.make_request(CNPJ);
        assert!(req.url.ends_with("/days/30"));
        assert_eq!(req.headers["Authorization"], "Bearer secret");
    }
    #[test]
    fn maps_http_errors() {
        let mut c = client(Provider::BrasilApi, r#"{"message":"não encontrado"}"#, 404);
        assert!(matches!(
            c.consulta(CNPJ),
            Err(ConsultaError::ProviderResponse { status: 404, .. })
        ));
        assert_eq!(c.http_result_code, 404);
    }
}
