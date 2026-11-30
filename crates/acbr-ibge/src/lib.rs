// SPDX-License-Identifier: LGPL-2.1-or-later
//! Port Rust das estruturas, consultas, estatísticas e cache de ACBrIBGE.
//! O transporte HTTP é injetado pelo consumidor para manter a crate independente
//! de runtime e permitir uso em Windows, Linux e ambientes sem rede.
use serde_json::Value;
use std::{
    fs,
    path::PathBuf,
    time::{Duration, SystemTime},
};

pub const CIBGE_UF_COUNT: usize = 27;
pub const CIBGE_URL_UF: &str = "https://servicodados.ibge.gov.br/api/v1/localidades/estados/";
pub const CIBGE_URL_MUN_UF: &str =
    "https://servicodados.ibge.gov.br/api/v1/localidades/estados/{idUF}/municipios";
pub const CIBGE_URL_MUN: &str = "https://servicodados.ibge.gov.br/api/v1/localidades/municipios";
pub const CIBGE_URL_EST_UF: &str =
    "https://servicodados.ibge.gov.br/api/v1/pesquisas/indicadores/{indicadores}/resultados/{idUF}";
pub const CIBGE_URL_EST_MUN: &str = "https://servicodados.ibge.gov.br/api/v1/pesquisas/indicadores/{indicadores}/resultados/{idMunicipio}";
pub const CIBGE_IND_UF_AREA: u32 = 48980;
pub const CIBGE_IND_UF_POPULACAO: u32 = 48985;
pub const CIBGE_IND_MUN_AREA: u32 = 29167;
pub const CIBGE_IND_MUN_POPULACAO: u32 = 29171;

#[derive(Debug, Clone, PartialEq)]
pub enum IbgeError {
    Transport(String),
    Json(String),
    InvalidData(String),
    InvalidUf(String),
    InvalidMunicipalityCode,
    Cache(String),
}
impl std::fmt::Display for IbgeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Transport(s) => write!(f, "falha HTTP: {s}"),
            Self::Json(s) => write!(f, "JSON IBGE inválido: {s}"),
            Self::InvalidData(s) => write!(f, "dados IBGE inválidos: {s}"),
            Self::InvalidUf(s) => write!(f, "UF inválida: {s}"),
            Self::InvalidMunicipalityCode => write!(f, "código do município deve ser informado"),
            Self::Cache(s) => write!(f, "falha no cache IBGE: {s}"),
        }
    }
}
impl std::error::Error for IbgeError {}

/// Implementado pelo aplicativo para escolher sua biblioteca HTTP, TLS e política de timeout.
pub trait HttpTransport {
    fn get(&mut self, url: &str) -> Result<String, String>;
}
impl<F> HttpTransport for F
where
    F: FnMut(&str) -> Result<String, String>,
{
    fn get(&mut self, url: &str) -> Result<String, String> {
        self(url)
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct IbgeUf {
    pub cod_uf: i32,
    pub uf: String,
    pub nome: String,
    pub cod_regiao: String,
    pub regiao: String,
    pub area: f64,
    pub populacao: i64,
    pub cidades_carregadas: bool,
}
impl IbgeUf {
    pub fn as_string(&self) -> String {
        format!(
            "{}|{}|{}|{}|{}|{}|{}",
            self.cod_uf,
            self.uf,
            self.nome,
            self.cod_regiao,
            self.regiao,
            self.area,
            self.populacao
        )
    }
    pub fn from_string(line: &str) -> Result<Self, IbgeError> {
        let p: Vec<_> = line.split('|').collect();
        if p.len() != 7 {
            return Err(IbgeError::InvalidData(format!(
                "linha de UF inválida: {line}"
            )));
        }
        Ok(Self {
            cod_uf: parse_num(p[0])?,
            uf: p[1].into(),
            nome: p[2].into(),
            cod_regiao: p[3].into(),
            regiao: p[4].into(),
            area: parse_float(p[5])?,
            populacao: parse_num(p[6])?,
            cidades_carregadas: false,
        })
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct IbgeMunicipality {
    pub cod_municipio: i32,
    pub municipio: String,
    pub municipio_idx: String,
    pub cod_uf: i32,
    pub uf: String,
    pub area: f64,
    pub populacao: i64,
}
impl IbgeMunicipality {
    pub fn as_string(&self) -> String {
        format!(
            "{}|{}|{}|{}|{}|{}",
            self.cod_municipio, self.municipio, self.cod_uf, self.uf, self.area, self.populacao
        )
    }
    pub fn from_string(line: &str, ignore_case_accents: bool) -> Result<Self, IbgeError> {
        let p: Vec<_> = line.split('|').collect();
        if p.len() != 6 {
            return Err(IbgeError::InvalidData(format!(
                "linha de cidade inválida: {line}"
            )));
        }
        let municipio = p[1].to_owned();
        Ok(Self {
            cod_municipio: parse_num(p[0])?,
            municipio_idx: normalize(&municipio, ignore_case_accents),
            municipio,
            cod_uf: parse_num(p[2])?,
            uf: p[3].into(),
            area: parse_float(p[4])?,
            populacao: parse_num(p[5])?,
        })
    }
}
fn parse_num<T: std::str::FromStr>(s: &str) -> Result<T, IbgeError> {
    s.parse()
        .map_err(|_| IbgeError::InvalidData(format!("número inválido: {s}")))
}
fn parse_float(s: &str) -> Result<f64, IbgeError> {
    s.replace(',', ".")
        .parse()
        .map_err(|_| IbgeError::InvalidData(format!("decimal inválido: {s}")))
}
fn normalize(s: &str, enabled: bool) -> String {
    if !enabled {
        return s.to_owned();
    }
    s.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' => 'a',
            'ç' | 'ć' | 'č' => 'c',
            'é' | 'è' | 'ê' | 'ë' | 'ē' | 'ė' | 'ę' => 'e',
            'í' | 'ì' | 'î' | 'ï' | 'ī' => 'i',
            'ñ' | 'ń' => 'n',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' => 'o',
            'ú' | 'ù' | 'û' | 'ü' | 'ū' => 'u',
            'ý' | 'ÿ' => 'y',
            'š' => 's',
            'ž' => 'z',
            'ğ' => 'g',
            'ı' => 'i',
            _ => c,
        })
        .collect()
}

pub struct IbgeClient<T: HttpTransport> {
    transport: T,
    pub ufs: Vec<IbgeUf>,
    pub municipalities: Vec<IbgeMunicipality>,
    pub ignore_case_accents: bool,
    cache_file: Option<PathBuf>,
    cache_ttl: Option<Duration>,
    cache_loaded: bool,
    on_search: Option<Box<dyn FnMut()>>,
    cache_reader: Option<Box<dyn FnMut() -> Result<Option<String>, String>>>,
    cache_writer: Option<Box<dyn FnMut(&str) -> Result<bool, String>>>,
}
impl<T: HttpTransport> IbgeClient<T> {
    pub fn new(transport: T) -> Self {
        Self {
            transport,
            ufs: vec![],
            municipalities: vec![],
            ignore_case_accents: false,
            cache_file: Some(PathBuf::from("ACBrIBGE.txt")),
            cache_ttl: None,
            cache_loaded: false,
            on_search: None,
            cache_reader: None,
            cache_writer: None,
        }
    }
    pub fn set_cache_file(&mut self, path: Option<PathBuf>) {
        self.cache_file = path;
        self.cache_loaded = false;
    }
    pub fn set_ignore_case_accents(&mut self, enabled: bool) {
        if self.ignore_case_accents != enabled {
            self.ignore_case_accents = enabled;
            self.cache_loaded = false;
            for city in &mut self.municipalities {
                city.municipio_idx = normalize(&city.municipio, enabled);
            }
        }
    }
    pub fn set_cache_ttl(&mut self, ttl: Option<Duration>) {
        self.cache_ttl = ttl;
    }
    /// Callback equivalente aos hooks OnLerCache / OnGravarCache do componente.
    /// O reader retorna Some(conteúdo) quando tratou o cache; None permite ler o arquivo.
    pub fn set_cache_callbacks<R, W>(&mut self, reader: R, writer: W)
    where
        R: FnMut() -> Result<Option<String>, String> + 'static,
        W: FnMut(&str) -> Result<bool, String> + 'static,
    {
        self.cache_reader = Some(Box::new(reader));
        self.cache_writer = Some(Box::new(writer));
        self.cache_loaded = false;
    }
    pub fn set_on_search<F: FnMut() + 'static>(&mut self, callback: F) {
        self.on_search = Some(Box::new(callback));
    }
    fn get(&mut self, url: &str) -> Result<String, IbgeError> {
        self.transport.get(url).map_err(IbgeError::Transport)
    }
    fn ensure_cache(&mut self) -> Result<(), IbgeError> {
        if !self.cache_loaded {
            self.load_cache()?;
        }
        Ok(())
    }

    pub fn load_cache(&mut self) -> Result<(), IbgeError> {
        self.cache_loaded = true;
        if let Some(reader) = self.cache_reader.as_mut() {
            if let Some(text) = reader().map_err(IbgeError::Cache)? {
                return self.load_cache_text(&text);
            }
        }
        let Some(path) = self.cache_file.clone() else {
            return Ok(());
        };
        let meta = match fs::metadata(&path) {
            Ok(x) => x,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(IbgeError::Cache(e.to_string())),
        };
        if let Some(ttl) = self.cache_ttl {
            if SystemTime::now()
                .duration_since(meta.modified().unwrap_or(SystemTime::UNIX_EPOCH))
                .unwrap_or_default()
                > ttl
            {
                let _ = fs::remove_file(path);
                return Ok(());
            }
        }
        let body = fs::read_to_string(path).map_err(|e| IbgeError::Cache(e.to_string()))?;
        self.load_cache_text(&body)
    }
    pub fn load_cache_text(&mut self, text: &str) -> Result<(), IbgeError> {
        self.ufs.clear();
        self.municipalities.clear();
        for line in text.lines().map(str::trim).filter(|x| !x.is_empty()) {
            if line.as_bytes().get(2) == Some(&b'|') {
                if let Ok(mut uf) = IbgeUf::from_string(line) {
                    uf.cidades_carregadas = true;
                    self.ufs.push(uf);
                }
            } else {
                if let Ok(city) = IbgeMunicipality::from_string(line, self.ignore_case_accents) {
                    self.municipalities.push(city);
                }
            }
        }
        self.cache_loaded = true;
        Ok(())
    }
    pub fn save_municipalities_file(
        &mut self,
        path: impl AsRef<std::path::Path>,
        overwrite: bool,
    ) -> Result<(), IbgeError> {
        let path = path.as_ref();
        if path.as_os_str().is_empty() {
            return Err(IbgeError::Cache("nome do arquivo não informado".into()));
        }
        if !overwrite && path.exists() {
            return Err(IbgeError::Cache(format!(
                "arquivo já existente: {}",
                path.display()
            )));
        }
        fs::write(path, self.export_municipalities_text().join("\n") + "\n")
            .map_err(|e| IbgeError::Cache(e.to_string()))
    }

    pub fn cache_text(&mut self) -> String {
        self.municipalities.sort_by_key(|c| c.cod_municipio);
        let mut out = String::new();
        let mut current = 0;
        for c in &self.municipalities {
            if c.cod_uf != current {
                current = c.cod_uf;
                if let Some(uf) = self.ufs.iter().find(|u| u.cod_uf == current) {
                    out.push_str(&uf.as_string());
                    out.push('\n');
                }
            }
            out.push_str(&c.as_string());
            out.push('\n');
        }
        out
    }
    pub fn save_cache(&mut self) -> Result<(), IbgeError> {
        if self.cache_file.is_none() && self.cache_writer.is_none() {
            return Ok(());
        };
        if self.ufs.is_empty() {
            return Err(IbgeError::Cache(
                "tabelas de UF não estão carregadas".into(),
            ));
        }
        if self.municipalities.is_empty() {
            return Err(IbgeError::Cache(
                "tabelas de municípios não estão carregadas".into(),
            ));
        }
        let text = self.cache_text();
        if let Some(writer) = self.cache_writer.as_mut() {
            if writer(&text).map_err(IbgeError::Cache)? {
                return Ok(());
            }
        }
        if let Some(path) = self.cache_file.clone() {
            fs::write(path, text).map_err(|e| IbgeError::Cache(e.to_string()))?;
        }
        Ok(())
    }
    fn save_cache_if_enabled(&mut self) -> Result<(), IbgeError> {
        if self.cache_file.is_some() || self.cache_writer.is_some() {
            self.save_cache()
        } else {
            Ok(())
        }
    }

    pub fn fetch_ufs(&mut self) -> Result<&[IbgeUf], IbgeError> {
        self.ensure_cache()?;
        if self.ufs.len() >= CIBGE_UF_COUNT {
            return Ok(&self.ufs);
        }
        let previous: Vec<String> = self
            .ufs
            .iter()
            .filter(|u| u.cidades_carregadas)
            .map(|u| u.uf.clone())
            .collect();
        let body = self.get(CIBGE_URL_UF)?;
        let value: Value =
            serde_json::from_str(&body).map_err(|e| IbgeError::Json(e.to_string()))?;
        let rows = value
            .as_array()
            .ok_or_else(|| IbgeError::Json("esperado array de UFs".into()))?;
        let mut next = Vec::with_capacity(rows.len());
        for row in rows {
            let region = &row["regiao"];
            next.push(IbgeUf {
                cod_uf: i32v(&row["id"])?,
                uf: strv(&row["sigla"])?,
                nome: strv(&row["nome"])?,
                cod_regiao: strv(&region["sigla"])?,
                regiao: strv(&region["nome"])?,
                ..Default::default()
            });
        }
        for u in &mut next {
            u.cidades_carregadas = previous.iter().any(|x| x == &u.uf);
        }
        self.ufs = next;
        Ok(&self.ufs)
    }
    pub fn fetch_uf_statistics(&mut self) -> Result<(), IbgeError> {
        self.fetch_ufs()?;
        let ids = self
            .ufs
            .iter()
            .map(|u| format!("{:02}", u.cod_uf))
            .collect::<Vec<_>>()
            .join("|");
        let url = CIBGE_URL_EST_UF
            .replace(
                "{indicadores}",
                &format!("{}|{}", CIBGE_IND_UF_AREA, CIBGE_IND_UF_POPULACAO),
            )
            .replace("{idUF}", &(ids + "|"));
        let body = self.get(&url)?;
        let value: Value =
            serde_json::from_str(&body).map_err(|e| IbgeError::Json(e.to_string()))?;
        parse_stats(&value, |id, code, val| {
            if let Some(u) = self.ufs.iter_mut().find(|u| u.cod_uf == code) {
                match id {
                    CIBGE_IND_UF_AREA => u.area = val,
                    CIBGE_IND_UF_POPULACAO => u.populacao = val.trunc() as i64,
                    _ => {}
                }
            }
        })?;
        Ok(())
    }
    pub fn fetch_municipalities(&mut self) -> Result<&[IbgeMunicipality], IbgeError> {
        self.fetch_ufs()?;
        if self.ufs.iter().all(|u| u.cidades_carregadas) {
            return Ok(&self.municipalities);
        }
        let body = self.get(CIBGE_URL_MUN)?;
        let value: Value =
            serde_json::from_str(&body).map_err(|e| IbgeError::Json(e.to_string()))?;
        let rows = value
            .as_array()
            .ok_or_else(|| IbgeError::Json("esperado array de municípios".into()))?;
        self.municipalities = parse_cities(rows, self.ignore_case_accents)?;
        for uf in &mut self.ufs {
            uf.cidades_carregadas = true;
        }
        self.save_cache_if_enabled()?;
        Ok(&self.municipalities)
    }
    pub fn fetch_municipalities_uf(
        &mut self,
        uf_code: i32,
    ) -> Result<&[IbgeMunicipality], IbgeError> {
        self.fetch_ufs()?;
        let idx = self
            .ufs
            .iter()
            .position(|u| u.cod_uf == uf_code)
            .ok_or_else(|| IbgeError::InvalidUf(uf_code.to_string()))?;
        if self.ufs[idx].cidades_carregadas {
            return Ok(&self.municipalities);
        }
        let url = CIBGE_URL_MUN_UF.replace("{idUF}", &format!("{uf_code:02}"));
        let body = self.get(&url)?;
        let value: Value =
            serde_json::from_str(&body).map_err(|e| IbgeError::Json(e.to_string()))?;
        let rows = value
            .as_array()
            .ok_or_else(|| IbgeError::Json("esperado array de municípios".into()))?;
        let fetched = parse_cities(rows, self.ignore_case_accents)?;
        self.municipalities.retain(|c| c.cod_uf != uf_code);
        self.municipalities.extend(fetched);
        self.ufs[idx].cidades_carregadas = true;
        self.save_cache_if_enabled()?;
        Ok(&self.municipalities)
    }
    pub fn sort_ufs_by_code(&mut self) {
        self.ufs.sort_by_key(|u| u.cod_uf);
    }
    pub fn sort_ufs_by_name(&mut self) {
        self.ufs.sort_by(|a, b| a.nome.cmp(&b.nome));
    }
    pub fn sort_municipalities_by_code(&mut self) {
        self.municipalities.sort_by_key(|c| c.cod_municipio);
    }
    pub fn sort_municipalities_by_name(&mut self) {
        self.municipalities
            .sort_by(|a, b| a.municipio_idx.cmp(&b.municipio_idx));
    }

    pub fn uf_to_code(&mut self, uf: &str) -> Result<i32, IbgeError> {
        self.fetch_ufs()?;
        Ok(self
            .ufs
            .iter()
            .find(|x| x.uf.eq_ignore_ascii_case(uf))
            .map(|x| x.cod_uf)
            .unwrap_or(-1))
    }
    pub fn search_code(&mut self, code: i32) -> Result<Vec<IbgeMunicipality>, IbgeError> {
        if code == 0 {
            return Err(IbgeError::InvalidMunicipalityCode);
        }
        let uf = code
            .to_string()
            .chars()
            .take(2)
            .collect::<String>()
            .parse::<i32>()
            .map_err(|_| IbgeError::InvalidMunicipalityCode)?;
        self.fetch_municipalities_uf(uf)?;
        let result = self
            .municipalities
            .iter()
            .filter(|c| c.cod_municipio == code)
            .cloned()
            .collect();
        self.signal_search();
        Ok(result)
    }
    pub fn search_uf(&mut self, uf: &str) -> Result<Vec<IbgeMunicipality>, IbgeError> {
        let code = self.uf_to_code(uf.trim())?;
        if code < 0 {
            return Err(IbgeError::InvalidUf(uf.into()));
        }
        self.search_uf_code(code)
    }
    pub fn search_uf_code(&mut self, code: i32) -> Result<Vec<IbgeMunicipality>, IbgeError> {
        self.fetch_municipalities_uf(code)?;
        let mut result: Vec<_> = self
            .municipalities
            .iter()
            .filter(|c| c.cod_uf == code)
            .cloned()
            .collect();
        result.sort_by_key(|c| c.cod_municipio);
        self.signal_search();
        Ok(result)
    }
    pub fn search_name(
        &mut self,
        name: &str,
        uf: Option<&str>,
        exact: bool,
    ) -> Result<Vec<IbgeMunicipality>, IbgeError> {
        if name.trim().is_empty() {
            return Err(IbgeError::InvalidData(
                "nome do município deve ser informado".into(),
            ));
        }
        if let Some(uf) = uf.filter(|x| !x.trim().is_empty()) {
            let code = self.uf_to_code(uf.trim())?;
            if code < 0 {
                return Err(IbgeError::InvalidUf(uf.into()));
            }
            self.fetch_municipalities_uf(code)?;
        } else {
            self.fetch_municipalities()?;
        }
        let needle = normalize(name, self.ignore_case_accents);
        let mut out: Vec<_> = self
            .municipalities
            .iter()
            .filter(|c| {
                uf.map_or(true, |s| c.uf.eq_ignore_ascii_case(s.trim()))
                    && if exact {
                        c.municipio_idx == needle
                    } else {
                        c.municipio_idx.starts_with(&needle)
                    }
            })
            .cloned()
            .collect();
        out.sort_by(|a, b| {
            a.municipio_idx
                .cmp(&b.municipio_idx)
                .then(a.cod_municipio.cmp(&b.cod_municipio))
        });
        self.signal_search();
        Ok(out)
    }
    fn signal_search(&mut self) {
        if let Some(cb) = self.on_search.as_mut() {
            cb();
        }
    }

    pub fn fetch_municipality_statistics(&mut self, code: i32) -> Result<(), IbgeError> {
        self.fetch_municipality_statistics_list(&code.to_string())
    }
    pub fn fetch_uf_municipality_statistics(&mut self, uf_code: i32) -> Result<(), IbgeError> {
        self.fetch_municipalities_uf(uf_code)?;
        let ids: Vec<String> = self
            .municipalities
            .iter()
            .filter(|c| c.cod_uf == uf_code)
            .map(|c| c.cod_municipio.to_string())
            .collect();
        for chunk in ids.chunks(25) {
            self.fetch_municipality_statistics_list(&chunk.join("|"))?;
        }
        self.save_cache_if_enabled()
    }
    pub fn fetch_municipality_statistics_list(&mut self, codes: &str) -> Result<(), IbgeError> {
        let indicators = format!("{}|{}", CIBGE_IND_MUN_AREA, CIBGE_IND_MUN_POPULACAO);
        let url = CIBGE_URL_EST_MUN
            .replace("{indicadores}", &indicators)
            .replace("{idMunicipio}", codes);
        let body = self.get(&url)?;
        let value: Value =
            serde_json::from_str(&body).map_err(|e| IbgeError::Json(e.to_string()))?;
        parse_stats(&value, |id, code, val| {
            if let Some(c) = self
                .municipalities
                .iter_mut()
                .find(|c| c.cod_municipio / 10 == code)
            {
                match id {
                    CIBGE_IND_MUN_AREA => c.area = val,
                    CIBGE_IND_MUN_POPULACAO => c.populacao = val.trunc() as i64,
                    _ => {}
                }
            }
        })?;
        self.save_cache_if_enabled()
    }
    pub fn export_municipalities_text(&mut self) -> Vec<String> {
        self.municipalities.sort_by_key(|c| c.cod_municipio);
        let mut out = vec![];
        let mut current = 0;
        for c in &self.municipalities {
            if current != c.cod_uf {
                current = c.cod_uf;
                if let Some(uf) = self.ufs.iter().find(|u| u.cod_uf == current) {
                    out.push(uf.as_string());
                }
            }
            out.push(c.as_string());
        }
        out
    }
}

fn i32v(v: &Value) -> Result<i32, IbgeError> {
    v.as_i64()
        .and_then(|n| i32::try_from(n).ok())
        .or_else(|| v.as_str().and_then(|s| s.parse().ok()))
        .ok_or_else(|| IbgeError::Json(format!("inteiro ausente/inválido: {v}")))
}
fn strv(v: &Value) -> Result<String, IbgeError> {
    v.as_str()
        .map(str::to_owned)
        .ok_or_else(|| IbgeError::Json(format!("texto ausente/inválido: {v}")))
}
fn parse_cities(rows: &[Value], ignore: bool) -> Result<Vec<IbgeMunicipality>, IbgeError> {
    rows.iter()
        .map(|row| {
            let (uf, sigla) = if !row["microrregiao"]["mesorregiao"]["UF"].is_null() {
                (&row["microrregiao"]["mesorregiao"]["UF"], "")
            } else {
                (&row["regiao-imediata"]["regiao-intermediaria"]["UF"], "")
            };
            let name = strv(&row["nome"])?;
            Ok(IbgeMunicipality {
                cod_municipio: i32v(&row["id"])?,
                municipio_idx: normalize(&name, ignore),
                municipio: name,
                cod_uf: i32v(&uf["id"])?,
                uf: if sigla.is_empty() {
                    strv(&uf["sigla"])?
                } else {
                    sigla.into()
                },
                ..Default::default()
            })
        })
        .collect()
}
fn parse_stats<F: FnMut(u32, i32, f64)>(root: &Value, mut apply: F) -> Result<(), IbgeError> {
    let entries = root
        .as_array()
        .ok_or_else(|| IbgeError::Json("esperado array de indicadores".into()))?;
    for entry in entries {
        let id = i32v(&entry["id"])? as u32;
        let rows = entry["res"]
            .as_array()
            .ok_or_else(|| IbgeError::Json("indicador sem res".into()))?;
        for row in rows {
            let code = i32v(&row["localidade"])?;
            let res = row["res"]
                .as_object()
                .ok_or_else(|| IbgeError::Json("resultado sem valores por ano".into()))?;
            let value = res
                .values()
                .last()
                .map(json_number)
                .transpose()?
                .unwrap_or(0.0);
            apply(id, code, value);
        }
    }
    Ok(())
}
fn json_number(v: &Value) -> Result<f64, IbgeError> {
    if let Some(n) = v.as_f64() {
        return Ok(n);
    }
    if let Some(s) = v.as_str() {
        return s
            .replace(',', ".")
            .parse()
            .map_err(|_| IbgeError::Json(format!("valor estatístico inválido: {s}")));
    }
    Ok(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    const UFS: &str = r#"[{"id":42,"sigla":"SC","nome":"Santa Catarina","regiao":{"sigla":"S","nome":"Sul"}},{"id":35,"sigla":"SP","nome":"São Paulo","regiao":{"sigla":"SE","nome":"Sudeste"}}]"#;
    const CITIES: &str = r#"[{"id":4204202,"nome":"Chapecó","microrregiao":{"mesorregiao":{"UF":{"id":42,"sigla":"SC"}}}},{"id":4200051,"nome":"Abdon Batista","microrregiao":{"mesorregiao":{"UF":{"id":42,"sigla":"SC"}}}}]"#;
    fn client() -> IbgeClient<impl HttpTransport> {
        let mut client = IbgeClient::new(|url: &str| {
            Ok(if url == CIBGE_URL_UF {
                UFS.into()
            } else {
                CITIES.into()
            })
        });
        client.set_cache_file(None);
        client
    }
    #[test]
    fn record_roundtrip_and_format() {
        let u = IbgeUf {
            cod_uf: 42,
            uf: "SC".into(),
            nome: "Santa Catarina".into(),
            cod_regiao: "S".into(),
            regiao: "Sul".into(),
            area: 95730.0,
            populacao: 7600000,
            ..Default::default()
        };
        assert_eq!(IbgeUf::from_string(&u.as_string()).unwrap(), u);
    }
    #[test]
    fn fetch_and_search_normalized() {
        let mut c = client();
        c.ignore_case_accents = true;
        let rows = c.search_name("chapeco", Some("sc"), true).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].cod_municipio, 4204202);
    }
    #[test]
    fn prefix_search_returns_sorted() {
        let mut c = client();
        let rows = c.search_name("Ab", Some("SC"), false).unwrap();
        assert_eq!(rows[0].municipio, "Abdon Batista");
    }
    #[test]
    fn cache_roundtrip() {
        let mut c = client();
        c.fetch_municipalities().unwrap();
        let text = c.cache_text();
        let mut d = client();
        d.load_cache_text(&text).unwrap();
        assert_eq!(d.municipalities.len(), 2);
        assert_eq!(d.ufs.len(), 1);
    }
    #[test]
    fn callback_can_supply_cache_without_file() {
        let mut c = client();
        c.set_cache_file(None);
        c.set_cache_callbacks(
            || {
                Ok(Some(
                    "42|SC|Santa Catarina|S|Sul|95730|7600000\n4204202|Chapecó|42|SC|0|0".into(),
                ))
            },
            |_| Ok(true),
        );
        assert_eq!(c.search_code(4204202).unwrap().len(), 1);
    }
    #[test]
    fn parses_ibge_indicator_statistics() {
        let mut c = IbgeClient::new(|url: &str| {
            if url == CIBGE_URL_UF {
                Ok(UFS.into())
            } else {
                Ok(r#"[{"id":48980,"res":[{"localidade":42,"res":{"2022":"95730.684"}}]},{"id":48985,"res":[{"localidade":42,"res":{"2022":"7600000"}}]}]"#.into())
            }
        });
        c.set_cache_file(None);
        c.fetch_uf_statistics().unwrap();
        let sc = c.ufs.iter().find(|u| u.cod_uf == 42).unwrap();
        assert_eq!(sc.area, 95730.684);
        assert_eq!(sc.populacao, 7_600_000);
    }
    #[test]
    fn rejects_bad_cache_row() {
        assert!(IbgeMunicipality::from_string("broken", false).is_err());
    }
}
