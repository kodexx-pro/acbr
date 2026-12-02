# NF-e inutilização XSD fixtures

Validação offline do pedido `inutNFe`, retorno `retInutNFe` e documento processado `ProcInutNFe`, leiaute 4.00.

- Contrato corrente consultado em 2026-12-01: [MOC online — NFeInutilização](https://moc.sped.fazenda.pr.gov.br/NFe_NFCe/NFeInutilizacao.html), atualizado até NT 2026.008 v1.01 (30/10/2026). Define o serviço síncrono, `nfeInutilizacaoNF`, os esquemas `inutNFe_v4.00.xsd`/`retInutNFe_v4.00.xsd`, campos e regras; a regra I04 limita a faixa a 10.000 números.
- Pacote oficial `PL_010d_v1.03.zip` (publicado em 10/07/2026, CNPJ Alfanumérico — NT 2026.004 v1.01) baixado diretamente do [catálogo oficial do Portal Nacional da NF-e](https://www.nfe.fazenda.gov.br/portal/listaConteudo.aspx?tipoConteudo=BMPFMBoln3w=) (`exibirArquivo.aspx?conteudo=%2BpBOYTXBtbk%3D`): `leiauteInutNFe_v4.00.xsd`, `procInutNFe_v4.00.xsd`, `tiposBasico_v4.00.xsd`, `DFeTiposBasicos_v1.00.xsd` e `xmldsig-core-schema_v1.01.xsd` conferem byte a byte com os arquivos em `PL_010d_v1.03/NFe/` do ZIP oficial.
- Como `PL_010d_v1.03.zip` não distribui os wrappers de elemento global `inutNFe_v4.00.xsd` e `retInutNFe_v4.00.xsd`, eles foram baixados diretamente do [índice oficial SVRS/PRNFE](https://dfe-portal.svrs.rs.gov.br/Schemas/PRNFE/), substituindo os wrappers mínimos locais anteriores (estruturalmente equivalentes; os oficiais SVRS adicionam `xmlns:ds` e `<xs:annotation>`).
- Limite explícito de composição: no índice SVRS/PRNFE, `leiauteInutNFe_v4.00.xsd` ainda traz o padrão numérico legado `ID[0-9]{41}`, enquanto `PL_010d_v1.03/NFe/leiauteInutNFe_v4.00.xsd` adota o padrão alfanumérico `ID[0-9]{4}[0-9A-Z]{12}[0-9]{25}` da NT 2026.004. Por isso este diretório combina o leiaute e tipos compartilhados do pacote `PL_010d_v1.03.zip` com os wrappers globais do índice SVRS/PRNFE. `.gitattributes` usa `-text` para preservar os bytes exatos em Linux e Windows.

| Arquivo | Origem oficial | SHA-256 (bytes exatos) |
| --- | --- | --- |
| `inutNFe_v4.00.xsd` | SVRS `/Schemas/PRNFE/inutNFe_v4.00.xsd` | `BDB5B01BC77885756F4660BB14F120AE5F8853F962DEB50FBF42C96DF65B8F29` |
| `leiauteInutNFe_v4.00.xsd` | Portal Nacional `PL_010d_v1.03.zip` (`NFe/`) | `E6AA8F817D445CD7796F5BF448EE462598CC00393608FFA038F3A7539DE4B184` |
| `procInutNFe_v4.00.xsd` | Portal Nacional `PL_010d_v1.03.zip` (`NFe/`) | `C71CE9ED656E22161923D77AF47839421FA41C63703A064655880FED76E20334` |
| `retInutNFe_v4.00.xsd` | SVRS `/Schemas/PRNFE/retInutNFe_v4.00.xsd` | `F088A06DF63D8B4E24A726B73EC3328CDB54A575A75351FBF4A9476934C9DAFD` |
| `tiposBasico_v4.00.xsd` | Portal Nacional `PL_010d_v1.03.zip` (`NFe/`) | `772619C85723E598840667CA66E7298A250442DF47EEB94B397D2A333CE62047` |
| `DFeTiposBasicos_v1.00.xsd` | Portal Nacional `PL_010d_v1.03.zip` (`NFe/`) | `C1C1F700DE03DA50C82F3FBF23DB7E98929B5D1EE1BDEDB4D546E33EFA498EE6` |
| `xmldsig-core-schema_v1.01.xsd` | Portal Nacional `PL_010d_v1.03.zip` (`NFe/`) | `F56744A5F51C03F027DE13F39F869307091781A9EF1D91B1EBE14719CE28E1AC` |

Reproduza com `cargo test -p acbr-dfe inutilization_signed_request_and_response_pass_pinned_schemas_over_local_mtls`. O teste chama a API pública, verifica pedido assinado, retorno e documento processado nos respectivos XSD, verifica a assinatura por `xmlsec1`/`.NET SignedXml`, captura SOAP 1.2 em servidor mTLS local e separa falha estrutural de falha criptográfica. Não acessa autorizador real.

Limites: XSD não prova regras fiscais de banco de dados, confiança/revogação ICP-Brasil, disponibilidade operacional por UF/autorizador ou homologação SEFAZ.
