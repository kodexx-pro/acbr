# NF-e consulta de status do serviço (`NFeStatusServico4`) XSD fixtures

Validação offline do pedido `consStatServ` e do retorno `retConsStatServ`, versão de leiaute 4.00.

- Contrato consultado em 2026-12-01: [MOC online — NFeStatusServico](https://moc.sped.fazenda.pr.gov.br/NFe_NFCe/NFeStatusServico.html), atualizado até NT 2026.008 v1.01 (30/10/2026), e implementação de referência ACBr (`Fontes/ACBrDFe/ACBrNFe/ACBrNFeWebServices.pas`, `TNFeStatusServico` para `ve400`: serviço WSDL `NFeStatusServico4`, ação `nfeStatusServicoNF`).
- Todos os arquivos abaixo foram baixados diretamente em 2026-12-01 do [índice oficial de schemas SVRS/PRNFE](https://dfe-portal.svrs.rs.gov.br/Schemas/PRNFE/). `.gitattributes` usa `-text` para preservar os bytes exatos em Linux e Windows.
- Nota: os pacotes de liberação recentes do Portal Nacional (`PL_010d_v1.03` e `PL_010h_v1.03`) não republicaram os arquivos `consStatServ_v4.00.xsd`, `leiauteConsStatServ_v4.00.xsd` e `retConsStatServ_v4.00.xsd`; por isso a cópia fixada vem do diretório oficial SVRS/PRNFE.

| Arquivo | Origem oficial | SHA-256 (bytes exatos) |
| --- | --- | --- |
| `consStatServ_v4.00.xsd` | SVRS `/Schemas/PRNFE/consStatServ_v4.00.xsd` | `1712598B391A46E24FB399B79C3E8049349BD00C892EC30249DAF21AAD0FC324` |
| `leiauteConsStatServ_v4.00.xsd` | SVRS `/Schemas/PRNFE/leiauteConsStatServ_v4.00.xsd` | `A02DE771F9CD26B8440DC39F661D43AAE8E71205052D0041510984B4143E4070` |
| `retConsStatServ_v4.00.xsd` | SVRS `/Schemas/PRNFE/retConsStatServ_v4.00.xsd` | `157EB4E4019F584A3473A52C1FB8CA9EDCFEF4B9767199BB9F169796A9934B33` |
| `tiposBasico_v4.00.xsd` | SVRS `/Schemas/PRNFE/tiposBasico_v4.00.xsd` | `1AB4A4EBB9580A7EFB45C9D545A9D3B7316CC965213345F667C86A5C7E56E33F` |

Limites: XSD valida apenas estrutura e tipos lexicais de `consStatServ` e `retConsStatServ`; não valida regras dinâmicas da SEFAZ, disponibilidade operacional por UF/autorizador, intervalo mínimo entre consultas (3 minutos recomendado no MOC) ou confiança/revogação ICP-Brasil.
