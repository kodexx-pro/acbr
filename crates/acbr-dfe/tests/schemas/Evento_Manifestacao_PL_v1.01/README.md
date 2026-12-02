# NF-e Manifestação do Destinatário (`210200`, `210210`, `210220`, `210240`) XSD fixtures

Validação offline dos detalhes `detEvento` (`e210200_v1.00.xsd`, `e210210_v1.00.xsd`, `e210220_v1.00.xsd`, `e210240_v1.00.xsd`), do evento assinado `evento` (`confRecebto_v1.00.xsd`) e do lote `envEvento` (`envConfRecebto_v1.00.xsd`), leiaute `1.00` (Pacote de Liberação Evento Manifestação do Destinatário `v1.01`).

- Contrato consultado em 2026-12-02: [MOC online — NFeRecepcaoEvento - Manifestação do Destinatário](https://moc.sped.fazenda.pr.gov.br/NFe_NFCe/NFe_NFCe/RecepcaoEventoManifestacao.html), atualizado até NT 2024.003 v.1.10 (11/05/2026), e implementação de referência ACBr em `upstream/trunk2` (`Fontes/ACBrDFe/ACBrNFe/Base/Servicos/ACBrNFe.EnvEvento.pas`, `Gerar_Evento_ManifDest*`; `ACBrNFeWebServices.pas`, `TNFeEnvEvento.DefinirURL` -> `AN`/`LayNFeEventoAN`).
- Os 11 esquemas abaixo preservam os bytes exatos extraídos do pacote oficial `Evento_ManifestaDest_PL_v1.01` (`30/05/2014`), baixado diretamente do [catálogo oficial do Portal Nacional da NF-e](https://www.nfe.fazenda.gov.br/portal/listaConteudo.aspx?tipoConteudo=BMPFMBoln3w=) (`exibirArquivo.aspx?conteudo=Q7x6aqhBAy4%3D`, SHA-256 do ZIP `05877DD4A4A42EA7E1B251A2C2ECC365D3C73F3A1A9794760486DB7CBE2A116E`). `.gitattributes` usa `-text` para preservar os bytes exatos em Linux e Windows.

| Arquivo | Origem oficial | SHA-256 (bytes exatos) |
| --- | --- | --- |
| `confRecebto_v1.00.xsd` | Portal Nacional `Evento_ManifestaDest_PL_v1.01` | `4447B9910E522B8EC31E51A976BC1D557F9FB7890F88374CD452E18A23D2A741` |
| `e210200_v1.00.xsd` | Portal Nacional `Evento_ManifestaDest_PL_v1.01` | `AFE48B729CDEFBDF122D1DEE81382AA7832B9BDF1596ED4DE6C5451070071B98` |
| `e210210_v1.00.xsd` | Portal Nacional `Evento_ManifestaDest_PL_v1.01` | `EBC9171B9B64192599270CAFDF51E13756B09CEBCE83D2E78AC0140DEE4003E7` |
| `e210220_v1.00.xsd` | Portal Nacional `Evento_ManifestaDest_PL_v1.01` | `636E742E2F6784B8626A8F3B284D3EAC01E2EA28A1FB8A56D9D847E5B92ABCFD` |
| `e210240_v1.00.xsd` | Portal Nacional `Evento_ManifestaDest_PL_v1.01` | `E7DF7243F0A6D5B7B590E5251B83F34A52D0EC3A68A8E6B398BCB4CFC862B14E` |
| `envConfRecebto_v1.00.xsd` | Portal Nacional `Evento_ManifestaDest_PL_v1.01` | `92EC44F08ACE5EB72AF87E631BC72ABBC9C66CC6C86FE840D5ADA1356D7E38C6` |
| `leiauteConfRecebto_v1.00.xsd` | Portal Nacional `Evento_ManifestaDest_PL_v1.01` | `84CA61AB131743F7FC5CEF5B807D662526B8AEB0184A94C9DC1DA5604CB14FE2` |
| `procConfRecebtoNFe_v1.00.xsd` | Portal Nacional `Evento_ManifestaDest_PL_v1.01` | `435C2D17C23C85D558DD991BDE340DAE7482807C0BB6529997AE987A2BAA5118` |
| `retEnvConfRecebto_v1.00.xsd` | Portal Nacional `Evento_ManifestaDest_PL_v1.01` | `72EED24110CCCD222DB3CC1B35FE8C35EE8EC5DE38212B34EBF9B30F5F53782C` |
| `tiposBasico_v1.03.xsd` | Portal Nacional `Evento_ManifestaDest_PL_v1.01` | `1456F384D8EEAB66648BA079B231A95376938AFDD7F3CB288A33B7EB2768C7DD` |
| `xmldsig-core-schema_v1.01.xsd` | Portal Nacional `Evento_ManifestaDest_PL_v1.01` | `8CE2A385B593C85ACF09CB03521F9E730DAD2B2E6A5D02CC6F5B688CA94CE230` |

Limites: XSD valida estrutura, tipos lexicais e presença da assinatura `ds:Signature`, mas `leiauteConfRecebto_v1.00.xsd` declara `nSeqEvento` como `[0-9]{1,2}` e `xJust` como `minOccurs="0"` comum; as restrições específicas de negócio (`nSeqEvento` em `1..=2`, `xJust` obrigatório em `210240` e vedado em `210200`/`210210`) são verificadas pelo modelo tipado e pelos XSD individuais `e2102*_v1.00.xsd`. Além disso, `retEnvConfRecebto_v1.00.xsd` no ZIP oficial preserva bytes Latin-1 (`0xE7 0xE3`) sob prolog `UTF-8` em `<xs:documentation>` (rejeitado por `xmllint`); por isso o retorno é validado contra `Evento_NFe_PL_010d_v1.03/retEnvEvento_v1.00.xsd`. Regras dinâmicas do Ambiente Nacional (prazo de 6 meses `596`, manifestação conclusiva anterior `655`, NF-e cancelada/denegada `650`/`651`, correspondência do destinatário) e confiança/revogação ICP-Brasil não são verificáveis offline.
