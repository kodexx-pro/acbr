# NF-e Carta de Correção Eletrônica (CC-e, evento `110110`) XSD fixtures

Validação offline do detalhe `detEvento` (`e110110_v1.00.xsd`), do evento assinado `evento` (`CCe_v1.00.xsd`) e do lote `envEvento` (`envCCe_v1.00.xsd`), leiaute `1.00` (Pacote de Liberação Evento CC-e `v1.01`).

- Contrato consultado em 2026-12-02: [MOC online — NFeRecepcaoEvento - Carta de Correção](https://moc.sped.fazenda.pr.gov.br/NFe_NFCe/NFe_NFCe/RecepcaoEventoCartaCorrecao.html), atualizado até NT 2024.003 v.1.10 (11/05/2026), e implementação de referência ACBr em `upstream/trunk2` (`Fontes/ACBrDFe/ACBrNFe/Base/Servicos/ACBrNFe.EnvEvento.pas`, `TEventoNFe.Gerar_Evento_CCe`; `ACBrNFe.EventoClass.pas`, `TDetEvento.setxCondUso`).
- Os 8 esquemas abaixo preservam os bytes exatos extraídos do pacote oficial `Evento_CCe_PL_v1.01` (`30/05/2014`), baixado diretamente do [catálogo oficial do Portal Nacional da NF-e](https://www.nfe.fazenda.gov.br/portal/listaConteudo.aspx?tipoConteudo=BMPFMBoln3w=) (`exibirArquivo.aspx?conteudo=%2B0MSTVshMl8%3D`, SHA-256 do ZIP `C300695AE3344DCB0C000EC806559E7392C54F7BE99599274965050112771F77`). `.gitattributes` usa `-text` para preservar os bytes exatos em Linux e Windows.

| Arquivo | Origem oficial | SHA-256 (bytes exatos) |
| --- | --- | --- |
| `CCe_v1.00.xsd` | Portal Nacional `Evento_CCe_PL_v1.01` | `9C98E1375C5DCF792E1F5DCD9CE4D1F5A76F45DD1EDC285B5A26574D0743E1A1` |
| `e110110_v1.00.xsd` | Portal Nacional `Evento_CCe_PL_v1.01` | `0A56D7EFA780579EB82F28C2069748BAD1BF0FDBAE57F3C59B0A198CECF3B718` |
| `envCCe_v1.00.xsd` | Portal Nacional `Evento_CCe_PL_v1.01` | `342664616E7C3CA9B697038C869B7803D9C297D722E79E230EFBDB1083A189BF` |
| `leiauteCCe_v1.00.xsd` | Portal Nacional `Evento_CCe_PL_v1.01` | `AF28107E2E1AB55EE77AAA5BBA5E409E3679D8382D69C6CC1D6B0D4AF8DBB56C` |
| `procCCeNFe_v1.00.xsd` | Portal Nacional `Evento_CCe_PL_v1.01` | `F86F4B435AF3C0853141B8349DBBEF7D1D162F5BE1BC0C5C2BFF152F0A6F26AA` |
| `retEnvCCe_v1.00.xsd` | Portal Nacional `Evento_CCe_PL_v1.01` | `AC045C25A61CA693770491D97A60727BC40C07CD175D4B0514FD69CD59E6FD3E` |
| `tiposBasico_v1.03.xsd` | Portal Nacional `Evento_CCe_PL_v1.01` | `1456F384D8EEAB66648BA079B231A95376938AFDD7F3CB288A33B7EB2768C7DD` |
| `xmldsig-core-schema_v1.01.xsd` | Portal Nacional `Evento_CCe_PL_v1.01` | `8CE2A385B593C85ACF09CB03521F9E730DAD2B2E6A5D02CC6F5B688CA94CE230` |

Limites: XSD valida apenas estrutura, tipos lexicais e presença da assinatura `ds:Signature`; não valida regras dinâmicas da SEFAZ autorizadora (autorização prévia da NF-e, janela temporal, duplicidade `573` ou situação cadastral do emitente), nem confiança/revogação ICP-Brasil. `Evento_CCe_PL_v1.01` ainda usa `TCnpjOpc` numérico (14 dígitos); CNPJ alfanumérico exige schema de parte geral atualizado (`PL_010d_v1.03`) quando publicado especificamente para CC-e.
