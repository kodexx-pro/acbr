# NF-e Parte Geral de Eventos (`envEvento` / `retEnvEvento`) XSD fixtures

Validação offline do envelope genérico de envio `envEvento` (`envEvento_v1.00.xsd`) e do retorno `retEnvEvento` (`retEnvEvento_v1.00.xsd`), versão `1.00` (Pacote de Liberação `010d_v.1.03`, diretório `Evento/`).

- Contrato consultado em 2026-12-02: [MOC online — NFeRecepcaoEvento - Parte Geral](https://moc.sped.fazenda.pr.gov.br/NFe_NFCe/NFe_NFCe/RecepcaoEventoGeral.html), atualizado até NT 2024.003 v.1.10 (11/05/2026), e implementação de referência ACBr em `upstream/trunk2` (`Fontes/ACBrDFe/ACBrNFe/Base/Servicos/ACBrNFe.RetEnvEvento.pas`, `TRetEventoNFe`).
- Os 7 esquemas abaixo preservam os bytes exatos extraídos de `Evento/` do pacote oficial `PL_010d_v1.03` (`10/07/2026`, compatível com CNPJ/chNFe alfanumérico da NT 2026.004), baixado diretamente do [catálogo oficial do Portal Nacional da NF-e](https://www.nfe.fazenda.gov.br/portal/listaConteudo.aspx?tipoConteudo=BMPFMBoln3w=) (`exibirArquivo.aspx?conteudo=%2BpBOYTXBtbk%3D`, SHA-256 do ZIP `45CEEFE4DFBBFEC93958283B650A2F1E1734784F4770D070B9907754DE081D9B`). `.gitattributes` usa `-text` para preservar os bytes exatos em Linux e Windows.

| Arquivo | Origem oficial | SHA-256 (bytes exatos) |
| --- | --- | --- |
| `envEvento_v1.00.xsd` | Portal Nacional `PL_010d_v1.03` (`Evento/`) | `E4D61BA81582B5F1F9A2A4B135D33F4C1EC1C8F9138A2343A9ABFFFA02BB2777` |
| `leiauteEvento_v1.00.xsd` | Portal Nacional `PL_010d_v1.03` (`Evento/`) | `9A48DF8603F685653DFDE27DBDA72E0F47B5D3C13BE0090952F1E82F8D2BC476` |
| `procEventoNFe_v1.00.xsd` | Portal Nacional `PL_010d_v1.03` (`Evento/`) | `4263EE5D12E7A731EFAB126310ABA4EDB25612E5986A1C5DDE0C87E6C6173798` |
| `retEnvEvento_v1.00.xsd` | Portal Nacional `PL_010d_v1.03` (`Evento/`) | `5EB93A244C5B26C983C08F725F8EAFAA1923664A992181B9D78F60CC8523FA72` |
| `tiposBasico_v1.03.xsd` | Portal Nacional `PL_010d_v1.03` (`Evento/`) | `D89D4FE1136F89ABC7878B440D91AC0E770FBC128DD35B483284C961D6C3FD5D` |
| `tiposBasico_v4.00.xsd` | Portal Nacional `PL_010d_v1.03` (`Evento/`) | `E73476A037832FA1B8AEA8323DE5385D8A6AC4E73F98AC5D0805735A77EC36C2` |
| `xmldsig-core-schema_v1.01.xsd` | Portal Nacional `PL_010d_v1.03` (`Evento/`) | `F56744A5F51C03F027DE13F39F869307091781A9EF1D91B1EBE14719CE28E1AC` |

Limites: `retEnvEvento_v1.00.xsd` valida a estrutura geral do retorno de lote (`idLote`, `tpAmb`, `verAplic`, `cOrgao`, `cStat`, `xMotivo`, `0..20` itens `retEvento/infEvento` e assinatura opcional da SEFAZ), sem verificar criptograficamente eventual assinatura da resposta da SEFAZ nem semântica de negócio específica de cada `cStat`.
