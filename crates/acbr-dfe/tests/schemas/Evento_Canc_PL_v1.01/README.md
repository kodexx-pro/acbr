# Proveniência dos XSD de cancelamento NF-e 110111

- Pacote `Evento_Canc_PL_v1.01_NT_2018_004.zip`, publicado em 21/12/2018 no [Portal DF-e da SVRS](https://dfe-portal.svrs.rs.gov.br/Nfe/Documentos). Os XSD preservam os bytes do [ZIP oficial](https://dfe-portal.svrs.rs.gov.br/NFE/DownloadArquivoEstatico/?sistema=NFE&tipoArquivo=2&nomeArquivo=Evento_Canc_PL_v1.01_NT_2018_004.zip).
- SHA-256 do ZIP `71ccd5fcc48f9604a2a8965146df45e3b73e96e87942ab3391be0d55cc0df718`.
- A versão do pacote é 1.01. O leiaute do evento e o do lote são 1.00. O [MOC 7.0, seção 5.9](https://moc.sped.fazenda.pr.gov.br/NFe_NFCe/NFe_NFCe/RecepcaoEventoCancelamento.html) identifica `envEventoCancNFe_v1.00.xsd` para o evento 110111.
- Os seis arquivos formam o conjunto completo de dependências dos esquemas de entrada `e110111_v1.00.xsd` (`detEvento`), `eventoCancNFe_v1.00.xsd` (`evento`) e `envEventoCancNFe_v1.00.xsd` (`envEvento`).

Execute `cargo test -p acbr-dfe cancellation_is_signed_and_processed_over_local_mtls`. O teste valida nos três XSD o XML enviado por `SefazClient::cancel` a um servidor local. Também verifica criptograficamente a assinatura no lote isolado e no SOAP recebido. Um atributo extra em `X509Certificate` viola o XSD sem mudar o certificado ou a assinatura. O verificador recebe o certificado de teste à parte. Uma justificativa alterada mantém o XML válido no esquema e invalida a assinatura.

A validação cobre a estrutura de entrada do evento e do lote, sem validar o XSD de retorno, regras fiscais dinâmicas ou cadeia do certificado. A homologação depende da SEFAZ.

| Arquivo | SHA-256 |
| --- | --- |
| e110111_v1.00.xsd | 56fcdad336b281a9de5e7aae27850bc2c5bd7714e267c891e1b4d0dc227c65da |
| envEventoCancNFe_v1.00.xsd | d3f1550b1c3fa6974690cc27e5b74a55fbec3dd11ecdd2992fbcd248b015d534 |
| eventoCancNFe_v1.00.xsd | 3e5a2840a42f1f66bbbcb21066dcde6aa90407c1ef05456ad9ac38456d96982d |
| leiauteEventoCancNFe_v1.00.xsd | 9426ec0d8e3ce441c78d61cf2bd8b6910b7b1cc377a0b337a5a1a9dbe438a66f |
| tiposBasico_v1.03.xsd | 486f7b7e2ac053eddf87661858fbeb171f8dce2e805d501d388665269c95dbf3 |
| xmldsig-core-schema_v1.01.xsd | 8ce2a385b593c85acf09cb03521f9e730dad2b2e6a5d02cc6f5b688ca94ce230 |
