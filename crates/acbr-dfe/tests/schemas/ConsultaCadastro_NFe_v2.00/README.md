# NF-e consulta cadastro (`CadConsultaCadastro4`) XSD fixtures

Validação offline do pedido `ConsCad` e do retorno `retConsCad`, versão de leiaute 2.00 (serviço `CadConsultaCadastro4` / operação `consultaCadastro`).

- Contrato consultado em 2026-12-02: [MOC online — NFeConsultaCadastro](https://moc.sped.fazenda.pr.gov.br/NFe_NFCe/NFeConsultaCadastro.html), atualizado até NT 2026.008 v1.01 (30/10/2026), e implementação de referência ACBr em `upstream/trunk2` (`Fontes/ACBrDFe/ACBrNFe/ACBrNFeWebServices.pas`, `TNFeConsultaCadastro`; `Fontes/PCNComum/pcnConsCad.pas` e `pcnRetConsCad.pas`).
- Todos os arquivos abaixo foram extraídos diretamente do pacote oficial `PL_010d_v1.03.zip` (publicado em 10/07/2026, CNPJ Alfanumérico — NT 2026.004 v1.01), baixado diretamente do [catálogo oficial do Portal Nacional da NF-e](https://www.nfe.fazenda.gov.br/portal/listaConteudo.aspx?tipoConteudo=BMPFMBoln3w=) (`exibirArquivo.aspx?conteudo=%2BpBOYTXBtbk%3D`, diretório `PL_010d_v1.03/CadConsultaCadastro/`). `.gitattributes` usa `-text` para preservar os bytes exatos em Linux e Windows.
- Nota: o pacote posterior `PL_010h_v1.03.zip` (13/11/2026) distribui apenas os diretórios `NFe/` e `Evento/`, mantendo `PL_010d_v1.03.zip` como pacote oficial vigente no portal com os esquemas de `CadConsultaCadastro` (incluindo `TCnpjVar` alfanumérico `[0-9A-Z]{12}[0-9]{2}`).

| Arquivo | Origem oficial | SHA-256 (bytes exatos) |
| --- | --- | --- |
| `consCad_v2.00.xsd` | Portal Nacional `PL_010d_v1.03.zip` (`CadConsultaCadastro/`) | `8E5CFA3386C1E61999FC290AD0C3CF166258125447C53A342BEA5036524B0FC0` |
| `leiauteConsultaCadastro_v2.00.xsd` | Portal Nacional `PL_010d_v1.03.zip` (`CadConsultaCadastro/`) | `85E613E63109398D79561BD2D7C372C62FDD033BDE537C2C74CD2ABAED9B5D9D` |
| `retConsCad_v2.00.xsd` | Portal Nacional `PL_010d_v1.03.zip` (`CadConsultaCadastro/`) | `2662459D90461DE342E9AEEE5B9B9505D25F698E773E1D5C3A0207D7EB2FC9E2` |
| `tiposBasico_v1.03.xsd` | Portal Nacional `PL_010d_v1.03.zip` (`CadConsultaCadastro/`) | `0822F1B36B535DC090DF244409CD9D8B86628950236E79F5B716EC2B1A208C1A` |

Limites: XSD valida apenas estrutura e tipos lexicais de `ConsCad` e `retConsCad`; não comprova disponibilidade operacional do serviço por UF (algumas UFs não oferecem consulta por CPF ou têm disponibilidade restrita), nem trata o envelope específico do Mato Grosso (`<consultaCadastro><nfeDadosMsg>`) documentado em `ACBrNFeWebServices.pas`, nem valida confiança/revogação ou OID `2.16.76.1.3.3` do certificado A1 na SEFAZ.
