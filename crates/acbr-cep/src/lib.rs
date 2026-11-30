// SPDX-License-Identifier: LGPL-2.1-or-later
//! Port do componente ACBrCEP com provedores e protocolos HTTP injetáveis.
use serde_json::Value;
use std::collections::BTreeMap;

pub const URL_BUSCAR_CEP: &str = "http://www.buscarcep.com.br/";
pub const URL_CEP_LIVRE: &str = "http://ceplivre.com.br/consultar/";
pub const URL_REPUBLICA_VIRTUAL: &str = "http://cep.republicavirtual.com.br/";
pub const URL_BASES4YOU: &str = "http://www.bases4you.com/wscep.php";
pub const URL_RN_SOLUCOES: &str = "http://www.rnsolucoes.com/wsRN.php?type=xml";
pub const URL_KINGHOST: &str = "http://webservice.kinghost.net/";
pub const URL_BYJG: &str = "http://www.byjg.com.br/site/webservice.php/ws/cep";
pub const URL_DEVMEDIA: &str = "http://www.devmedia.com.br/api/cep/service/";
pub const URL_VIACEP: &str = "https://viacep.com.br/ws/";
pub const URL_CORREIOS_SIGEP: &str =
    "https://apps.correios.com.br/SigepMasterJPA/AtendeClienteService/AtendeCliente?wsdl";
pub const URL_CEP_ABERTO: &str = "http://www.cepaberto.com/api/v3/";
pub const URL_WSCEP: &str = "http://api.wscep.com/cep?key=%s&val=%s";
pub const URL_OPEN_CEP: &str = "https://opencep.com/v1/";
pub const URL_BRASIL_API: &str = "https://brasilapi.com.br/api/cep/v2/";
pub const URL_AWESOME_API: &str = "https://cep.awesomeapi.com.br/json/";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CepProvider {
    #[default]
    None,
    BuscarCep,
    CepLivre,
    RepublicaVirtual,
    Bases4you,
    RnSolucoes,
    KingHost,
    ByJg,
    Correios,
    DevMedia,
    ViaCep,
    CorreiosSigep,
    CepAberto,
    WsCep,
    OpenCep,
    BrasilApi,
    CepAwesomeApi,
}
impl CepProvider {
    pub fn pascal_name(self) -> &'static str {
        match self {
            Self::None => "wsNenhum",
            Self::BuscarCep => "wsBuscarCep",
            Self::CepLivre => "wsCepLivre",
            Self::RepublicaVirtual => "wsRepublicaVirtual",
            Self::Bases4you => "wsBases4you",
            Self::RnSolucoes => "wsRNSolucoes",
            Self::KingHost => "wsKingHost",
            Self::ByJg => "wsByJG",
            Self::Correios => "wsCorreios",
            Self::DevMedia => "wsDevMedia",
            Self::ViaCep => "wsViaCep",
            Self::CorreiosSigep => "wsCorreiosSIGEP",
            Self::CepAberto => "wsCepAberto",
            Self::WsCep => "wsWSCep",
            Self::OpenCep => "wsOpenCep",
            Self::BrasilApi => "wsBrasilAPI",
            Self::CepAwesomeApi => "wsCepAwesomeAPI",
        }
    }
    pub fn url(self) -> &'static str {
        match self {
            Self::None => "",
            Self::BuscarCep => URL_BUSCAR_CEP,
            Self::CepLivre => URL_CEP_LIVRE,
            Self::RepublicaVirtual => URL_REPUBLICA_VIRTUAL,
            Self::Bases4you => URL_BASES4YOU,
            Self::RnSolucoes => URL_RN_SOLUCOES,
            Self::KingHost => URL_KINGHOST,
            Self::ByJg => URL_BYJG,
            Self::Correios | Self::CorreiosSigep => URL_CORREIOS_SIGEP,
            Self::DevMedia => URL_DEVMEDIA,
            Self::ViaCep => URL_VIACEP,
            Self::CepAberto => URL_CEP_ABERTO,
            Self::WsCep => URL_WSCEP,
            Self::OpenCep => URL_OPEN_CEP,
            Self::BrasilApi => URL_BRASIL_API,
            Self::CepAwesomeApi => URL_AWESOME_API,
        }
    }
}
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Address {
    pub cep: String,
    pub tipo_logradouro: String,
    pub logradouro: String,
    pub complemento: String,
    pub bairro: String,
    pub municipio: String,
    pub uf: String,
    pub codigo_ibge: String,
    pub altitude: String,
    pub latitude: String,
    pub longitude: String,
}
impl Address {
    pub fn ibge_uf(&self) -> String {
        self.codigo_ibge.chars().take(2).collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpRequest {
    pub method: String,
    pub url: String,
    pub headers: BTreeMap<String, String>,
    pub body: String,
    pub proxy_host: String,
    pub proxy_port: String,
    pub proxy_user: String,
    pub proxy_password: String,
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
    fn send(&mut self, r: &HttpRequest) -> Result<HttpResponse, String> {
        self(r)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CepError {
    ProviderNotSelected,
    MissingCep,
    MissingKey,
    MissingCredentials,
    MissingMunicipality,
    MissingUf,
    MissingStreet,
    MissingQuery,
    UnsupportedSearch,
    Transport(String),
    Http { status: u16, message: String },
    Parse(String),
}
impl std::fmt::Display for CepError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ProviderNotSelected => write!(f, "selecione um provedor de CEP"),
            Self::MissingCep => write!(f, "CEP obrigatório e deve ser informado"),
            Self::MissingKey => write!(f, "chave de autenticação obrigatória"),
            Self::MissingCredentials => write!(f, "usuário e senha obrigatórios"),
            Self::MissingMunicipality => write!(f, "município obrigatório"),
            Self::MissingUf => write!(f, "UF obrigatória"),
            Self::MissingStreet => write!(f, "logradouro obrigatório"),
            Self::MissingQuery => write!(f, "logradouro, cidade e UF são obrigatórios"),
            Self::UnsupportedSearch => write!(f, "provedor não implementa busca por logradouro"),
            Self::Transport(s) => write!(f, "falha HTTP: {s}"),
            Self::Http { status, message } => write!(f, "erro HTTP {status}: {message}"),
            Self::Parse(s) => write!(f, "resposta CEP inválida: {s}"),
        }
    }
}
impl std::error::Error for CepError {}

pub struct CepClient<T: HttpTransport> {
    pub provider: CepProvider,
    pub access_key: String,
    pub username: String,
    pub password: String,
    pub pesquisar_ibge: bool,
    pub proxy_host: String,
    pub proxy_port: String,
    pub proxy_user: String,
    pub proxy_password: String,
    pub addresses: Vec<Address>,
    pub http_response: String,
    pub http_result_code: u16,
    transport: T,
    on_search: Option<Box<dyn FnMut(&[Address])>>,
    ibge_resolver: Option<Box<dyn FnMut(&str, &str) -> Option<String>>>,
}
impl<T: HttpTransport> CepClient<T> {
    pub fn new(transport: T) -> Self {
        Self {
            provider: CepProvider::None,
            access_key: String::new(),
            username: String::new(),
            password: String::new(),
            pesquisar_ibge: true,
            proxy_host: String::new(),
            proxy_port: String::new(),
            proxy_user: String::new(),
            proxy_password: String::new(),
            addresses: vec![],
            http_response: String::new(),
            http_result_code: 0,
            transport,
            on_search: None,
            ibge_resolver: None,
        }
    }
    pub fn url(&self) -> &'static str {
        self.provider.url()
    }
    pub fn set_on_search<F: FnMut(&[Address]) + 'static>(&mut self, cb: F) {
        self.on_search = Some(Box::new(cb));
    }
    pub fn set_ibge_resolver<F: FnMut(&str, &str) -> Option<String> + 'static>(&mut self, cb: F) {
        self.ibge_resolver = Some(Box::new(cb));
    }
    pub fn buscar_por_cep(&mut self, cep: &str) -> Result<usize, CepError> {
        self.addresses.clear();
        let cep = digits(cep);
        if cep.is_empty() {
            return Err(CepError::MissingCep);
        }
        let req = self.make_cep_request(&cep)?;
        let response = self.send(req)?;
        self.addresses = parse_response(self.provider, &response.body, &cep)?;
        self.resolve_ibge();
        self.signal();
        Ok(self.addresses.len())
    }
    pub fn buscar_por_logradouro(
        &mut self,
        cidade: &str,
        tipo_logradouro: &str,
        logradouro: &str,
        uf: &str,
        bairro: &str,
    ) -> Result<usize, CepError> {
        self.addresses.clear();
        let req = self.make_street_request(cidade, tipo_logradouro, logradouro, uf, bairro)?;
        let response = self.send(req)?;
        self.addresses = parse_response(self.provider, &response.body, "")?;
        self.resolve_ibge();
        self.signal();
        Ok(self.addresses.len())
    }
    fn send(&mut self, request: HttpRequest) -> Result<HttpResponse, CepError> {
        let response = self.transport.send(&request).map_err(CepError::Transport)?;
        self.http_response = response.body.clone();
        self.http_result_code = response.status;
        if response.status >= 300 {
            return Err(CepError::Http {
                status: response.status,
                message: if response.status_text.is_empty() {
                    response.body
                } else {
                    response.status_text
                },
            });
        }
        Ok(response)
    }
    fn request(&self, method: &str, url: String, body: String) -> HttpRequest {
        let mut headers = BTreeMap::new();
        headers.insert(
            "Accept".into(),
            "application/json, application/xml, text/xml, text/plain, */*".into(),
        );
        if !body.is_empty() {
            headers.insert("Content-Type".into(), "text/xml; charset=utf-8".into());
        }
        let mut request = HttpRequest {
            method: method.into(),
            url,
            headers,
            body,
            proxy_host: self.proxy_host.clone(),
            proxy_port: self.proxy_port.clone(),
            proxy_user: self.proxy_user.clone(),
            proxy_password: self.proxy_password.clone(),
        };
        if self.provider == CepProvider::Bases4you {
            request
                .headers
                .insert("SOAPAction".into(), "\"urn:cepwsdl#ConsultaCEP\"".into());
        }
        request
    }
    fn make_cep_request(&self, cep: &str) -> Result<HttpRequest, CepError> {
        let key = enc(&self.access_key);
        let user = enc(&self.username);
        let pass = enc(&self.password);
        let (method, url, body) = match self.provider {
            CepProvider::None => return Err(CepError::ProviderNotSelected),
            CepProvider::BuscarCep => {
                self.key()?;
                (
                    "GET",
                    format!("{URL_BUSCAR_CEP}?cep={cep}&formato=string&chave={key}"),
                    String::new(),
                )
            }
            CepProvider::CepLivre => {
                self.key()?;
                let form = format!("{}-{}", &cep[..cep.len().min(5)], &cep[cep.len().min(5)..]);
                (
                    "GET",
                    format!("{URL_CEP_LIVRE}cep/{key}/{form}/csv"),
                    String::new(),
                )
            }
            CepProvider::RepublicaVirtual => (
                "GET",
                format!("{URL_REPUBLICA_VIRTUAL}web_cep.php?cep={cep}&formato=xml"),
                String::new(),
            ),
            CepProvider::Bases4you => (
                "POST",
                URL_BASES4YOU.into(),
                soap_bases4you(&self.access_key, cep),
            ),
            CepProvider::RnSolucoes => (
                "POST",
                format!(
                    "{URL_RN_SOLUCOES}&userkey={key}&method=RetornaInfoCEP&orig=ACBR&cep={cep}"
                ),
                String::new(),
            ),
            CepProvider::KingHost => (
                "GET",
                format!("{URL_KINGHOST}web_cep.php?auth={key}&formato=xml&cep={cep}"),
                String::new(),
            ),
            CepProvider::ByJg => {
                self.credentials()?;
                ("GET",format!("{URL_BYJG}?httpmethod=obterlogradouroauth&cep={cep}&usuario={user}&senha={pass}"),String::new())
            }
            CepProvider::Correios | CepProvider::CorreiosSigep => (
                "POST",
                URL_CORREIOS_SIGEP.into(),
                soap_correios(&self.username, &self.password, cep),
            ),
            CepProvider::DevMedia => {
                self.key()?;
                (
                    "GET",
                    format!("{URL_DEVMEDIA}?cep={cep}&chave={key}&formato=xml"),
                    String::new(),
                )
            }
            CepProvider::ViaCep => ("GET", format!("{URL_VIACEP}{cep}/json"), String::new()),
            CepProvider::CepAberto => {
                self.key()?;
                let mut r = self.request(
                    "GET",
                    format!("{URL_CEP_ABERTO}cep?cep={cep}"),
                    String::new(),
                );
                r.headers.insert(
                    "Authorization".into(),
                    format!("Token token=\"{}\"", self.access_key),
                );
                return Ok(r);
            }
            CepProvider::WsCep => {
                self.key()?;
                (
                    "GET",
                    format!("http://api.wscep.com/cep?key={key}&val={cep}"),
                    String::new(),
                )
            }
            CepProvider::OpenCep => ("GET", format!("{URL_OPEN_CEP}{cep}"), String::new()),
            CepProvider::BrasilApi => ("GET", format!("{URL_BRASIL_API}{cep}"), String::new()),
            CepProvider::CepAwesomeApi => ("GET", format!("{URL_AWESOME_API}{cep}"), String::new()),
        };
        Ok(self.request(method, url, body))
    }
    fn make_street_request(
        &self,
        cidade: &str,
        tipo: &str,
        logradouro: &str,
        uf: &str,
        bairro: &str,
    ) -> Result<HttpRequest, CepError> {
        let key = enc(&self.access_key);
        let city = enc(cidade);
        let street = enc(&[tipo, logradouro]
            .iter()
            .filter(|x| !x.is_empty())
            .copied()
            .collect::<Vec<_>>()
            .join(" "));
        let state = enc(uf);
        let district = enc(bairro);
        let (method,url,body)=match self.provider{
            CepProvider::None=>return Err(CepError::ProviderNotSelected),
            CepProvider::BuscarCep=>{self.key()?;if cidade.trim().is_empty()||logradouro.trim().is_empty()||uf.trim().is_empty(){return Err(CepError::MissingQuery)}let mut q=format!("logradouro={street}&cidade={city}&uf={state}&formato=string&chave={key}");if !bairro.is_empty(){q=format!("logradouro={street}&cidade={city}&uf={state}&bairro={district}&formato=string&chave={key}")};("GET",format!("{URL_BUSCAR_CEP}?{q}"),String::new())},
            CepProvider::CepLivre=>{self.key()?;if logradouro.trim().is_empty(){return Err(CepError::MissingStreet)}("GET",format!("{URL_CEP_LIVRE}logradouro/{key}/{street}/csv"),String::new())},
            CepProvider::RnSolucoes=>("POST",format!("{URL_RN_SOLUCOES}&userkey={key}&method=RetornaInfoEndereco&orig=ACBR&uf={state}&cidade={city}&endereco={street}"),String::new()),
            CepProvider::ByJg=>{self.credentials()?;if cidade.is_empty()||logradouro.is_empty()||uf.is_empty(){return Err(CepError::MissingQuery)}("GET",format!("{URL_BYJG}?httpmethod=obterCEPAuth&logradouro={street}&localidade={city}&UF={state}&usuario={}&senha={}",enc(&self.username),enc(&self.password)),String::new())},
            CepProvider::ViaCep=>{if cidade.is_empty(){return Err(CepError::MissingMunicipality)}if logradouro.is_empty(){return Err(CepError::MissingStreet)}if uf.is_empty(){return Err(CepError::MissingUf)}("GET",format!("{URL_VIACEP}{state}/{city}/{street}/json"),String::new())},
            CepProvider::CepAberto=>{self.key()?;if cidade.is_empty(){return Err(CepError::MissingMunicipality)}if uf.is_empty(){return Err(CepError::MissingUf)}let url=format!("{URL_CEP_ABERTO}address?estado={state}&cidade={city}{}{}",if bairro.is_empty(){String::new()}else{format!("&bairro={district}")},if logradouro.is_empty(){String::new()}else{format!("&logradouro={street}")});let mut r=self.request("GET",url,String::new());r.headers.insert("Authorization".into(),format!("Token token=\"{}\"",self.access_key));return Ok(r)},
            _=>return Err(CepError::UnsupportedSearch),
        };
        Ok(self.request(method, url, body))
    }
    fn key(&self) -> Result<(), CepError> {
        if self.access_key.is_empty() {
            Err(CepError::MissingKey)
        } else {
            Ok(())
        }
    }
    fn credentials(&self) -> Result<(), CepError> {
        if self.username.is_empty() || self.password.is_empty() {
            Err(CepError::MissingCredentials)
        } else {
            Ok(())
        }
    }
    fn resolve_ibge(&mut self) {
        if !self.pesquisar_ibge {
            return;
        }
        if let Some(resolve) = self.ibge_resolver.as_mut() {
            for a in &mut self.addresses {
                if a.codigo_ibge.is_empty() && !a.municipio.is_empty() {
                    if let Some(code) = resolve(&a.municipio, &a.uf) {
                        a.codigo_ibge = code;
                    }
                }
            }
        }
    }
    fn signal(&mut self) {
        if let Some(cb) = self.on_search.as_mut() {
            cb(&self.addresses);
        }
    }
}

fn digits(s: &str) -> String {
    s.chars().filter(|c| c.is_ascii_digit()).collect()
}
fn enc(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            out.push(b as char)
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}
fn json_text(v: &Value, key: &str) -> String {
    let x = &v[key];
    match x {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    }
}
fn json_addr(v: &Value, provider: CepProvider) -> Address {
    let mut a = Address::default();
    a.cep = json_text(v, "cep");
    a.tipo_logradouro = json_text(v, "tipo_logradouro");
    a.complemento = json_text(v, "complemento");
    match provider {
        CepProvider::ViaCep => {
            a.logradouro = json_text(v, "logradouro");
            a.bairro = json_text(v, "bairro");
            a.municipio = json_text(v, "localidade");
            a.uf = json_text(v, "uf");
            a.codigo_ibge = json_text(v, "ibge");
        }
        CepProvider::BrasilApi => {
            a.logradouro = json_text(v, "street");
            a.bairro = json_text(v, "neighborhood");
            a.municipio = json_text(v, "city");
            a.uf = json_text(v, "state");
            a.latitude = json_text(&v["location"]["coordinates"], "latitude");
            a.longitude = json_text(&v["location"]["coordinates"], "longitude");
        }
        CepProvider::CepAberto => {
            a.logradouro = json_text(v, "logradouro");
            a.bairro = json_text(v, "bairro");
            a.municipio = json_text(&v["cidade"], "nome");
            a.uf = json_text(&v["estado"], "sigla");
            a.codigo_ibge = json_text(&v["cidade"], "ibge");
            a.latitude = json_text(v, "latitude");
            a.longitude = json_text(v, "longitude");
            a.altitude = json_text(v, "altitude");
        }
        CepProvider::OpenCep => {
            a.logradouro = json_text(v, "logradouro");
            a.bairro = json_text(v, "bairro");
            a.municipio = json_text(v, "localidade");
            a.uf = json_text(v, "uf");
            a.codigo_ibge = json_text(v, "ibge");
        }
        CepProvider::CepAwesomeApi => {
            a.logradouro = json_text(v, "address_name");
            a.bairro = json_text(v, "district");
            a.municipio = json_text(v, "city");
            a.uf = json_text(v, "state");
            a.codigo_ibge = json_text(v, "city_ibge");
            a.latitude = json_text(v, "lat");
            a.longitude = json_text(v, "lng");
        }
        _ => {}
    }
    a
}
fn parse_response(
    provider: CepProvider,
    body: &str,
    requested_cep: &str,
) -> Result<Vec<Address>, CepError> {
    if body.trim().is_empty() {
        return Ok(vec![]);
    }
    match provider {
        CepProvider::ViaCep
        | CepProvider::BrasilApi
        | CepProvider::CepAberto
        | CepProvider::OpenCep
        | CepProvider::CepAwesomeApi => {
            let v: Value =
                serde_json::from_str(body).map_err(|e| CepError::Parse(e.to_string()))?;
            let rows = if let Some(a) = v.as_array() {
                a.clone()
            } else {
                vec![v]
            };
            let mut out = Vec::new();
            for row in rows {
                if row["erro"] == true || row["cep"].is_null() {
                    continue;
                }
                let a = json_addr(&row, provider);
                if !a.cep.is_empty() {
                    out.push(a)
                }
            }
            Ok(out)
        }
        CepProvider::BuscarCep => {
            let mut out = vec![];
            for record in body.split("&cep=").skip(1) {
                let mut m = BTreeMap::new();
                for p in record.split('&') {
                    if let Some((k, v)) = p.split_once('=') {
                        m.insert(k, decode(v));
                    }
                }
                if m.get("resultado").map(String::as_str) == Some("1") {
                    out.push(Address {
                        cep: m.get("cep").cloned().unwrap_or_default(),
                        tipo_logradouro: m.get("tipo_logradouro").cloned().unwrap_or_default(),
                        logradouro: m.get("logradouro").cloned().unwrap_or_default(),
                        complemento: m.get("complemento").cloned().unwrap_or_default(),
                        bairro: m.get("bairro").cloned().unwrap_or_default(),
                        municipio: m.get("cidade").cloned().unwrap_or_default(),
                        uf: m.get("uf").cloned().unwrap_or_default(),
                        codigo_ibge: m
                            .get("ibge_municipio_verificador")
                            .cloned()
                            .unwrap_or_default(),
                        ..Default::default()
                    })
                }
            }
            Ok(out)
        }
        CepProvider::CepLivre => {
            let mut out = vec![];
            for row in csv_rows(body) {
                if row.len() >= 9 && digits(&row[8]).len() == 8 {
                    out.push(Address {
                        cep: row[8].clone(),
                        tipo_logradouro: row[0].clone(),
                        logradouro: row[2].clone(),
                        bairro: row[3].clone(),
                        municipio: row[4].clone(),
                        uf: row[5].clone(),
                        codigo_ibge: row[7].clone(),
                        ..Default::default()
                    })
                }
            }
            Ok(out)
        }
        CepProvider::ByJg => parse_byjg(body, requested_cep),
        CepProvider::RnSolucoes => {
            let mut out = Vec::new();
            for record in body.split("</dado>") {
                if xml_value(record, "cep").is_empty() {
                    continue;
                }
                out.push(Address {
                    cep: xml_value(record, "cep"),
                    logradouro: xml_value(record, "endereco"),
                    complemento: xml_value(record, "complemento"),
                    bairro: xml_value(record, "bairro"),
                    municipio: xml_value(record, "cidade"),
                    uf: xml_value(record, "uf"),
                    ..Default::default()
                });
            }
            Ok(out)
        }
        CepProvider::Bases4you
        | CepProvider::RepublicaVirtual
        | CepProvider::KingHost
        | CepProvider::DevMedia
        | CepProvider::Correios
        | CepProvider::CorreiosSigep
        | CepProvider::WsCep => {
            let tags = match provider {
                CepProvider::RepublicaVirtual => vec![
                    "resultado",
                    "tipo_logradouro",
                    "logradouro",
                    "complemento",
                    "bairro",
                    "cidade",
                    "uf",
                ],
                CepProvider::KingHost => vec![
                    "resultado",
                    "tipo_logradouro",
                    "logradouro",
                    "complemento",
                    "bairro",
                    "cidade",
                    "uf",
                ],
                CepProvider::DevMedia => vec![
                    "resultado_txt",
                    "tipo_logradouro",
                    "logradouro",
                    "complemento",
                    "bairro",
                    "cidade",
                    "uf",
                    "codigomunicipio",
                ],
                CepProvider::Correios | CepProvider::CorreiosSigep => vec![
                    "cep",
                    "end",
                    "complemento",
                    "complemento2",
                    "bairro",
                    "cidade",
                    "uf",
                ],
                CepProvider::WsCep => vec![
                    "cep",
                    "logradouro",
                    "bairro",
                    "cidade",
                    "uf",
                    "cod_ibge_municipio",
                    "alt",
                    "lat",
                    "lng",
                ],
                _ => vec![
                    "cep",
                    "logradouro",
                    "tipo_logradouro",
                    "bairro",
                    "cidade",
                    "uf",
                ],
            };
            let mut a = Address::default();
            let vals: Vec<String> = tags.iter().map(|t| xml_value(body, t)).collect();
            match provider {
                CepProvider::RepublicaVirtual => {
                    if vals[0].parse::<i32>().unwrap_or(0) == 0 {
                        return Ok(vec![]);
                    }
                    a.cep = requested_cep.into();
                    a.tipo_logradouro = vals[1].clone();
                    a.logradouro = vals[2].clone();
                    a.complemento = vals[3].clone();
                    a.bairro = vals[4].clone();
                    a.municipio = vals[5].clone();
                    a.uf = vals[6].clone();
                }
                CepProvider::KingHost => {
                    if vals[0].parse::<i32>().unwrap_or(0) == 0 {
                        return Ok(vec![]);
                    }
                    a.cep = requested_cep.into();
                    a.tipo_logradouro = vals[1].clone();
                    a.logradouro = vals[2].clone();
                    a.complemento = vals[3].clone();
                    a.bairro = vals[4].clone();
                    a.municipio = vals[5].clone();
                    a.uf = vals[6].clone();
                }
                CepProvider::DevMedia => {
                    if vals[0] != "sucesso" {
                        return Err(CepError::Parse(vals[0].clone()));
                    }
                    a.cep = requested_cep.into();
                    a.tipo_logradouro = vals[1].clone();
                    a.logradouro = vals[2].clone();
                    a.complemento = vals[3].clone();
                    a.bairro = vals[4].clone();
                    a.municipio = vals[5].clone();
                    a.uf = vals[6].clone();
                    a.codigo_ibge = vals[7].clone();
                }
                CepProvider::Correios | CepProvider::CorreiosSigep => {
                    if vals[0].is_empty() {
                        return Ok(vec![]);
                    }
                    a.cep = vals[0].clone();
                    a.logradouro = vals[1].clone();
                    a.complemento = format!("{} {}", vals[2], vals[3]).trim().to_owned();
                    a.bairro = vals[4].clone();
                    a.municipio = vals[5].clone();
                    a.uf = vals[6].clone();
                }
                CepProvider::WsCep => {
                    if vals[0].is_empty() {
                        return Ok(vec![]);
                    }
                    a.cep = vals[0].clone();
                    a.logradouro = vals[1].clone();
                    a.bairro = vals[2].clone();
                    a.municipio = vals[3].clone();
                    a.uf = vals[4].clone();
                    a.codigo_ibge = vals[5].clone();
                    a.altitude = vals[6].clone();
                    a.latitude = vals[7].clone();
                    a.longitude = vals[8].clone();
                }
                CepProvider::Bases4you => {
                    if xml_value(body, "cep").is_empty() {
                        return Ok(vec![]);
                    }
                    a.cep = xml_value(body, "cep");
                    a.logradouro = xml_value(body, "logradouro");
                    a.tipo_logradouro = xml_value(body, "tipo_logradouro");
                    a.bairro = xml_value(body, "bairro");
                    a.municipio = xml_value(body, "cidade");
                    a.uf = xml_value(body, "uf");
                }
                _ => {}
            }
            Ok(vec![a])
        }
        CepProvider::None => Err(CepError::ProviderNotSelected),
    }
}
fn decode(s: &str) -> String {
    s.replace('+', " ").replace("%20", " ").replace("%2F", "/")
}
fn csv_rows(s: &str) -> Vec<Vec<String>> {
    let mut rows = vec![];
    let (mut row, mut field, mut quoted) = (vec![], String::new(), false);
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                field.push('"');
                chars.next();
            }
            '"' => quoted = !quoted,
            ',' if !quoted => {
                row.push(std::mem::take(&mut field));
            }
            '\n' | '\r' if !quoted => {
                if !field.is_empty() || !row.is_empty() {
                    row.push(std::mem::take(&mut field));
                    rows.push(std::mem::take(&mut row));
                }
            }
            _ => field.push(c),
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push(row)
    }
    rows
}
fn xml_value(xml: &str, tag: &str) -> String {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    if let Some(i) = xml.find(&open) {
        let start = i + open.len();
        if let Some(j) = xml[start..].find(&close) {
            return xml_unescape(xml[start..start + j].trim());
        }
    }
    let open = format!("<{tag} ");
    if let Some(i) = xml.find(&open) {
        if let Some(k) = xml[i..].find('>') {
            let start = i + k + 1;
            if let Some(j) = xml[start..].find(&close) {
                return xml_unescape(xml[start..start + j].trim());
            }
        }
    }
    String::new()
}
fn xml_unescape(s: &str) -> String {
    s.replace("<![CDATA[", "")
        .replace("]]>", "")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
}
fn parse_byjg(body: &str, requested: &str) -> Result<Vec<Address>, CepError> {
    let p: Vec<_> = body.split('|').collect();
    if p.len() < 2 {
        return Err(CepError::Parse("resposta ByJG sem campos pipe".into()));
    }
    if requested != "" {
        if p[1].to_ascii_lowercase().contains("não encontrado")
            || p[1].to_ascii_lowercase().contains("nao encontrado")
        {
            return Ok(vec![]);
        }
        let f: Vec<_> = p[1].trim_matches('\'').split(',').collect();
        if f.len() < 4 {
            return Ok(vec![]);
        }
        let start = f[0]
            .find(' ')
            .map(|i| (&f[0][..i], f[0][i + 1..].trim()))
            .unwrap_or(("", f[0]));
        Ok(vec![Address {
            cep: requested.into(),
            tipo_logradouro: start.0.into(),
            logradouro: start.1.into(),
            complemento: f
                .get(0)
                .and_then(|x| x.split_once('-'))
                .map(|x| x.1.trim().to_owned())
                .unwrap_or_default(),
            bairro: f.get(1).unwrap_or(&"").trim().into(),
            municipio: f.get(2).unwrap_or(&"").trim().into(),
            uf: f.get(3).unwrap_or(&"").trim().into(),
            codigo_ibge: f.get(4).unwrap_or(&"").trim().into(),
            ..Default::default()
        }])
    } else {
        let n = p.get(1).and_then(|x| x.parse::<usize>().ok()).unwrap_or(0);
        let mut out = vec![];
        for line in p.iter().skip(2).take(n) {
            let f: Vec<_> = line.trim_matches('\'').split(',').collect();
            if f.len() >= 6 {
                let (typ, street) = f[1]
                    .find(' ')
                    .map(|i| (&f[1][..i], f[1][i + 1..].trim()))
                    .unwrap_or(("", f[1]));
                out.push(Address {
                    cep: f[0].into(),
                    tipo_logradouro: typ.into(),
                    logradouro: street.into(),
                    bairro: f[2].into(),
                    municipio: f[3].into(),
                    uf: f[4].into(),
                    codigo_ibge: f[5].into(),
                    ..Default::default()
                })
            }
        }
        Ok(out)
    }
}

fn soap_bases4you(key: &str, cep: &str) -> String {
    format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?><SOAP-ENV:Envelope xmlns:SOAP-ENV=\"http://schemas.xmlsoap.org/soap/envelope/\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" xmlns:xsd=\"http://www.w3.org/2001/XMLSchema\"><SOAP-ENV:Body><ConsultaCEP xmlns=\"urn:cepwsdl\"><userkey>{key}</userkey><cep>{cep}</cep></ConsultaCEP></SOAP-ENV:Body></SOAP-ENV:Envelope>")
}
fn soap_correios(user: &str, pass: &str, cep: &str) -> String {
    format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?><soapenv:Envelope xmlns:soapenv=\"http://schemas.xmlsoap.org/soap/envelope/\" xmlns:cli=\"http://cliente.bean.master.sigep.bsb.correios.com.br/\"><soapenv:Header/><soapenv:Body><cli:consultaCEP><cep>{cep}</cep><usuario>{user}</usuario><senha>{pass}</senha></cli:consultaCEP></soapenv:Body></soapenv:Envelope>")
}

#[cfg(test)]
mod tests {
    use super::*;
    fn client(p: CepProvider, body: &'static str, status: u16) -> CepClient<impl HttpTransport> {
        let mut c = CepClient::new(move |_: &HttpRequest| {
            Ok(HttpResponse {
                status,
                body: body.into(),
                status_text: "OK".into(),
            })
        });
        c.provider = p;
        c
    }
    #[test]
    fn normalizes_cep_and_parses_viacep() {
        let body = r#"{"cep":"89801-000","logradouro":"Rua A","complemento":"","bairro":"Centro","localidade":"Chapecó","uf":"SC","ibge":"4204202"}"#;
        let mut c = client(CepProvider::ViaCep, body, 200);
        assert_eq!(c.buscar_por_cep("89801-000").unwrap(), 1);
        assert_eq!(c.addresses[0].codigo_ibge, "4204202");
    }
    #[test]
    fn street_lookup_via_cep_builds_path() {
        let mut c = client(CepProvider::ViaCep, "[]", 200);
        assert_eq!(
            c.buscar_por_logradouro("Chapecó", "", "Rua A", "SC", "")
                .unwrap(),
            0
        );
    }
    #[test]
    fn parse_brasilapi_geo_fields() {
        let b = r#"{"cep":"89801000","street":"Rua A","neighborhood":"Centro","city":"Chapecó","state":"SC","location":{"coordinates":{"longitude":"-52.6","latitude":"-27.1"}}}"#;
        let mut c = client(CepProvider::BrasilApi, b, 200);
        c.buscar_por_cep("89801000").unwrap();
        assert_eq!(c.addresses[0].latitude, "-27.1");
    }
    #[test]
    fn key_and_credentials_are_checked() {
        let mut c = client(CepProvider::BuscarCep, "", 200);
        assert_eq!(c.buscar_por_cep("123").unwrap_err(), CepError::MissingKey);
        let mut c = client(CepProvider::ByJg, "", 200);
        assert_eq!(
            c.buscar_por_cep("123").unwrap_err(),
            CepError::MissingCredentials
        );
    }
    #[test]
    fn provider_aliases_share_correios_endpoint() {
        assert_eq!(
            CepProvider::Correios.url(),
            CepProvider::CorreiosSigep.url()
        );
    }
    #[test]
    fn parses_csv_and_multiple_rn_solucoes_rows() {
        let csv = "Tipo,ID,Logradouro,Bairro,Cidade,UF,Extra,IBGE,CEP\nRua,1,Central,Centro,Chapeco,SC,,4204202,89801000";
        let rows = parse_response(CepProvider::CepLivre, csv, "").unwrap();
        assert_eq!(rows[0].cep, "89801000");
        assert_eq!(rows[0].codigo_ibge, "4204202");

        let xml = "<dados><dado><cep>89801000</cep><endereco>Rua A</endereco><cidade>Chapecó</cidade><uf>SC</uf></dado><dado><cep>89802000</cep><endereco>Rua B</endereco><cidade>Chapecó</cidade><uf>SC</uf></dado></dados>";
        let rows = parse_response(CepProvider::RnSolucoes, xml, "").unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[1].logradouro, "Rua B");
    }
    #[test]
    fn builds_bases4you_soap_action_and_request_body() {
        let mut c = client(CepProvider::Bases4you, "", 200);
        c.access_key = "token".into();
        let request = c.make_cep_request("89801000").unwrap();
        assert_eq!(request.headers["SOAPAction"], "\"urn:cepwsdl#ConsultaCEP\"");
        assert!(request.body.contains("<userkey>token</userkey>"));
        assert!(request.body.contains("<cep>89801000</cep>"));
    }
    #[test]
    fn rejects_street_lookup_for_unimplemented_provider() {
        let mut c = client(CepProvider::BrasilApi, "", 200);
        assert_eq!(
            c.buscar_por_logradouro("Chapecó", "", "Rua A", "SC", "")
                .unwrap_err(),
            CepError::UnsupportedSearch
        );
    }
}
