//! XMLDSig envelopada para a NF-e. RSA-SHA1 é mantido por compatibilidade com
//! o perfil XMLDSig exigido pelos web services NF-e; não reutilize para outros protocolos.

use alloc::{format, string::String, vec::Vec};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use rsa::{
    pkcs1::DecodeRsaPrivateKey,
    pkcs1v15::SigningKey,
    pkcs8::DecodePrivateKey,
    pkcs8::DecodePublicKey,
    signature::{SignatureEncoding, Signer},
    traits::PublicKeyParts,
    PrivateKey, PublicKey,
};
use sha1::{Digest, Sha1};
use sha1_sign::Sha1 as RsaSha1;
use ua_cryptography_xml_c14n::{canonicalize, roxmltree::Document, Algorithm};
use x509_cert::{
    der::{Decode, Encode},
    Certificate,
};

use super::{Nfe, NfeError, NFE_NAMESPACE};

const DSIG_NAMESPACE: &str = "http://www.w3.org/2000/09/xmldsig#";
const C14N_URI: &str = "http://www.w3.org/TR/2001/REC-xml-c14n-20010315";
const RSA_SHA1_URI: &str = "http://www.w3.org/2000/09/xmldsig#rsa-sha1";
const SHA1_URI: &str = "http://www.w3.org/2000/09/xmldsig#sha1";
const ENVELOPED_URI: &str = "http://www.w3.org/2000/09/xmldsig#enveloped-signature";

/// Canonicaliza XML em C14N 1.0 inclusivo, sem comentários.
pub fn canonicalize_xml(xml: &str) -> Result<Vec<u8>, NfeError> {
    let document = Document::parse(xml).map_err(|_| NfeError::XmlCanonicalization)?;
    Ok(canonicalize(
        document.root_element(),
        Algorithm::Inclusive,
        &[],
        None,
    ))
}

fn private_key(pem: &str) -> Result<PrivateKey, NfeError> {
    PrivateKey::from_pkcs8_pem(pem)
        .or_else(|_| PrivateKey::from_pkcs1_pem(pem))
        .map_err(|_| NfeError::InvalidPrivateKey)
}

pub(super) fn sign_nfe(
    nfe: &Nfe,
    private_key_pem: &str,
    certificate_der: &[u8],
) -> Result<String, NfeError> {
    let key = private_key(private_key_pem)?;
    let certificate =
        Certificate::from_der(certificate_der).map_err(|_| NfeError::InvalidCertificate)?;
    let certificate_spki = certificate
        .tbs_certificate
        .subject_public_key_info
        .to_der()
        .map_err(|_| NfeError::InvalidCertificate)?;
    let certificate_key = PublicKey::from_public_key_der(&certificate_spki)
        .map_err(|_| NfeError::InvalidCertificate)?;
    let signing_public_key = PublicKey::from(&key);
    if certificate_key.n() != signing_public_key.n()
        || certificate_key.e() != signing_public_key.e()
    {
        return Err(NfeError::CertificateKeyMismatch);
    }

    let xml = nfe.to_xml()?;
    let marker = "<infNFe ";
    let start = xml.find(marker).ok_or(NfeError::XmlCanonicalization)?;
    let end = xml.find("</infNFe>").ok_or(NfeError::XmlCanonicalization)? + "</infNFe>".len();
    let inf_nfe = &xml[start..end];
    // The default NF-e namespace is declared on <NFe>; canonicalizing this
    // subtree as an independent document must preserve that in-scope binding.
    let inf_nfe = inf_nfe.replacen(
        "<infNFe ",
        &format!("<infNFe xmlns=\"{NFE_NAMESPACE}\" "),
        1,
    );
    let canonical_inf = canonicalize_xml(&inf_nfe)?;
    let digest = STANDARD.encode(Sha1::digest(&canonical_inf));
    let id = nfe.access_key()?;
    let signed_info = format!(
        "<SignedInfo xmlns=\"{DSIG_NAMESPACE}\"><CanonicalizationMethod Algorithm=\"{C14N_URI}\"></CanonicalizationMethod><SignatureMethod Algorithm=\"{RSA_SHA1_URI}\"></SignatureMethod><Reference URI=\"#NFe{id}\"><Transforms><Transform Algorithm=\"{ENVELOPED_URI}\"></Transform><Transform Algorithm=\"{C14N_URI}\"></Transform></Transforms><DigestMethod Algorithm=\"{SHA1_URI}\"></DigestMethod><DigestValue>{digest}</DigestValue></Reference></SignedInfo>"
    );
    let canonical_signed_info = canonicalize_xml(&signed_info)?;
    let signature = SigningKey::<RsaSha1>::new(key).sign(&canonical_signed_info);
    let signature_value = STANDARD.encode(signature.to_bytes());
    let certificate_value = STANDARD.encode(certificate_der);
    let signature_xml = format!(
        "<Signature xmlns=\"{DSIG_NAMESPACE}\">{signed_info}<SignatureValue>{signature_value}</SignatureValue><KeyInfo><X509Data><X509Certificate>{certificate_value}</X509Certificate></X509Data></KeyInfo></Signature>"
    );
    let mut result = String::with_capacity(xml.len() + signature_xml.len());
    result.push_str(&xml[..end]);
    result.push_str(&signature_xml);
    result.push_str(&xml[end..]);
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn c14n_10_sorts_attributes_expands_empty_tags_and_omits_comments() {
        let canonical =
            canonicalize_xml("<root b=\"2\" a=\"1\"><empty/><!--ignored--></root>").unwrap();
        assert_eq!(
            String::from_utf8(canonical).unwrap(),
            "<root a=\"1\" b=\"2\"><empty></empty></root>"
        );
    }

    #[test]
    fn c14n_nfe_fragment_has_stable_sha1_digest() {
        let canonical = canonicalize_xml(
            "<infNFe xmlns=\"http://www.portalfiscal.inf.br/nfe\" versao=\"4.00\" Id=\"NFe123\"><ide/></infNFe>",
        )
        .unwrap();
        assert_eq!(
            String::from_utf8(canonical.clone()).unwrap(),
            "<infNFe xmlns=\"http://www.portalfiscal.inf.br/nfe\" Id=\"NFe123\" versao=\"4.00\"><ide></ide></infNFe>"
        );
        assert_eq!(
            STANDARD.encode(Sha1::digest(canonical)),
            "HFWkfI9CB5YMVaSYjruuTx5Cfgg="
        );
    }
}
