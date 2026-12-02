# NF-e Distribuição de DF-e (`NFeDistribuicaoDFe`) XSD fixtures

Validação offline do pedido `distDFeInt`, do retorno `retDistDFeInt` e dos resumos `resNFe` e `resEvento`, versão de leiaute `1.01` (Pacote de Liberação Distribuição de DF-e `v.1.04`).

- Contrato consultado em 2026-12-02: [MOC online — NFeDistribuicaoDFe](https://moc.sped.fazenda.pr.gov.br/NFe_NFCe/NFeDistribuicaoDFe.html), atualizado até NT 2026.008 v1.01 (30/10/2026), e implementação de referência ACBr em `upstream/trunk2` (`Fontes/ACBrDFe/ACBrNFe/ACBrNFeWebServices.pas`, `TDistribuicaoDFe`; `Fontes/PCNComum/pcnDistDFeInt.pas`).
- Os 5 esquemas de distribuição abaixo foram extraídos diretamente do pacote oficial `PL_NFeDistDFe_104` (publicado em 03/07/2026, com `TCnpj` e `TChNFe` compatíveis com identificadores alfanuméricos da NT 2026.004), baixado diretamente do [catálogo oficial do Portal Nacional da NF-e](https://www.nfe.fazenda.gov.br/portal/listaConteudo.aspx?tipoConteudo=BMPFMBoln3w=) (`exibirArquivo.aspx?conteudo=IzuP2y0G6hk%3D`).
- Como `resNFe_v1.01.xsd` e `resEvento_v1.01.xsd` importam `xmldsig-core-schema_v1.01.xsd` e o ZIP `PL_NFeDistDFe_104` não inclui esse arquivo auxiliar, o diretório inclui `xmldsig-core-schema_v1.01.xsd` de `PL_010h_v1.03`. `.gitattributes` usa `-text` para preservar os bytes exatos em Linux e Windows.

| Arquivo | Origem oficial | SHA-256 (bytes exatos) |
| --- | --- | --- |
| `distDFeInt_v1.01.xsd` | Portal Nacional `PL_NFeDistDFe_104` | `2D95DF1430B0F0E2B04C6F29CF6BB69CDB5A392AC52102987653902B9A34FF7A` |
| `resEvento_v1.01.xsd` | Portal Nacional `PL_NFeDistDFe_104` | `77BD5C05E336FA2854F8AB71316E07FE30759C5EFEDF493BB684A77C26AF9D55` |
| `resNFe_v1.01.xsd` | Portal Nacional `PL_NFeDistDFe_104` | `6CA072E27D72D3A74065D3414AF669F7AD525F8883A22AF89D22DA96095856FA` |
| `retDistDFeInt_v1.01.xsd` | Portal Nacional `PL_NFeDistDFe_104` | `059C4183E190282851337E80725C6AC4E996736A85077246D8711B3B31406236` |
| `tiposDistDFe_v1.01.xsd` | Portal Nacional `PL_NFeDistDFe_104` | `0BC215B9BDA6422E37C2C28B80590B4C5BA3041F0DB85CA17EBBA61EDADD7547` |
| `xmldsig-core-schema_v1.01.xsd` | Portal Nacional `PL_010h_v1.03` | `78F924E7C9CBEB1E4BE900B3B1E7FAF2D901972635842980FD43DABB533C512B` |

Limites: XSD valida apenas estrutura e tipos lexicais de `distDFeInt`, `retDistDFeInt`, `resNFe` e `resEvento`; não valida regras dinâmicas do Ambiente Nacional (como intervalo de consumo indevido `656`, janela de 3 meses ou correspondência de CNPJ base do certificado), nem confiança/revogação ICP-Brasil.
