//! Catálogo versionado de endpoints oficiais NF-e/NFC-e 4.00 e Ambiente Nacional.
//!
//! Os endereços aqui registrados reproduzem apenas combinações diretamente
//! verificadas nas tabelas públicas dos portais oficiais em `2026-12-02`
//! (Portal Nacional NF-e `WebServices.aspx` e Portal SVRS NF-e/NFC-e).
//! Combinações ausentes, ambíguas ou divergentes entre fontes oficiais retornam
//! `Err(NfeError::UnsupportedSefazEndpoint)` sem inferência nem sondagem remota.

use super::sefaz::{SefazEndpoint, SefazEnvironment, SefazService};
use super::NfeError;

const PORTAL_NACIONAL_SOURCE: &str =
    "Portal Nacional NF-e (nfe.fazenda.gov.br/portal/WebServices.aspx, 2026-12-02)";
const PORTAL_SVRS_NFE_SOURCE: &str =
    "Portal SVRS NF-e (dfe-portal.svrs.rs.gov.br/NFE/Servicos, 2026-12-02)";
const PORTAL_SVRS_NFCE_SOURCE: &str =
    "Portal SVRS NFC-e (dfe-portal.svrs.rs.gov.br/Nfce/Servicos, 2026-12-02)";

const SVRS_REGISTRATION_UFS: &[&str] = &["AC", "ES", "PB", "RN", "SC"];
const SVRS_NFE_UFS: &[&str] = &[
    "AC", "AL", "AP", "CE", "DF", "ES", "PA", "PB", "PI", "RJ", "RN", "RO", "RR", "SC", "SE", "TO",
];
const SVC_AN_UFS: &[&str] = &[
    "AC", "AL", "AP", "CE", "DF", "ES", "MG", "PA", "PB", "PI", "RJ", "RN", "RO", "RR", "RS", "SC",
    "SE", "SP", "TO",
];
const SVC_RS_UFS: &[&str] = &["AM", "BA", "GO", "MA", "MS", "MT", "PE", "PR"];

/// Modelo fiscal suportado pelo catálogo NF-e/NFC-e.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NfeFiscalModel {
    Nfe,
    Nfce,
}

impl NfeFiscalModel {
    pub const fn code(self) -> &'static str {
        match self {
            Self::Nfe => "55",
            Self::Nfce => "65",
        }
    }

    pub const fn numeric_code(self) -> u8 {
        match self {
            Self::Nfe => 55,
            Self::Nfce => 65,
        }
    }

    pub fn from_numeric_code(code: u8) -> Result<Self, NfeError> {
        match code {
            55 => Ok(Self::Nfe),
            65 => Ok(Self::Nfce),
            _ => Err(NfeError::UnsupportedSefazEndpoint),
        }
    }
}

/// Modo de roteamento selecionado explicitamente para resolução de endpoint.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SefazRoutingMode {
    Normal,
    ContingencySvc,
}

/// Autorizador oficial ou ambiente nacional no catálogo SEFAZ.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SefazAuthorizer {
    Am,
    Ba,
    Go,
    Mg,
    Ms,
    Mt,
    Pe,
    Pr,
    Rs,
    Sp,
    Svan,
    Svrs,
    SvcAn,
    SvcRs,
    An,
}

impl SefazAuthorizer {
    pub const fn code(self) -> &'static str {
        match self {
            Self::Am => "AM",
            Self::Ba => "BA",
            Self::Go => "GO",
            Self::Mg => "MG",
            Self::Ms => "MS",
            Self::Mt => "MT",
            Self::Pe => "PE",
            Self::Pr => "PR",
            Self::Rs => "RS",
            Self::Sp => "SP",
            Self::Svan => "SVAN",
            Self::Svrs => "SVRS",
            Self::SvcAn => "SVC-AN",
            Self::SvcRs => "SVC-RS",
            Self::An => "AN",
        }
    }
}

/// Entrada resolvida e rastreável do catálogo versionado de endpoints.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SefazCatalogEntry {
    pub catalog_version: &'static str,
    pub authorizer: SefazAuthorizer,
    pub model: NfeFiscalModel,
    pub service: SefazService,
    pub environment: SefazEnvironment,
    pub routing: SefazRoutingMode,
    pub service_version: &'static str,
    pub source: &'static str,
    pub url: &'static str,
}

impl SefazCatalogEntry {
    /// Constrói um `SefazEndpoint` validado para o ambiente desta entrada.
    pub fn to_endpoint(&self) -> Result<SefazEndpoint, NfeError> {
        SefazEndpoint::new(self.environment, self.url)
    }
}

/// Catálogo estático e versionado de URLs oficiais NF-e/NFC-e.
pub struct SefazEndpointCatalog;

impl SefazEndpointCatalog {
    pub const VERSION: &'static str = "2026-12-02";

    pub const fn version() -> &'static str {
        Self::VERSION
    }

    /// Resolve um serviço estadual ou virtual a partir da UF explícita.
    ///
    /// Serviços exclusivamente nacionais (`DfeDistribution`) não são inferidos por
    /// UF e devem ser resolvidos explicitamente via `resolve_national` ou
    /// `resolve_authorizer(SefazAuthorizer::An, ...)`.
    pub fn resolve_uf(
        uf: &str,
        model: NfeFiscalModel,
        service: SefazService,
        environment: SefazEnvironment,
        routing: SefazRoutingMode,
    ) -> Result<SefazCatalogEntry, NfeError> {
        if matches!(service, SefazService::DfeDistribution) {
            return Err(NfeError::UnsupportedSefazEndpoint);
        }

        let normalized_uf = normalize_uf(uf)?;
        let uf_code = normalized_uf.as_str();

        let authorizer = match (model, routing, environment) {
            (NfeFiscalModel::Nfe, SefazRoutingMode::Normal, SefazEnvironment::Production) => {
                resolve_nfe_normal_uf(uf_code, true)?
            }
            (NfeFiscalModel::Nfe, SefazRoutingMode::Normal, SefazEnvironment::Homologation) => {
                resolve_nfe_normal_uf(uf_code, false)?
            }
            (
                NfeFiscalModel::Nfe,
                SefazRoutingMode::ContingencySvc,
                SefazEnvironment::Production,
            ) => {
                if SVC_AN_UFS.contains(&uf_code) {
                    SefazAuthorizer::SvcAn
                } else if SVC_RS_UFS.contains(&uf_code) {
                    SefazAuthorizer::SvcRs
                } else {
                    return Err(NfeError::UnsupportedSefazEndpoint);
                }
            }
            (
                NfeFiscalModel::Nfe,
                SefazRoutingMode::ContingencySvc,
                SefazEnvironment::Homologation,
            ) => return Err(NfeError::UnsupportedSefazEndpoint),
            (NfeFiscalModel::Nfce, SefazRoutingMode::Normal, _) => resolve_nfce_direct_uf(uf_code)?,
            (NfeFiscalModel::Nfce, SefazRoutingMode::ContingencySvc, _) => {
                return Err(NfeError::UnsupportedSefazEndpoint);
            }
        };

        if matches!(authorizer, SefazAuthorizer::Svrs)
            && matches!(model, NfeFiscalModel::Nfe)
            && matches!(service, SefazService::RegistrationQuery)
            && !SVRS_REGISTRATION_UFS.contains(&uf_code)
        {
            return Err(NfeError::UnsupportedSefazEndpoint);
        }

        Self::resolve_authorizer(authorizer, model, service, environment, routing)
    }

    /// Resolve explicitamente um serviço do Ambiente Nacional (`AN`).
    pub fn resolve_national(
        service: SefazService,
        environment: SefazEnvironment,
    ) -> Result<SefazCatalogEntry, NfeError> {
        Self::resolve_authorizer(
            SefazAuthorizer::An,
            NfeFiscalModel::Nfe,
            service,
            environment,
            SefazRoutingMode::Normal,
        )
    }

    /// Resolve uma entrada a partir do autorizador oficial explícito.
    pub fn resolve_authorizer(
        authorizer: SefazAuthorizer,
        model: NfeFiscalModel,
        service: SefazService,
        environment: SefazEnvironment,
        routing: SefazRoutingMode,
    ) -> Result<SefazCatalogEntry, NfeError> {
        validate_authorizer_routing(authorizer, model, routing)?;

        let (service_version, source, url) = match (model, environment, routing, authorizer) {
            (
                NfeFiscalModel::Nfe,
                SefazEnvironment::Production,
                SefazRoutingMode::Normal,
                SefazAuthorizer::An,
            ) => {
                let (ver, url) = lookup_service(AN_PROD_SERVICES, service)?;
                return Ok(build_entry(
                    authorizer,
                    model,
                    service,
                    environment,
                    routing,
                    ver,
                    PORTAL_NACIONAL_SOURCE,
                    url,
                ));
            }
            (
                NfeFiscalModel::Nfe,
                SefazEnvironment::Homologation,
                SefazRoutingMode::Normal,
                SefazAuthorizer::An,
            ) => return Err(NfeError::UnsupportedSefazEndpoint),
            (NfeFiscalModel::Nfe, SefazEnvironment::Production, SefazRoutingMode::Normal, auth) => {
                (
                    "4.00",
                    PORTAL_NACIONAL_SOURCE,
                    lookup_nfe_prod_url(auth, service)?,
                )
            }
            (
                NfeFiscalModel::Nfe,
                SefazEnvironment::Production,
                SefazRoutingMode::ContingencySvc,
                SefazAuthorizer::SvcAn,
            ) => (
                "4.00",
                PORTAL_NACIONAL_SOURCE,
                lookup_service(SVAN_SVC_AN_PROD_SERVICES, service)?,
            ),
            (
                NfeFiscalModel::Nfe,
                SefazEnvironment::Production,
                SefazRoutingMode::ContingencySvc,
                SefazAuthorizer::SvcRs,
            ) => (
                "4.00",
                PORTAL_NACIONAL_SOURCE,
                lookup_service(SVC_RS_PROD_SERVICES, service)?,
            ),
            (
                NfeFiscalModel::Nfe,
                SefazEnvironment::Homologation,
                SefazRoutingMode::Normal,
                auth,
            ) => (
                "4.00",
                PORTAL_SVRS_NFE_SOURCE,
                lookup_nfe_homolog_url(auth, service)?,
            ),
            (NfeFiscalModel::Nfce, env, SefazRoutingMode::Normal, auth) => (
                "4.00",
                PORTAL_SVRS_NFCE_SOURCE,
                lookup_nfce_url(auth, env, service)?,
            ),
            (
                NfeFiscalModel::Nfe | NfeFiscalModel::Nfce,
                _,
                SefazRoutingMode::ContingencySvc,
                _,
            ) => return Err(NfeError::UnsupportedSefazEndpoint),
        };

        Ok(build_entry(
            authorizer,
            model,
            service,
            environment,
            routing,
            service_version,
            source,
            url,
        ))
    }
}

#[allow(clippy::too_many_arguments)]
fn build_entry(
    authorizer: SefazAuthorizer,
    model: NfeFiscalModel,
    service: SefazService,
    environment: SefazEnvironment,
    routing: SefazRoutingMode,
    service_version: &'static str,
    source: &'static str,
    url: &'static str,
) -> SefazCatalogEntry {
    SefazCatalogEntry {
        catalog_version: SefazEndpointCatalog::VERSION,
        authorizer,
        model,
        service,
        environment,
        routing,
        service_version,
        source,
        url,
    }
}

fn normalize_uf(uf: &str) -> Result<String, NfeError> {
    let trimmed = uf.trim();
    if trimmed.len() != 2 || !trimmed.bytes().all(|b| b.is_ascii_alphabetic()) {
        return Err(NfeError::UnsupportedSefazEndpoint);
    }
    Ok(trimmed.to_ascii_uppercase())
}

fn resolve_nfe_normal_uf(uf: &str, include_svan: bool) -> Result<SefazAuthorizer, NfeError> {
    match uf {
        "AM" => Ok(SefazAuthorizer::Am),
        "BA" => Ok(SefazAuthorizer::Ba),
        "GO" => Ok(SefazAuthorizer::Go),
        "MG" => Ok(SefazAuthorizer::Mg),
        "MS" => Ok(SefazAuthorizer::Ms),
        "MT" => Ok(SefazAuthorizer::Mt),
        "PE" => Ok(SefazAuthorizer::Pe),
        "PR" => Ok(SefazAuthorizer::Pr),
        "RS" => Ok(SefazAuthorizer::Rs),
        "SP" => Ok(SefazAuthorizer::Sp),
        "MA" if include_svan => Ok(SefazAuthorizer::Svan),
        _ if SVRS_NFE_UFS.contains(&uf) => Ok(SefazAuthorizer::Svrs),
        _ => Err(NfeError::UnsupportedSefazEndpoint),
    }
}

fn resolve_nfce_direct_uf(uf: &str) -> Result<SefazAuthorizer, NfeError> {
    match uf {
        "AM" => Ok(SefazAuthorizer::Am),
        "GO" => Ok(SefazAuthorizer::Go),
        "MS" => Ok(SefazAuthorizer::Ms),
        "MT" => Ok(SefazAuthorizer::Mt),
        "PR" => Ok(SefazAuthorizer::Pr),
        "RS" => Ok(SefazAuthorizer::Rs),
        "SP" => Ok(SefazAuthorizer::Sp),
        _ => Err(NfeError::UnsupportedSefazEndpoint),
    }
}

fn validate_authorizer_routing(
    authorizer: SefazAuthorizer,
    model: NfeFiscalModel,
    routing: SefazRoutingMode,
) -> Result<(), NfeError> {
    match (model, routing, authorizer) {
        (NfeFiscalModel::Nfce, SefazRoutingMode::ContingencySvc, _) => {
            Err(NfeError::UnsupportedSefazEndpoint)
        }
        (_, SefazRoutingMode::ContingencySvc, SefazAuthorizer::SvcAn | SefazAuthorizer::SvcRs) => {
            Ok(())
        }
        (_, SefazRoutingMode::ContingencySvc, _) => Err(NfeError::UnsupportedSefazEndpoint),
        (_, SefazRoutingMode::Normal, SefazAuthorizer::SvcAn | SefazAuthorizer::SvcRs) => {
            Err(NfeError::UnsupportedSefazEndpoint)
        }
        (NfeFiscalModel::Nfce, SefazRoutingMode::Normal, SefazAuthorizer::An) => {
            Err(NfeError::UnsupportedSefazEndpoint)
        }
        _ => Ok(()),
    }
}

fn lookup_service<T: Copy>(
    table: &[(SefazService, T)],
    service: SefazService,
) -> Result<T, NfeError> {
    table
        .iter()
        .find(|(candidate, _)| *candidate == service)
        .map(|(_, value)| *value)
        .ok_or(NfeError::UnsupportedSefazEndpoint)
}

fn lookup_nfe_prod_url(
    authorizer: SefazAuthorizer,
    service: SefazService,
) -> Result<&'static str, NfeError> {
    let table = match authorizer {
        SefazAuthorizer::Am => AM_NFE_PROD_SERVICES,
        SefazAuthorizer::Ba => BA_NFE_PROD_SERVICES,
        SefazAuthorizer::Go => GO_NFE_PROD_SERVICES,
        SefazAuthorizer::Mg => MG_NFE_PROD_SERVICES,
        SefazAuthorizer::Ms => MS_NFE_PROD_SERVICES,
        SefazAuthorizer::Mt => MT_NFE_PROD_SERVICES,
        SefazAuthorizer::Pe => PE_NFE_PROD_SERVICES,
        SefazAuthorizer::Pr => PR_NFE_PROD_SERVICES,
        SefazAuthorizer::Rs => RS_NFE_PROD_SERVICES,
        SefazAuthorizer::Sp => SP_NFE_PROD_SERVICES,
        SefazAuthorizer::Svan => SVAN_SVC_AN_PROD_SERVICES,
        SefazAuthorizer::Svrs => SVRS_NFE_PROD_SERVICES,
        SefazAuthorizer::SvcAn | SefazAuthorizer::SvcRs | SefazAuthorizer::An => {
            return Err(NfeError::UnsupportedSefazEndpoint);
        }
    };
    lookup_service(table, service)
}

fn lookup_nfe_homolog_url(
    authorizer: SefazAuthorizer,
    service: SefazService,
) -> Result<&'static str, NfeError> {
    let table = match authorizer {
        SefazAuthorizer::Am => AM_NFE_HOMOLOG_SERVICES,
        SefazAuthorizer::Ba => BA_NFE_HOMOLOG_SERVICES,
        SefazAuthorizer::Go => GO_NFE_HOMOLOG_SERVICES,
        SefazAuthorizer::Mg => MG_NFE_HOMOLOG_SERVICES,
        SefazAuthorizer::Ms => MS_NFE_HOMOLOG_SERVICES,
        SefazAuthorizer::Mt => MT_NFE_HOMOLOG_SERVICES,
        SefazAuthorizer::Pe => PE_NFE_HOMOLOG_SERVICES,
        SefazAuthorizer::Pr => PR_NFE_HOMOLOG_SERVICES,
        SefazAuthorizer::Rs => RS_NFE_HOMOLOG_SERVICES,
        SefazAuthorizer::Sp => SP_NFE_HOMOLOG_SERVICES,
        SefazAuthorizer::Svrs => SVRS_NFE_HOMOLOG_SERVICES,
        // SVAN em homologação diverge entre portais/SEFAZ estaduais e permanece fora do catálogo.
        SefazAuthorizer::Svan
        | SefazAuthorizer::SvcAn
        | SefazAuthorizer::SvcRs
        | SefazAuthorizer::An => return Err(NfeError::UnsupportedSefazEndpoint),
    };
    lookup_service(table, service)
}

fn lookup_nfce_url(
    authorizer: SefazAuthorizer,
    environment: SefazEnvironment,
    service: SefazService,
) -> Result<&'static str, NfeError> {
    let table = match (authorizer, environment) {
        (SefazAuthorizer::Am, SefazEnvironment::Production) => AM_NFCE_PROD_SERVICES,
        (SefazAuthorizer::Am, SefazEnvironment::Homologation) => AM_NFCE_HOMOLOG_SERVICES,
        (SefazAuthorizer::Go, SefazEnvironment::Production) => GO_NFE_PROD_SERVICES,
        (SefazAuthorizer::Go, SefazEnvironment::Homologation) => GO_NFE_HOMOLOG_SERVICES,
        (SefazAuthorizer::Ms, SefazEnvironment::Production) => MS_NFCE_PROD_SERVICES,
        (SefazAuthorizer::Ms, SefazEnvironment::Homologation) => MS_NFCE_HOMOLOG_SERVICES,
        (SefazAuthorizer::Mt, SefazEnvironment::Production) => MT_NFCE_PROD_SERVICES,
        (SefazAuthorizer::Mt, SefazEnvironment::Homologation) => MT_NFCE_HOMOLOG_SERVICES,
        (SefazAuthorizer::Pr, SefazEnvironment::Production) => PR_NFCE_PROD_SERVICES,
        (SefazAuthorizer::Pr, SefazEnvironment::Homologation) => PR_NFCE_HOMOLOG_SERVICES,
        (SefazAuthorizer::Rs, SefazEnvironment::Production) => RS_NFCE_PROD_SERVICES,
        (SefazAuthorizer::Rs, SefazEnvironment::Homologation) => RS_NFCE_HOMOLOG_SERVICES,
        (SefazAuthorizer::Sp, SefazEnvironment::Production) => SP_NFCE_PROD_SERVICES,
        (SefazAuthorizer::Sp, SefazEnvironment::Homologation) => SP_NFCE_HOMOLOG_SERVICES,
        (SefazAuthorizer::Svrs, SefazEnvironment::Production) => SVRS_NFCE_PROD_SERVICES,
        (SefazAuthorizer::Svrs, SefazEnvironment::Homologation) => SVRS_NFCE_HOMOLOG_SERVICES,
        _ => return Err(NfeError::UnsupportedSefazEndpoint),
    };
    lookup_service(table, service)
}

const AN_PROD_SERVICES: &[(SefazService, (&str, &str))] = &[
    (
        SefazService::DfeDistribution,
        (
            "1.00",
            "https://www1.nfe.fazenda.gov.br/NFeDistribuicaoDFe/NFeDistribuicaoDFe.asmx",
        ),
    ),
    (
        SefazService::EventReception,
        (
            "4.00",
            "https://www.nfe.fazenda.gov.br/NFeRecepcaoEvento4/NFeRecepcaoEvento4.asmx",
        ),
    ),
];

const AM_NFE_PROD_SERVICES: &[(SefazService, &str)] = &[
    (
        SefazService::Inutilization,
        "https://nfe.sefaz.am.gov.br/services2/services/NfeInutilizacao4",
    ),
    (
        SefazService::ProtocolQuery,
        "https://nfe.sefaz.am.gov.br/services2/services/NfeConsulta4",
    ),
    (
        SefazService::ServiceStatus,
        "https://nfe.sefaz.am.gov.br/services2/services/NfeStatusServico4",
    ),
    (
        SefazService::RegistrationQuery,
        "https://nfe.sefaz.am.gov.br/services2/services/CadConsultaCadastro4",
    ),
    (
        SefazService::EventReception,
        "https://nfe.sefaz.am.gov.br/services2/services/RecepcaoEvento4",
    ),
    (
        SefazService::Authorization,
        "https://nfe.sefaz.am.gov.br/services2/services/NfeAutorizacao4",
    ),
    (
        SefazService::AuthorizationReturn,
        "https://nfe.sefaz.am.gov.br/services2/services/NfeRetAutorizacao4",
    ),
];

const AM_NFE_HOMOLOG_SERVICES: &[(SefazService, &str)] = &[
    (
        SefazService::Inutilization,
        "https://homnfe.sefaz.am.gov.br/services2/services/NfeInutilizacao4",
    ),
    (
        SefazService::ProtocolQuery,
        "https://homnfe.sefaz.am.gov.br/services2/services/NfeConsulta4",
    ),
    (
        SefazService::ServiceStatus,
        "https://homnfe.sefaz.am.gov.br/services2/services/NfeStatusServico4",
    ),
    (
        SefazService::EventReception,
        "https://homnfe.sefaz.am.gov.br/services2/services/RecepcaoEvento4",
    ),
    (
        SefazService::Authorization,
        "https://homnfe.sefaz.am.gov.br/services2/services/NfeAutorizacao4",
    ),
    (
        SefazService::AuthorizationReturn,
        "https://homnfe.sefaz.am.gov.br/services2/services/NfeRetAutorizacao4",
    ),
];

const BA_NFE_PROD_SERVICES: &[(SefazService, &str)] = &[
    (
        SefazService::Inutilization,
        "https://nfe.sefaz.ba.gov.br/webservices/NFeInutilizacao4/NFeInutilizacao4.asmx",
    ),
    (
        SefazService::ProtocolQuery,
        "https://nfe.sefaz.ba.gov.br/webservices/NFeConsultaProtocolo4/NFeConsultaProtocolo4.asmx",
    ),
    (
        SefazService::ServiceStatus,
        "https://nfe.sefaz.ba.gov.br/webservices/NFeStatusServico4/NFeStatusServico4.asmx",
    ),
    (
        SefazService::RegistrationQuery,
        "https://nfe.sefaz.ba.gov.br/webservices/CadConsultaCadastro4/CadConsultaCadastro4.asmx",
    ),
    (
        SefazService::EventReception,
        "https://nfe.sefaz.ba.gov.br/webservices/NFeRecepcaoEvento4/NFeRecepcaoEvento4.asmx",
    ),
    (
        SefazService::Authorization,
        "https://nfe.sefaz.ba.gov.br/webservices/NFeAutorizacao4/NFeAutorizacao4.asmx",
    ),
    (
        SefazService::AuthorizationReturn,
        "https://nfe.sefaz.ba.gov.br/webservices/NFeRetAutorizacao4/NFeRetAutorizacao4.asmx",
    ),
];

const BA_NFE_HOMOLOG_SERVICES: &[(SefazService, &str)] = &[
    (
        SefazService::Inutilization,
        "https://hnfe.sefaz.ba.gov.br/webservices/NFeInutilizacao4/NFeInutilizacao4.asmx",
    ),
    (
        SefazService::ProtocolQuery,
        "https://hnfe.sefaz.ba.gov.br/webservices/NFeConsultaProtocolo4/NFeConsultaProtocolo4.asmx",
    ),
    (
        SefazService::ServiceStatus,
        "https://hnfe.sefaz.ba.gov.br/webservices/NFeStatusServico4/NFeStatusServico4.asmx",
    ),
    (
        SefazService::RegistrationQuery,
        "https://hnfe.sefaz.ba.gov.br/webservices/CadConsultaCadastro4/CadConsultaCadastro4.asmx",
    ),
    (
        SefazService::EventReception,
        "https://hnfe.sefaz.ba.gov.br/webservices/NFeRecepcaoEvento4/NFeRecepcaoEvento4.asmx",
    ),
    (
        SefazService::Authorization,
        "https://hnfe.sefaz.ba.gov.br/webservices/NFeAutorizacao4/NFeAutorizacao4.asmx",
    ),
    (
        SefazService::AuthorizationReturn,
        "https://hnfe.sefaz.ba.gov.br/webservices/NFeRetAutorizacao4/NFeRetAutorizacao4.asmx",
    ),
];

const GO_NFE_PROD_SERVICES: &[(SefazService, &str)] = &[
    (
        SefazService::Inutilization,
        "https://nfe.sefaz.go.gov.br/nfe/services/NFeInutilizacao4",
    ),
    (
        SefazService::ProtocolQuery,
        "https://nfe.sefaz.go.gov.br/nfe/services/NFeConsultaProtocolo4",
    ),
    (
        SefazService::ServiceStatus,
        "https://nfe.sefaz.go.gov.br/nfe/services/NFeStatusServico4",
    ),
    (
        SefazService::RegistrationQuery,
        "https://nfe.sefaz.go.gov.br/nfe/services/CadConsultaCadastro4",
    ),
    (
        SefazService::EventReception,
        "https://nfe.sefaz.go.gov.br/nfe/services/NFeRecepcaoEvento4",
    ),
    (
        SefazService::Authorization,
        "https://nfe.sefaz.go.gov.br/nfe/services/NFeAutorizacao4",
    ),
    (
        SefazService::AuthorizationReturn,
        "https://nfe.sefaz.go.gov.br/nfe/services/NFeRetAutorizacao4",
    ),
];

const GO_NFE_HOMOLOG_SERVICES: &[(SefazService, &str)] = &[
    (
        SefazService::Inutilization,
        "https://homolog.sefaz.go.gov.br/nfe/services/NFeInutilizacao4",
    ),
    (
        SefazService::ProtocolQuery,
        "https://homolog.sefaz.go.gov.br/nfe/services/NFeConsultaProtocolo4",
    ),
    (
        SefazService::ServiceStatus,
        "https://homolog.sefaz.go.gov.br/nfe/services/NFeStatusServico4",
    ),
    (
        SefazService::RegistrationQuery,
        "https://homolog.sefaz.go.gov.br/nfe/services/CadConsultaCadastro4",
    ),
    (
        SefazService::EventReception,
        "https://homolog.sefaz.go.gov.br/nfe/services/NFeRecepcaoEvento4",
    ),
    (
        SefazService::Authorization,
        "https://homolog.sefaz.go.gov.br/nfe/services/NFeAutorizacao4",
    ),
    (
        SefazService::AuthorizationReturn,
        "https://homolog.sefaz.go.gov.br/nfe/services/NFeRetAutorizacao4",
    ),
];

const MG_NFE_PROD_SERVICES: &[(SefazService, &str)] = &[
    (
        SefazService::Inutilization,
        "https://nfe.fazenda.mg.gov.br/nfe2/services/NFeInutilizacao4",
    ),
    (
        SefazService::ProtocolQuery,
        "https://nfe.fazenda.mg.gov.br/nfe2/services/NFeConsultaProtocolo4",
    ),
    (
        SefazService::ServiceStatus,
        "https://nfe.fazenda.mg.gov.br/nfe2/services/NFeStatusServico4",
    ),
    (
        SefazService::RegistrationQuery,
        "https://nfe.fazenda.mg.gov.br/nfe2/services/CadConsultaCadastro4",
    ),
    (
        SefazService::EventReception,
        "https://nfe.fazenda.mg.gov.br/nfe2/services/NFeRecepcaoEvento4",
    ),
    (
        SefazService::Authorization,
        "https://nfe.fazenda.mg.gov.br/nfe2/services/NFeAutorizacao4",
    ),
    (
        SefazService::AuthorizationReturn,
        "https://nfe.fazenda.mg.gov.br/nfe2/services/NFeRetAutorizacao4",
    ),
];

const MG_NFE_HOMOLOG_SERVICES: &[(SefazService, &str)] = &[
    (
        SefazService::Inutilization,
        "https://hnfe.fazenda.mg.gov.br/nfe2/services/NFeInutilizacao4",
    ),
    (
        SefazService::ProtocolQuery,
        "https://hnfe.fazenda.mg.gov.br/nfe2/services/NFeConsultaProtocolo4",
    ),
    (
        SefazService::ServiceStatus,
        "https://hnfe.fazenda.mg.gov.br/nfe2/services/NFeStatusServico4",
    ),
    (
        SefazService::EventReception,
        "https://hnfe.fazenda.mg.gov.br/nfe2/services/NFeRecepcaoEvento4",
    ),
    (
        SefazService::Authorization,
        "https://hnfe.fazenda.mg.gov.br/nfe2/services/NFeAutorizacao4",
    ),
    (
        SefazService::AuthorizationReturn,
        "https://hnfe.fazenda.mg.gov.br/nfe2/services/NFeRetAutorizacao4",
    ),
];

const MS_NFE_PROD_SERVICES: &[(SefazService, &str)] = &[
    (
        SefazService::Inutilization,
        "https://nfe.sefaz.ms.gov.br/ws/NFeInutilizacao4",
    ),
    (
        SefazService::ProtocolQuery,
        "https://nfe.sefaz.ms.gov.br/ws/NFeConsultaProtocolo4",
    ),
    (
        SefazService::ServiceStatus,
        "https://nfe.sefaz.ms.gov.br/ws/NFeStatusServico4",
    ),
    (
        SefazService::RegistrationQuery,
        "https://nfe.sefaz.ms.gov.br/ws/CadConsultaCadastro4",
    ),
    (
        SefazService::EventReception,
        "https://nfe.sefaz.ms.gov.br/ws/NFeRecepcaoEvento4",
    ),
    (
        SefazService::Authorization,
        "https://nfe.sefaz.ms.gov.br/ws/NFeAutorizacao4",
    ),
    (
        SefazService::AuthorizationReturn,
        "https://nfe.sefaz.ms.gov.br/ws/NFeRetAutorizacao4",
    ),
];

const MS_NFE_HOMOLOG_SERVICES: &[(SefazService, &str)] = &[
    (
        SefazService::Inutilization,
        "https://hom.nfe.sefaz.ms.gov.br/ws/NFeInutilizacao4",
    ),
    (
        SefazService::ProtocolQuery,
        "https://hom.nfe.sefaz.ms.gov.br/ws/NFeConsultaProtocolo4",
    ),
    (
        SefazService::ServiceStatus,
        "https://hom.nfe.sefaz.ms.gov.br/ws/NFeStatusServico4",
    ),
    (
        SefazService::RegistrationQuery,
        "https://hom.nfe.sefaz.ms.gov.br/ws/CadConsultaCadastro4",
    ),
    (
        SefazService::EventReception,
        "https://hom.nfe.sefaz.ms.gov.br/ws/NFeRecepcaoEvento4",
    ),
    (
        SefazService::Authorization,
        "https://hom.nfe.sefaz.ms.gov.br/ws/NFeAutorizacao4",
    ),
    (
        SefazService::AuthorizationReturn,
        "https://hom.nfe.sefaz.ms.gov.br/ws/NFeRetAutorizacao4",
    ),
];

const MT_NFE_PROD_SERVICES: &[(SefazService, &str)] = &[
    (
        SefazService::Inutilization,
        "https://nfe.sefaz.mt.gov.br/nfews/v2/services/NfeInutilizacao4",
    ),
    (
        SefazService::ProtocolQuery,
        "https://nfe.sefaz.mt.gov.br/nfews/v2/services/NfeConsulta4",
    ),
    (
        SefazService::ServiceStatus,
        "https://nfe.sefaz.mt.gov.br/nfews/v2/services/NfeStatusServico4",
    ),
    (
        SefazService::RegistrationQuery,
        "https://nfe.sefaz.mt.gov.br/nfews/v2/services/CadConsultaCadastro4",
    ),
    (
        SefazService::EventReception,
        "https://nfe.sefaz.mt.gov.br/nfews/v2/services/RecepcaoEvento4",
    ),
    (
        SefazService::Authorization,
        "https://nfe.sefaz.mt.gov.br/nfews/v2/services/NfeAutorizacao4",
    ),
    (
        SefazService::AuthorizationReturn,
        "https://nfe.sefaz.mt.gov.br/nfews/v2/services/NfeRetAutorizacao4",
    ),
];

const MT_NFE_HOMOLOG_SERVICES: &[(SefazService, &str)] = &[
    (
        SefazService::Inutilization,
        "https://homologacao.sefaz.mt.gov.br/nfews/v2/services/NfeInutilizacao4",
    ),
    (
        SefazService::ProtocolQuery,
        "https://homologacao.sefaz.mt.gov.br/nfews/v2/services/NfeConsulta4",
    ),
    (
        SefazService::ServiceStatus,
        "https://homologacao.sefaz.mt.gov.br/nfews/v2/services/NfeStatusServico4",
    ),
    (
        SefazService::RegistrationQuery,
        "https://homologacao.sefaz.mt.gov.br/nfews/v2/services/CadConsultaCadastro4",
    ),
    (
        SefazService::EventReception,
        "https://homologacao.sefaz.mt.gov.br/nfews/v2/services/RecepcaoEvento4",
    ),
    (
        SefazService::Authorization,
        "https://homologacao.sefaz.mt.gov.br/nfews/v2/services/NfeAutorizacao4",
    ),
    (
        SefazService::AuthorizationReturn,
        "https://homologacao.sefaz.mt.gov.br/nfews/v2/services/NfeRetAutorizacao4",
    ),
];

const PE_NFE_PROD_SERVICES: &[(SefazService, &str)] = &[
    (
        SefazService::Inutilization,
        "https://nfe.sefaz.pe.gov.br/nfe-service/services/NFeInutilizacao4",
    ),
    (
        SefazService::ProtocolQuery,
        "https://nfe.sefaz.pe.gov.br/nfe-service/services/NFeConsultaProtocolo4",
    ),
    (
        SefazService::ServiceStatus,
        "https://nfe.sefaz.pe.gov.br/nfe-service/services/NFeStatusServico4",
    ),
    (
        SefazService::RegistrationQuery,
        "https://nfe.sefaz.pe.gov.br/nfe-service/services/CadConsultaCadastro4",
    ),
    (
        SefazService::EventReception,
        "https://nfe.sefaz.pe.gov.br/nfe-service/services/NFeRecepcaoEvento4",
    ),
    (
        SefazService::Authorization,
        "https://nfe.sefaz.pe.gov.br/nfe-service/services/NFeAutorizacao4",
    ),
    (
        SefazService::AuthorizationReturn,
        "https://nfe.sefaz.pe.gov.br/nfe-service/services/NFeRetAutorizacao4",
    ),
];

const PE_NFE_HOMOLOG_SERVICES: &[(SefazService, &str)] = &[
    (
        SefazService::Inutilization,
        "https://nfehomolog.sefaz.pe.gov.br/nfe-service/services/NFeInutilizacao4",
    ),
    (
        SefazService::ProtocolQuery,
        "https://nfehomolog.sefaz.pe.gov.br/nfe-service/services/NFeConsultaProtocolo4",
    ),
    (
        SefazService::ServiceStatus,
        "https://nfehomolog.sefaz.pe.gov.br/nfe-service/services/NFeStatusServico4",
    ),
    (
        SefazService::RegistrationQuery,
        "https://nfehomolog.sefaz.pe.gov.br/nfe-service/services/CadConsultaCadastro4",
    ),
    (
        SefazService::EventReception,
        "https://nfehomolog.sefaz.pe.gov.br/nfe-service/services/NFeRecepcaoEvento4",
    ),
    (
        SefazService::Authorization,
        "https://nfehomolog.sefaz.pe.gov.br/nfe-service/services/NFeAutorizacao4",
    ),
    (
        SefazService::AuthorizationReturn,
        "https://nfehomolog.sefaz.pe.gov.br/nfe-service/services/NFeRetAutorizacao4",
    ),
];

const PR_NFE_PROD_SERVICES: &[(SefazService, &str)] = &[
    (
        SefazService::Inutilization,
        "https://nfe.sefa.pr.gov.br/nfe/NFeInutilizacao4",
    ),
    (
        SefazService::ProtocolQuery,
        "https://nfe.sefa.pr.gov.br/nfe/NFeConsultaProtocolo4",
    ),
    (
        SefazService::ServiceStatus,
        "https://nfe.sefa.pr.gov.br/nfe/NFeStatusServico4",
    ),
    (
        SefazService::RegistrationQuery,
        "https://nfe.sefa.pr.gov.br/nfe/CadConsultaCadastro4",
    ),
    (
        SefazService::EventReception,
        "https://nfe.sefa.pr.gov.br/nfe/NFeRecepcaoEvento4",
    ),
    (
        SefazService::Authorization,
        "https://nfe.sefa.pr.gov.br/nfe/NFeAutorizacao4",
    ),
    (
        SefazService::AuthorizationReturn,
        "https://nfe.sefa.pr.gov.br/nfe/NFeRetAutorizacao4",
    ),
];

const PR_NFE_HOMOLOG_SERVICES: &[(SefazService, &str)] = &[
    (
        SefazService::Inutilization,
        "https://homologacao.nfe.sefa.pr.gov.br/nfe/NFeInutilizacao4",
    ),
    (
        SefazService::ProtocolQuery,
        "https://homologacao.nfe.sefa.pr.gov.br/nfe/NFeConsultaProtocolo4",
    ),
    (
        SefazService::ServiceStatus,
        "https://homologacao.nfe.sefa.pr.gov.br/nfe/NFeStatusServico4",
    ),
    (
        SefazService::RegistrationQuery,
        "https://homologacao.nfe.sefa.pr.gov.br/nfe/CadConsultaCadastro4",
    ),
    (
        SefazService::EventReception,
        "https://homologacao.nfe.sefa.pr.gov.br/nfe/NFeRecepcaoEvento4",
    ),
    (
        SefazService::Authorization,
        "https://homologacao.nfe.sefa.pr.gov.br/nfe/NFeAutorizacao4",
    ),
    (
        SefazService::AuthorizationReturn,
        "https://homologacao.nfe.sefa.pr.gov.br/nfe/NFeRetAutorizacao4",
    ),
];

const RS_NFE_PROD_SERVICES: &[(SefazService, &str)] = &[
    (
        SefazService::Inutilization,
        "https://nfe.sefazrs.rs.gov.br/ws/nfeinutilizacao/nfeinutilizacao4.asmx",
    ),
    (
        SefazService::ProtocolQuery,
        "https://nfe.sefazrs.rs.gov.br/ws/NfeConsulta/NfeConsulta4.asmx",
    ),
    (
        SefazService::ServiceStatus,
        "https://nfe.sefazrs.rs.gov.br/ws/NfeStatusServico/NfeStatusServico4.asmx",
    ),
    (
        SefazService::RegistrationQuery,
        "https://cad.svrs.rs.gov.br/ws/cadconsultacadastro/cadconsultacadastro4.asmx",
    ),
    (
        SefazService::EventReception,
        "https://nfe.sefazrs.rs.gov.br/ws/recepcaoevento/recepcaoevento4.asmx",
    ),
    (
        SefazService::Authorization,
        "https://nfe.sefazrs.rs.gov.br/ws/NfeAutorizacao/NFeAutorizacao4.asmx",
    ),
    (
        SefazService::AuthorizationReturn,
        "https://nfe.sefazrs.rs.gov.br/ws/NfeRetAutorizacao/NFeRetAutorizacao4.asmx",
    ),
];

const RS_NFE_HOMOLOG_SERVICES: &[(SefazService, &str)] = &[
    (
        SefazService::Inutilization,
        "https://nfe-homologacao.sefazrs.rs.gov.br/ws/nfeinutilizacao/nfeinutilizacao4.asmx",
    ),
    (
        SefazService::ProtocolQuery,
        "https://nfe-homologacao.sefazrs.rs.gov.br/ws/NfeConsulta/NfeConsulta4.asmx",
    ),
    (
        SefazService::ServiceStatus,
        "https://nfe-homologacao.sefazrs.rs.gov.br/ws/NfeStatusServico/NfeStatusServico4.asmx",
    ),
    (
        SefazService::EventReception,
        "https://nfe-homologacao.sefazrs.rs.gov.br/ws/recepcaoevento/recepcaoevento4.asmx",
    ),
    (
        SefazService::Authorization,
        "https://nfe-homologacao.sefazrs.rs.gov.br/ws/NfeAutorizacao/NFeAutorizacao4.asmx",
    ),
    (
        SefazService::AuthorizationReturn,
        "https://nfe-homologacao.sefazrs.rs.gov.br/ws/NfeRetAutorizacao/NFeRetAutorizacao4.asmx",
    ),
];

const SP_NFE_PROD_SERVICES: &[(SefazService, &str)] = &[
    (
        SefazService::Inutilization,
        "https://nfe.fazenda.sp.gov.br/ws/nfeinutilizacao4.asmx",
    ),
    (
        SefazService::ProtocolQuery,
        "https://nfe.fazenda.sp.gov.br/ws/nfeconsultaprotocolo4.asmx",
    ),
    (
        SefazService::ServiceStatus,
        "https://nfe.fazenda.sp.gov.br/ws/nfestatusservico4.asmx",
    ),
    (
        SefazService::RegistrationQuery,
        "https://nfe.fazenda.sp.gov.br/ws/cadconsultacadastro4.asmx",
    ),
    (
        SefazService::EventReception,
        "https://nfe.fazenda.sp.gov.br/ws/nferecepcaoevento4.asmx",
    ),
    (
        SefazService::Authorization,
        "https://nfe.fazenda.sp.gov.br/ws/nfeautorizacao4.asmx",
    ),
    (
        SefazService::AuthorizationReturn,
        "https://nfe.fazenda.sp.gov.br/ws/nferetautorizacao4.asmx",
    ),
];

const SP_NFE_HOMOLOG_SERVICES: &[(SefazService, &str)] = &[
    (
        SefazService::Inutilization,
        "https://homologacao.nfe.fazenda.sp.gov.br/ws/nfeinutilizacao4.asmx",
    ),
    (
        SefazService::ProtocolQuery,
        "https://homologacao.nfe.fazenda.sp.gov.br/ws/nfeconsultaprotocolo4.asmx",
    ),
    (
        SefazService::ServiceStatus,
        "https://homologacao.nfe.fazenda.sp.gov.br/ws/nfestatusservico4.asmx",
    ),
    (
        SefazService::RegistrationQuery,
        "https://homologacao.nfe.fazenda.sp.gov.br/ws/cadconsultacadastro4.asmx",
    ),
    (
        SefazService::EventReception,
        "https://homologacao.nfe.fazenda.sp.gov.br/ws/nferecepcaoevento4.asmx",
    ),
    (
        SefazService::Authorization,
        "https://homologacao.nfe.fazenda.sp.gov.br/ws/nfeautorizacao4.asmx",
    ),
    (
        SefazService::AuthorizationReturn,
        "https://homologacao.nfe.fazenda.sp.gov.br/ws/nferetautorizacao4.asmx",
    ),
];

const SVAN_SVC_AN_PROD_SERVICES: &[(SefazService, &str)] = &[
    (
        SefazService::Inutilization,
        "https://www.sefazvirtual.fazenda.gov.br/NFeInutilizacao4/NFeInutilizacao4.asmx",
    ),
    (
        SefazService::ProtocolQuery,
        "https://www.sefazvirtual.fazenda.gov.br/NFeConsultaProtocolo4/NFeConsultaProtocolo4.asmx",
    ),
    (
        SefazService::ServiceStatus,
        "https://www.sefazvirtual.fazenda.gov.br/NFeStatusServico4/NFeStatusServico4.asmx",
    ),
    (
        SefazService::EventReception,
        "https://www.sefazvirtual.fazenda.gov.br/NFeRecepcaoEvento4/NFeRecepcaoEvento4.asmx",
    ),
    (
        SefazService::Authorization,
        "https://www.sefazvirtual.fazenda.gov.br/NFeAutorizacao4/NFeAutorizacao4.asmx",
    ),
    (
        SefazService::AuthorizationReturn,
        "https://www.sefazvirtual.fazenda.gov.br/NFeRetAutorizacao4/NFeRetAutorizacao4.asmx",
    ),
];

const SVRS_NFE_PROD_SERVICES: &[(SefazService, &str)] = &[
    (
        SefazService::Inutilization,
        "https://nfe.svrs.rs.gov.br/ws/nfeinutilizacao/nfeinutilizacao4.asmx",
    ),
    (
        SefazService::ProtocolQuery,
        "https://nfe.svrs.rs.gov.br/ws/NfeConsulta/NfeConsulta4.asmx",
    ),
    (
        SefazService::ServiceStatus,
        "https://nfe.svrs.rs.gov.br/ws/NfeStatusServico/NfeStatusServico4.asmx",
    ),
    (
        SefazService::RegistrationQuery,
        "https://cad.svrs.rs.gov.br/ws/cadconsultacadastro/cadconsultacadastro4.asmx",
    ),
    (
        SefazService::EventReception,
        "https://nfe.svrs.rs.gov.br/ws/recepcaoevento/recepcaoevento4.asmx",
    ),
    (
        SefazService::Authorization,
        "https://nfe.svrs.rs.gov.br/ws/NfeAutorizacao/NFeAutorizacao4.asmx",
    ),
    (
        SefazService::AuthorizationReturn,
        "https://nfe.svrs.rs.gov.br/ws/NfeRetAutorizacao/NFeRetAutorizacao4.asmx",
    ),
];

const SVRS_NFE_HOMOLOG_SERVICES: &[(SefazService, &str)] = &[
    (
        SefazService::Inutilization,
        "https://nfe-homologacao.svrs.rs.gov.br/ws/nfeinutilizacao/nfeinutilizacao4.asmx",
    ),
    (
        SefazService::ProtocolQuery,
        "https://nfe-homologacao.svrs.rs.gov.br/ws/NfeConsulta/NfeConsulta4.asmx",
    ),
    (
        SefazService::ServiceStatus,
        "https://nfe-homologacao.svrs.rs.gov.br/ws/NfeStatusServico/NfeStatusServico4.asmx",
    ),
    (
        SefazService::EventReception,
        "https://nfe-homologacao.svrs.rs.gov.br/ws/recepcaoevento/recepcaoevento4.asmx",
    ),
    (
        SefazService::Authorization,
        "https://nfe-homologacao.svrs.rs.gov.br/ws/NfeAutorizacao/NFeAutorizacao4.asmx",
    ),
    (
        SefazService::AuthorizationReturn,
        "https://nfe-homologacao.svrs.rs.gov.br/ws/NfeRetAutorizacao/NFeRetAutorizacao4.asmx",
    ),
];

const SVC_RS_PROD_SERVICES: &[(SefazService, &str)] = &[
    (
        SefazService::ProtocolQuery,
        "https://nfe.svrs.rs.gov.br/ws/NfeConsulta/NfeConsulta4.asmx",
    ),
    (
        SefazService::ServiceStatus,
        "https://nfe.svrs.rs.gov.br/ws/NfeStatusServico/NfeStatusServico4.asmx",
    ),
    (
        SefazService::EventReception,
        "https://nfe.svrs.rs.gov.br/ws/recepcaoevento/recepcaoevento4.asmx",
    ),
    (
        SefazService::Authorization,
        "https://nfe.svrs.rs.gov.br/ws/NfeAutorizacao/NFeAutorizacao4.asmx",
    ),
    (
        SefazService::AuthorizationReturn,
        "https://nfe.svrs.rs.gov.br/ws/NfeRetAutorizacao/NFeRetAutorizacao4.asmx",
    ),
];

const AM_NFCE_PROD_SERVICES: &[(SefazService, &str)] = &[
    (
        SefazService::Authorization,
        "https://nfce.sefaz.am.gov.br/nfce-services/services/NfeAutorizacao4",
    ),
    (
        SefazService::AuthorizationReturn,
        "https://nfce.sefaz.am.gov.br/nfce-services/services/NfeRetAutorizacao4",
    ),
    (
        SefazService::Inutilization,
        "https://nfce.sefaz.am.gov.br/nfce-services/services/NfeInutilizacao4",
    ),
    (
        SefazService::ProtocolQuery,
        "https://nfce.sefaz.am.gov.br/nfce-services/services/NfeConsulta4",
    ),
    (
        SefazService::ServiceStatus,
        "https://nfce.sefaz.am.gov.br/nfce-services/services/NfeStatusServico4",
    ),
    (
        SefazService::EventReception,
        "https://nfce.sefaz.am.gov.br/nfce-services/services/RecepcaoEvento4",
    ),
];

const AM_NFCE_HOMOLOG_SERVICES: &[(SefazService, &str)] = &[
    (
        SefazService::Authorization,
        "https://homnfce.sefaz.am.gov.br/nfce-services/services/NfeAutorizacao4",
    ),
    (
        SefazService::AuthorizationReturn,
        "https://homnfce.sefaz.am.gov.br/nfce-services/services/NfeRetAutorizacao4",
    ),
    (
        SefazService::Inutilization,
        "https://homnfce.sefaz.am.gov.br/nfce-services/services/NfeInutilizacao4",
    ),
    (
        SefazService::ProtocolQuery,
        "https://homnfce.sefaz.am.gov.br/nfce-services/services/NfeConsulta4",
    ),
    (
        SefazService::ServiceStatus,
        "https://homnfce.sefaz.am.gov.br/nfce-services/services/NfeStatusServico4",
    ),
    (
        SefazService::EventReception,
        "https://homnfce.sefaz.am.gov.br/nfce-services/services/RecepcaoEvento4",
    ),
];

const MS_NFCE_PROD_SERVICES: &[(SefazService, &str)] = &[
    (
        SefazService::Authorization,
        "https://nfce.sefaz.ms.gov.br/ws/NFeAutorizacao4",
    ),
    (
        SefazService::AuthorizationReturn,
        "https://nfce.sefaz.ms.gov.br/ws/NFeRetAutorizacao4",
    ),
    (
        SefazService::Inutilization,
        "https://nfce.sefaz.ms.gov.br/ws/NFeInutilizacao4",
    ),
    (
        SefazService::ProtocolQuery,
        "https://nfce.sefaz.ms.gov.br/ws/NFeConsultaProtocolo4",
    ),
    (
        SefazService::ServiceStatus,
        "https://nfce.sefaz.ms.gov.br/ws/NFeStatusServico4",
    ),
    (
        SefazService::RegistrationQuery,
        "https://nfe.sefaz.ms.gov.br/ws/CadConsultaCadastro4",
    ),
    (
        SefazService::EventReception,
        "https://nfce.sefaz.ms.gov.br/ws/NFeRecepcaoEvento4",
    ),
];

const MS_NFCE_HOMOLOG_SERVICES: &[(SefazService, &str)] = &[
    (
        SefazService::Authorization,
        "https://hom.nfce.sefaz.ms.gov.br/ws/NFeAutorizacao4",
    ),
    (
        SefazService::AuthorizationReturn,
        "https://hom.nfce.sefaz.ms.gov.br/ws/NFeRetAutorizacao4",
    ),
    (
        SefazService::Inutilization,
        "https://hom.nfce.sefaz.ms.gov.br/ws/NFeInutilizacao4",
    ),
    (
        SefazService::ProtocolQuery,
        "https://hom.nfce.sefaz.ms.gov.br/ws/NFeConsultaProtocolo4",
    ),
    (
        SefazService::ServiceStatus,
        "https://hom.nfce.sefaz.ms.gov.br/ws/NFeStatusServico4",
    ),
    (
        SefazService::RegistrationQuery,
        "https://hom.nfe.sefaz.ms.gov.br/ws/CadConsultaCadastro4",
    ),
    (
        SefazService::EventReception,
        "https://hom.nfce.sefaz.ms.gov.br/ws/NFeRecepcaoEvento4",
    ),
];

const MT_NFCE_PROD_SERVICES: &[(SefazService, &str)] = &[
    (
        SefazService::Authorization,
        "https://nfce.sefaz.mt.gov.br/nfcews/services/NfeAutorizacao4",
    ),
    (
        SefazService::AuthorizationReturn,
        "https://nfce.sefaz.mt.gov.br/nfcews/services/NfeRetAutorizacao4",
    ),
    (
        SefazService::Inutilization,
        "https://nfce.sefaz.mt.gov.br/nfcews/services/NfeInutilizacao4",
    ),
    (
        SefazService::ProtocolQuery,
        "https://nfce.sefaz.mt.gov.br/nfcews/services/NfeConsulta4",
    ),
    (
        SefazService::ServiceStatus,
        "https://nfce.sefaz.mt.gov.br/nfcews/services/NfeStatusServico4",
    ),
    (
        SefazService::EventReception,
        "https://nfce.sefaz.mt.gov.br/nfcews/services/RecepcaoEvento4",
    ),
];

const MT_NFCE_HOMOLOG_SERVICES: &[(SefazService, &str)] = &[
    (
        SefazService::Authorization,
        "https://homologacao.sefaz.mt.gov.br/nfcews/services/NfeAutorizacao4",
    ),
    (
        SefazService::AuthorizationReturn,
        "https://homologacao.sefaz.mt.gov.br/nfcews/services/NfeRetAutorizacao4",
    ),
    (
        SefazService::Inutilization,
        "https://homologacao.sefaz.mt.gov.br/nfcews/services/NfeInutilizacao4",
    ),
    (
        SefazService::ProtocolQuery,
        "https://homologacao.sefaz.mt.gov.br/nfcews/services/NfeConsulta4",
    ),
    (
        SefazService::ServiceStatus,
        "https://homologacao.sefaz.mt.gov.br/nfcews/services/NfeStatusServico4",
    ),
    (
        SefazService::EventReception,
        "https://homologacao.sefaz.mt.gov.br/nfcews/services/RecepcaoEvento4",
    ),
];

const PR_NFCE_PROD_SERVICES: &[(SefazService, &str)] = &[
    (
        SefazService::Authorization,
        "https://nfce.sefa.pr.gov.br/nfce/NFeAutorizacao4",
    ),
    (
        SefazService::AuthorizationReturn,
        "https://nfce.sefa.pr.gov.br/nfce/NFeRetAutorizacao4",
    ),
    (
        SefazService::Inutilization,
        "https://nfce.sefa.pr.gov.br/nfce/NFeInutilizacao4",
    ),
    (
        SefazService::ProtocolQuery,
        "https://nfce.sefa.pr.gov.br/nfce/NFeConsultaProtocolo4",
    ),
    (
        SefazService::ServiceStatus,
        "https://nfce.sefa.pr.gov.br/nfce/NFeStatusServico4",
    ),
    (
        SefazService::RegistrationQuery,
        "https://nfce.sefa.pr.gov.br/nfce/CadConsultaCadastro4",
    ),
    (
        SefazService::EventReception,
        "https://nfce.sefa.pr.gov.br/nfce/NFeRecepcaoEvento4",
    ),
];

const PR_NFCE_HOMOLOG_SERVICES: &[(SefazService, &str)] = &[
    (
        SefazService::Authorization,
        "https://homologacao.nfce.sefa.pr.gov.br/nfce/NFeAutorizacao4",
    ),
    (
        SefazService::AuthorizationReturn,
        "https://homologacao.nfce.sefa.pr.gov.br/nfce/NFeRetAutorizacao4",
    ),
    (
        SefazService::Inutilization,
        "https://homologacao.nfce.sefa.pr.gov.br/nfce/NFeInutilizacao4",
    ),
    (
        SefazService::ProtocolQuery,
        "https://homologacao.nfce.sefa.pr.gov.br/nfce/NFeConsultaProtocolo4",
    ),
    (
        SefazService::ServiceStatus,
        "https://homologacao.nfce.sefa.pr.gov.br/nfce/NFeStatusServico4",
    ),
    (
        SefazService::RegistrationQuery,
        "https://homologacao.nfce.sefa.pr.gov.br/nfce/CadConsultaCadastro4",
    ),
    (
        SefazService::EventReception,
        "https://homologacao.nfce.sefa.pr.gov.br/nfce/NFeRecepcaoEvento4",
    ),
];

const RS_NFCE_PROD_SERVICES: &[(SefazService, &str)] = &[
    (
        SefazService::Authorization,
        "https://nfce.sefazrs.rs.gov.br/ws/NfeAutorizacao/NFeAutorizacao4.asmx",
    ),
    (
        SefazService::AuthorizationReturn,
        "https://nfce.sefazrs.rs.gov.br/ws/NfeRetAutorizacao/NFeRetAutorizacao4.asmx",
    ),
    (
        SefazService::Inutilization,
        "https://nfce.sefazrs.rs.gov.br/ws/nfeinutilizacao/nfeinutilizacao4.asmx",
    ),
    (
        SefazService::ProtocolQuery,
        "https://nfce.sefazrs.rs.gov.br/ws/NfeConsulta/NfeConsulta4.asmx",
    ),
    (
        SefazService::ServiceStatus,
        "https://nfce.sefazrs.rs.gov.br/ws/NfeStatusServico/NfeStatusServico4.asmx",
    ),
    (
        SefazService::EventReception,
        "https://nfce.sefazrs.rs.gov.br/ws/recepcaoevento/recepcaoevento4.asmx",
    ),
];

const RS_NFCE_HOMOLOG_SERVICES: &[(SefazService, &str)] = &[
    (
        SefazService::Authorization,
        "https://nfce-homologacao.sefazrs.rs.gov.br/ws/NfeAutorizacao/NFeAutorizacao4.asmx",
    ),
    (
        SefazService::AuthorizationReturn,
        "https://nfce-homologacao.sefazrs.rs.gov.br/ws/NfeRetAutorizacao/NFeRetAutorizacao4.asmx",
    ),
    (
        SefazService::Inutilization,
        "https://nfce-homologacao.sefazrs.rs.gov.br/ws/nfeinutilizacao/nfeinutilizacao4.asmx",
    ),
    (
        SefazService::ProtocolQuery,
        "https://nfce-homologacao.sefazrs.rs.gov.br/ws/NfeConsulta/NfeConsulta4.asmx",
    ),
    (
        SefazService::ServiceStatus,
        "https://nfce-homologacao.sefazrs.rs.gov.br/ws/NfeStatusServico/NfeStatusServico4.asmx",
    ),
    (
        SefazService::EventReception,
        "https://nfce-homologacao.sefazrs.rs.gov.br/ws/recepcaoevento/recepcaoevento4.asmx",
    ),
];

const SP_NFCE_PROD_SERVICES: &[(SefazService, &str)] = &[
    (
        SefazService::Authorization,
        "https://nfce.fazenda.sp.gov.br/ws/NFeAutorizacao4.asmx",
    ),
    (
        SefazService::AuthorizationReturn,
        "https://nfce.fazenda.sp.gov.br/ws/NFeRetAutorizacao4.asmx",
    ),
    (
        SefazService::Inutilization,
        "https://nfce.fazenda.sp.gov.br/ws/NFeInutilizacao4.asmx",
    ),
    (
        SefazService::ProtocolQuery,
        "https://nfce.fazenda.sp.gov.br/ws/NFeConsultaProtocolo4.asmx",
    ),
    (
        SefazService::ServiceStatus,
        "https://nfce.fazenda.sp.gov.br/ws/NFeStatusServico4.asmx",
    ),
    (
        SefazService::EventReception,
        "https://nfce.fazenda.sp.gov.br/ws/NFeRecepcaoEvento4.asmx",
    ),
];

const SP_NFCE_HOMOLOG_SERVICES: &[(SefazService, &str)] = &[
    (
        SefazService::Authorization,
        "https://homologacao.nfce.fazenda.sp.gov.br/ws/NFeAutorizacao4.asmx",
    ),
    (
        SefazService::AuthorizationReturn,
        "https://homologacao.nfce.fazenda.sp.gov.br/ws/NFeRetAutorizacao4.asmx",
    ),
    (
        SefazService::Inutilization,
        "https://homologacao.nfce.fazenda.sp.gov.br/ws/NFeInutilizacao4.asmx",
    ),
    (
        SefazService::ProtocolQuery,
        "https://homologacao.nfce.fazenda.sp.gov.br/ws/NFeConsultaProtocolo4.asmx",
    ),
    (
        SefazService::ServiceStatus,
        "https://homologacao.nfce.fazenda.sp.gov.br/ws/NFeStatusServico4.asmx",
    ),
    (
        SefazService::EventReception,
        "https://homologacao.nfce.fazenda.sp.gov.br/ws/NFeRecepcaoEvento4.asmx",
    ),
];

const SVRS_NFCE_PROD_SERVICES: &[(SefazService, &str)] = &[
    (
        SefazService::Authorization,
        "https://nfce.svrs.rs.gov.br/ws/NfeAutorizacao/NFeAutorizacao4.asmx",
    ),
    (
        SefazService::AuthorizationReturn,
        "https://nfce.svrs.rs.gov.br/ws/NfeRetAutorizacao/NFeRetAutorizacao4.asmx",
    ),
    (
        SefazService::Inutilization,
        "https://nfce.svrs.rs.gov.br/ws/nfeinutilizacao/nfeinutilizacao4.asmx",
    ),
    (
        SefazService::ProtocolQuery,
        "https://nfce.svrs.rs.gov.br/ws/NfeConsulta/NfeConsulta4.asmx",
    ),
    (
        SefazService::ServiceStatus,
        "https://nfce.svrs.rs.gov.br/ws/NfeStatusServico/NfeStatusServico4.asmx",
    ),
    (
        SefazService::EventReception,
        "https://nfce.svrs.rs.gov.br/ws/recepcaoevento/recepcaoevento4.asmx",
    ),
];

const SVRS_NFCE_HOMOLOG_SERVICES: &[(SefazService, &str)] = &[
    (
        SefazService::Authorization,
        "https://nfce-homologacao.svrs.rs.gov.br/ws/NfeAutorizacao/NFeAutorizacao4.asmx",
    ),
    (
        SefazService::AuthorizationReturn,
        "https://nfce-homologacao.svrs.rs.gov.br/ws/NfeRetAutorizacao/NFeRetAutorizacao4.asmx",
    ),
    (
        SefazService::Inutilization,
        "https://nfce-homologacao.svrs.rs.gov.br/ws/nfeinutilizacao/nfeinutilizacao4.asmx",
    ),
    (
        SefazService::ProtocolQuery,
        "https://nfce-homologacao.svrs.rs.gov.br/ws/NfeConsulta/NfeConsulta4.asmx",
    ),
    (
        SefazService::ServiceStatus,
        "https://nfce-homologacao.svrs.rs.gov.br/ws/NfeStatusServico/NfeStatusServico4.asmx",
    ),
    (
        SefazService::EventReception,
        "https://nfce-homologacao.svrs.rs.gov.br/ws/recepcaoevento/recepcaoevento4.asmx",
    ),
];

#[cfg(test)]
mod tests {
    use super::*;

    const ALL_UFS: &[&str] = &[
        "AC", "AL", "AM", "AP", "BA", "CE", "DF", "ES", "GO", "MA", "MG", "MS", "MT", "PA", "PB",
        "PE", "PI", "PR", "RJ", "RN", "RO", "RR", "RS", "SC", "SE", "SP", "TO",
    ];

    #[test]
    fn resolves_nfe_production_entries_for_all_27_ufs_and_validates_endpoints() {
        assert_eq!(SefazEndpointCatalog::version(), "2026-12-02");

        let core_services = [
            SefazService::Authorization,
            SefazService::AuthorizationReturn,
            SefazService::ProtocolQuery,
            SefazService::ServiceStatus,
            SefazService::EventReception,
            SefazService::Inutilization,
        ];

        for uf in ALL_UFS {
            for service in core_services {
                let entry = SefazEndpointCatalog::resolve_uf(
                    uf,
                    NfeFiscalModel::Nfe,
                    service,
                    SefazEnvironment::Production,
                    SefazRoutingMode::Normal,
                )
                .unwrap_or_else(|err| panic!("failed uf={uf} service={service:?}: {err}"));
                assert_eq!(entry.catalog_version, "2026-12-02");
                assert_eq!(entry.service_version, "4.00");
                let endpoint = entry.to_endpoint().unwrap();
                assert_eq!(endpoint.environment(), SefazEnvironment::Production);
            }
        }

        let sp_auth = SefazEndpointCatalog::resolve_uf(
            "sp",
            NfeFiscalModel::Nfe,
            SefazService::Authorization,
            SefazEnvironment::Production,
            SefazRoutingMode::Normal,
        )
        .unwrap();
        assert_eq!(sp_auth.authorizer, SefazAuthorizer::Sp);
        assert_eq!(
            sp_auth.url,
            "https://nfe.fazenda.sp.gov.br/ws/nfeautorizacao4.asmx"
        );

        let ma_auth = SefazEndpointCatalog::resolve_uf(
            "MA",
            NfeFiscalModel::Nfe,
            SefazService::Authorization,
            SefazEnvironment::Production,
            SefazRoutingMode::Normal,
        )
        .unwrap();
        assert_eq!(ma_auth.authorizer, SefazAuthorizer::Svan);
        assert_eq!(
            ma_auth.url,
            "https://www.sefazvirtual.fazenda.gov.br/NFeAutorizacao4/NFeAutorizacao4.asmx"
        );
    }

    #[test]
    fn enforces_svrs_registration_query_whitelist_and_national_dist_dfe_separation() {
        for uf in SVRS_REGISTRATION_UFS {
            let entry = SefazEndpointCatalog::resolve_uf(
                uf,
                NfeFiscalModel::Nfe,
                SefazService::RegistrationQuery,
                SefazEnvironment::Production,
                SefazRoutingMode::Normal,
            )
            .unwrap();
            assert_eq!(entry.authorizer, SefazAuthorizer::Svrs);
            assert_eq!(
                entry.url,
                "https://cad.svrs.rs.gov.br/ws/cadconsultacadastro/cadconsultacadastro4.asmx"
            );
        }

        for uf in ["RJ", "CE", "DF", "MA", "TO"] {
            assert_eq!(
                SefazEndpointCatalog::resolve_uf(
                    uf,
                    NfeFiscalModel::Nfe,
                    SefazService::RegistrationQuery,
                    SefazEnvironment::Production,
                    SefazRoutingMode::Normal,
                ),
                Err(NfeError::UnsupportedSefazEndpoint)
            );
        }

        assert_eq!(
            SefazEndpointCatalog::resolve_uf(
                "SP",
                NfeFiscalModel::Nfe,
                SefazService::DfeDistribution,
                SefazEnvironment::Production,
                SefazRoutingMode::Normal,
            ),
            Err(NfeError::UnsupportedSefazEndpoint)
        );

        let dist = SefazEndpointCatalog::resolve_national(
            SefazService::DfeDistribution,
            SefazEnvironment::Production,
        )
        .unwrap();
        assert_eq!(dist.authorizer, SefazAuthorizer::An);
        assert_eq!(dist.service_version, "1.00");
        assert_eq!(
            dist.url,
            "https://www1.nfe.fazenda.gov.br/NFeDistribuicaoDFe/NFeDistribuicaoDFe.asmx"
        );
        assert!(dist.to_endpoint().is_ok());

        let an_event = SefazEndpointCatalog::resolve_national(
            SefazService::EventReception,
            SefazEnvironment::Production,
        )
        .unwrap();
        assert_eq!(an_event.service_version, "4.00");
        assert_eq!(
            an_event.url,
            "https://www.nfe.fazenda.gov.br/NFeRecepcaoEvento4/NFeRecepcaoEvento4.asmx"
        );

        assert_eq!(
            SefazEndpointCatalog::resolve_national(
                SefazService::DfeDistribution,
                SefazEnvironment::Homologation,
            ),
            Err(NfeError::UnsupportedSefazEndpoint)
        );
    }

    #[test]
    fn resolves_nfe_contingency_and_homologation_and_nfce_without_guessing_gaps() {
        let sp_svc = SefazEndpointCatalog::resolve_uf(
            "SP",
            NfeFiscalModel::Nfe,
            SefazService::Authorization,
            SefazEnvironment::Production,
            SefazRoutingMode::ContingencySvc,
        )
        .unwrap();
        assert_eq!(sp_svc.authorizer, SefazAuthorizer::SvcAn);

        let ba_svc = SefazEndpointCatalog::resolve_uf(
            "BA",
            NfeFiscalModel::Nfe,
            SefazService::Authorization,
            SefazEnvironment::Production,
            SefazRoutingMode::ContingencySvc,
        )
        .unwrap();
        assert_eq!(ba_svc.authorizer, SefazAuthorizer::SvcRs);

        assert_eq!(
            SefazEndpointCatalog::resolve_uf(
                "BA",
                NfeFiscalModel::Nfe,
                SefazService::Inutilization,
                SefazEnvironment::Production,
                SefazRoutingMode::ContingencySvc,
            ),
            Err(NfeError::UnsupportedSefazEndpoint)
        );
        assert_eq!(
            SefazEndpointCatalog::resolve_uf(
                "MA",
                NfeFiscalModel::Nfe,
                SefazService::Authorization,
                SefazEnvironment::Homologation,
                SefazRoutingMode::Normal,
            ),
            Err(NfeError::UnsupportedSefazEndpoint)
        );
        assert_eq!(
            SefazEndpointCatalog::resolve_uf(
                "SP",
                NfeFiscalModel::Nfe,
                SefazService::Authorization,
                SefazEnvironment::Homologation,
                SefazRoutingMode::ContingencySvc,
            ),
            Err(NfeError::UnsupportedSefazEndpoint)
        );

        let sp_nfce_hom = SefazEndpointCatalog::resolve_uf(
            "SP",
            NfeFiscalModel::Nfce,
            SefazService::Authorization,
            SefazEnvironment::Homologation,
            SefazRoutingMode::Normal,
        )
        .unwrap();
        assert_eq!(
            sp_nfce_hom.url,
            "https://homologacao.nfce.fazenda.sp.gov.br/ws/NFeAutorizacao4.asmx"
        );
        assert!(sp_nfce_hom.to_endpoint().is_ok());

        let svrs_nfce_prod = SefazEndpointCatalog::resolve_authorizer(
            SefazAuthorizer::Svrs,
            NfeFiscalModel::Nfce,
            SefazService::Authorization,
            SefazEnvironment::Production,
            SefazRoutingMode::Normal,
        )
        .unwrap();
        assert_eq!(
            svrs_nfce_prod.url,
            "https://nfce.svrs.rs.gov.br/ws/NfeAutorizacao/NFeAutorizacao4.asmx"
        );

        assert_eq!(
            SefazEndpointCatalog::resolve_uf(
                "RJ",
                NfeFiscalModel::Nfce,
                SefazService::Authorization,
                SefazEnvironment::Production,
                SefazRoutingMode::Normal,
            ),
            Err(NfeError::UnsupportedSefazEndpoint)
        );
        assert_eq!(
            SefazEndpointCatalog::resolve_uf(
                "SP",
                NfeFiscalModel::Nfce,
                SefazService::Authorization,
                SefazEnvironment::Production,
                SefazRoutingMode::ContingencySvc,
            ),
            Err(NfeError::UnsupportedSefazEndpoint)
        );
        assert_eq!(
            SefazEndpointCatalog::resolve_uf(
                "XX",
                NfeFiscalModel::Nfe,
                SefazService::ServiceStatus,
                SefazEnvironment::Production,
                SefazRoutingMode::Normal,
            ),
            Err(NfeError::UnsupportedSefazEndpoint)
        );
    }
}
