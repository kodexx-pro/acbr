# NF-e XSD fixture provenance

- Package: PL_010h_v1.03.zip (Pacote de Liberação 010h, v1.03).
- Release notes: NT 2026.006 v1.00, NT 2026.008 v1.01 and NT 2026.005 v1.00; published 2026-11-13 according to the upstream package registry.
- Authoritative publisher: ENCAT / Portal Nacional da NF-e. Official schema catalog: https://www.nfe.fazenda.gov.br/portal/listaConteudo.aspx?tipoConteudo=BMPFMBoln3w=
- Reproducible mirror used for this checkout: phax/phive-rules-foundations, commit 408a66f4946bd814d359a34cfe108d0ce958f38e, directory phive-rules-brazil/src/main/resources/external/schemas/nfe/PL_010h_v1.03/.
- These are the complete import/include closure of nfe_v4.00.xsd for this test. SHA-256 values are over the vendored bytes.

| File | SHA-256 |
| --- | --- |
| nfe_v4.00.xsd | 920FD7C04A35B49D0B7F56792E650E63CEF76CF1B23F10995B1BBEC1F0202774 |
| leiauteNFe_v4.00.xsd | F1BEDCDF38E8F6536BE2F1A3FB8FB5C27A23364F62A8F7DAB0FF884635A000E6 |
| tiposBasico_v4.00.xsd | 772619C85723E598840667CA66E7298A250442DF47EEB94B397D2A333CE62047 |
| DFeTiposBasicos_v1.00.xsd | 22CC19E1BB09808EC475D0AD830303699CBF167D630E57023F7D7F1E7C2CB1CC |
| xmldsig-core-schema_v1.01.xsd | 78F924E7C9CBEB1E4BE900B3B1E7FAF2D901972635842980FD43DABB533C512B |
| procNFe_v4.00.xsd | D61D15303F8CCF77E6E5D77A8153255A6906E0D00385DC5000DB19ED3BFA96E0 |

`procNFe_v4.00.xsd` was retrieved on 2026-12-02 directly from SVRS (`https://dfe-portal.svrs.rs.gov.br/Schemas/PRNFE/procNFe_v4.00.xsd`) because `PL_010h_v1.03` defines `TNfeProc` in `leiauteNFe_v4.00.xsd` without re-publishing the `procNFe_v4.00.xsd` wrapper.

This is a pinned, locally reproducible mirror, not a live download during tests. Compare the version against the official portal before upgrading the bundle. The schemas validate XML structure and datatypes only; they do not establish fiscal-rule approval, certificate trust, SEFAZ acceptance, or full model coverage.
