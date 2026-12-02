# NF-e Consulta de Situação (`consSitNFe` / `retConsSitNFe`) XSD fixtures

Validação offline do pedido de consulta de situação (`consSitNFe_v4.00.xsd`) e retorno (`retConsSitNFe_v4.00.xsd`), versão `4.00` (Pacote de Liberação `010d_v.1.03`, diretório `NFe/`).

- Os 5 esquemas abaixo preservam os bytes exatos extraídos de `NFe/` do pacote oficial `PL_010d_v1.03` (`10/07/2026`, compatível com CNPJ/chNFe alfanumérico da NT 2026.004), baixado diretamente do [catálogo oficial do Portal Nacional da NF-e](https://www.nfe.fazenda.gov.br/portal/listaConteudo.aspx?tipoConteudo=BMPFMBoln3w=) (`exibirArquivo.aspx?conteudo=%2BpBOYTXBtbk%3D`, SHA-256 do ZIP `45CEEFE4DFBBFEC93958283B650A2F1E1734784F4770D070B9907754DE081D9B`). `.gitattributes` usa `-text` para preservar os bytes exatos em Linux e Windows.

| Arquivo | Origem oficial | SHA-256 (bytes exatos) |
| --- | --- | --- |
| `consSitNFe_v4.00.xsd` | Portal Nacional `PL_010d_v1.03` (`NFe/`) | `44D816A725553A0C53508BE919629C9235B42C5D41C358A05BE8FDF61945F5C1` |
| `retConsSitNFe_v4.00.xsd` | Portal Nacional `PL_010d_v1.03` (`NFe/`) | `8B7188D6FE9E879CA057BFB68600746C7491D2E092E3DC5121A6CD5AA79272D5` |
| `leiauteConsSitNFe_v4.00.xsd` | Portal Nacional `PL_010d_v1.03` (`NFe/`) | `646E3A6BD26720B12A1322D5D25181504D82175C3650E14A1120DFB65895B618` |
| `tiposBasico_v4.00.xsd` | Portal Nacional `PL_010d_v1.03` (`NFe/`) | `772619C85723E598840667CA66E7298A250442DF47EEB94B397D2A333CE62047` |
| `xmldsig-core-schema_v1.01.xsd` | Portal Nacional `PL_010d_v1.03` (`NFe/`) | `F56744A5F51C03F027DE13F39F869307091781A9EF1D91B1EBE14719CE28E1AC` |

Limites: `retConsSitNFe_v4.00.xsd` valida a estrutura do retorno (`tpAmb`, `verAplic`, `cStat`, `xMotivo`, `cUF`, `dhRecbto`, `chNFe`, `protNFe`, `retCancNFe` legado e `procEventoNFe`), sem verificar criptograficamente assinaturas de resposta nem regras dinâmicas da SEFAZ.
