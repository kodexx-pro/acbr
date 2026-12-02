# NF-e inutilização XSD fixtures

Validação offline do pedido `inutNFe` e resposta `retInutNFe`, versões de leiaute 4.00.

- Contrato corrente consultado em 2026-12-01: [MOC online — NFeInutilização](https://moc.sped.fazenda.pr.gov.br/NFe_NFCe/NFeInutilizacao.html), atualizado até NT 2026.008 v1.01 (30/10/2026). Define o serviço síncrono, `nfeInutilizacaoNF`, os esquemas `inutNFe_v4.00.xsd`/`retInutNFe_v4.00.xsd`, campos e regras; a regra I04 limita a faixa a 10.000 números.
- O [catálogo oficial de esquemas](https://www.nfe.fazenda.gov.br/portal/listaConteudo.aspx?tipoConteudo=BMPFMBoln3w=) lista PL_010h v1.03, publicado em 13/11/2026, como pacote vigente. Como a NT 2026.004 alterou o CNPJ, o leiaute de inutilização e os tipos compartilhados foram obtidos da edição mais recente PL_010d v1.03 (10/07/2026), cujo arquivo oficial contempla `TCnpj` alfanumérico; veja a [NT 2026.004](https://www.nfe.fazenda.gov.br/portal/exibirArquivo.aspx?AspxAutoDetectCookieSupport=1&conteudo=2%2FTP%2FAP+Pb4%3D#page=14). Arquivos comuns sem alteração foram conferidos contra PL_010h.
- O [índice oficial de schemas SVRS/PRNFE](https://dfe-portal.svrs.rs.gov.br/Schemas/PRNFE/) lista os três arquivos v4.00 de inutilização. O layout `leiauteInutNFe_v4.00.xsd` e `procInutNFe_v4.00.xsd` vêm do espelho público `Slicknh0/nfe-system`, diretório `schemas/nfe/PL_010d_v1.03/NFe`; os dois wrappers de elemento global (`inutNFe_v4.00.xsd` e `retInutNFe_v4.00.xsd`) são locais, criados ao redor dos tipos oficiais, pois a distribuição atual fornece tipos sem esses elementos globais. A procedência do espelho e a identidade byte a byte com o download direto do portal não foram verificadas. `DFeTiposBasicos` e `xmldsig` conferem com PL_010h.

| Arquivo | SHA-256 |
| --- | --- |
| `inutNFe_v4.00.xsd` (wrapper local) | `6D016A80ADDE7798866C9EB5266B03051B4FAC8A7805EAECE178CAD84137E046` |
| `leiauteInutNFe_v4.00.xsd` (PL_010d v1.03 espelhado) | `BB9A47CEA038C84D322189EA8694AE1F3C4F3CF2A5E6390E5E9674B5A0C115E5` |
| `procInutNFe_v4.00.xsd` (PL_010d v1.03 espelhado) | `FE95C091DAB0F35CC56734FFB870D753D35770501DC360956283CAD52DEB8239` |
| `retInutNFe_v4.00.xsd` (wrapper local) | `6AC8F9D5CD8303DA3CA6CDEAAC85C4DAEA12F2D62257DDE49B4432D8ADBB95E0` |
| `tiposBasico_v4.00.xsd` (PL_010d v1.03) | `772619C85723E598840667CA66E7298A250442DF47EEB94B397D2A333CE62047` |
| `DFeTiposBasicos_v1.00.xsd` (PL_010d v1.03) | `C1C1F700DE03DA50C82F3FBF23DB7E98929B5D1EE1BDEDB4D546E33EFA498EE6` |
| `xmldsig-core-schema_v1.01.xsd` (PL_010h v1.03) | `78F924E7C9CBEB1E4BE900B3B1E7FAF2D901972635842980FD43DABB533C512B` |

Os hashes identificam exatamente os arquivos locais; para wrappers são a versão local construída, e para o leiaute não substituem a conferência do ZIP oficial original.

Reproduza com `cargo test -p acbr-dfe inutilization_signed_request_and_response_pass_official_schemas_over_local_mtls`. O teste chama a API pública, verifica pedido assinado e retorno nos respectivos XSD, verifica a assinatura por `xmlsec1`/`.NET SignedXml`, captura SOAP 1.2 em servidor mTLS local e separa falha estrutural de falha criptográfica. Não acessa autorizador real.

Limites: os wrappers específicos vieram do espelho PL_009_V4, e sua identidade byte a byte com a cópia no diretório oficial SVRS não foi verificada. O shared type `TCnpj` e XMLDSig vêm do pacote atual PL_010h v1.03; o MOC online é a fonte atual do contrato/regras. XSD não prova regras fiscais de banco de dados, confiança/revogação ICP-Brasil, funcionamento por UF ou homologação SEFAZ.
