# Matriz de paridade do port ACBrDFe

Status aferido em 2026-12-02 na branch `rust`. “Parcial” significa que existe uma implementação testada para o recorte descrito; não significa paridade integral do componente Delphi nem aprovação fiscal.

| Área | Estado no Rust | Evidência / limite |
|---|---|---|
| Utilitários DFe | Parcial/portado | Validações, chaves, hashes e helpers lexicais em `acbr-dfe::util`; a revisão detalha as diferenças de API em relação ao Pascal. |
| NF-e 4.00: domínio/XML | Parcial | Tipos e serialização determinística para grupos selecionados. Pacote oficial de XSD fixado em `crates/acbr-dfe/tests/schemas/PL_010h_v1.03`; não cobre o MOC/XSD inteiro nem todas as variantes fiscais. |
| XMLDSig | Parcial | C14N 1.0, SHA-1/RSA-SHA1 e X.509. O certificado A1 alimenta assinatura e mTLS. SignedXml/.NET e xmlsec1 verificam a NF-e de teste e o evento 110111. |
| A1 PKCS#12 | Parcial | Importação em memória de `.pfx/.p12`, sem persistir chave/senha; valida erros e vínculo da chave. Não faz validação completa da cadeia ICP-Brasil, validade, revogação ou EKU/OIDs. |
| SOAP 1.2/mTLS | Parcial | Endpoint HTTPS e ambiente explícitos, sem redirect; timeout e limite de resposta. Testes locais com certificado e servidor de teste, sem acesso externo. |
| Autorização (`NFeAutorizacao4`) | Parcial | Monta chamada, assina NF-e e interpreta um subconjunto da resposta. Sem matriz de endpoint por UF, contingência ou homologação. |
| Retorno de autorização (`NFeRetAutorizacao4`) | Parcial | Consulta de recibo e extração básica de status/protocolo. |
| Consulta de protocolo (`NFeConsultaProtocolo4`) | Parcial | Consulta por chave e interpretação resumida de `retConsSitNFe/infProt`. |
| Consulta de status (`NFeStatusServico4`) | Parcial | Modelo `NfeServiceStatusQuery` (`cUF`), envio SOAP 1.2/mTLS (`nfeStatusServicoNF`) e leitura/validação completa de `retConsStatServ` v4.00 (`NfeServiceStatusResult`: `versao`, `tpAmb`, `verAplic`, `cStat`, `xMotivo`, `cUF`, `dhRecbto`, `tMed`, `dhRetorno`, `xObs` ou SOAP Fault). Teste local valida `consStatServ` e `retConsStatServ` contra XSD oficiais SVRS/PRNFE. Sem catálogo embutido de URLs nem controle do intervalo de 3 min. |
| Consulta cadastro (`CadConsultaCadastro4`) | Parcial | Modelos `NfeRegistrationQuery` (`UF`/`SU` + escolha exclusiva `IE`, `CNPJ` numérico ou alfanumérico, ou `CPF`), envio SOAP 1.2/mTLS (`consultaCadastro`, leiaute `2.00`) e validação integral de `retConsCad` (`NfeRegistrationResult`, `NfeRegistrationRecord` e `NfeRegistrationAddress`, inclusive `cStat` 111/112 e ocorrências sem cadastro). Teste local valida pedido e retorno contra XSD oficiais de `PL_010d_v1.03`. Sem catálogo de URLs, verificação de disponibilidade por UF/CPF nem envelope específico de MT (`<consultaCadastro><nfeDadosMsg>`). |
| Distribuição de DF-e (`NFeDistribuicaoDFe`) | Parcial | Modelos `NfeDistDfeQuery` (`cUFAutor` opcional, `CNPJ` numérico/alfanumérico ou `CPF`, e escolha exclusiva `distNSU`/`consNSU`/`consChNFe`), envio SOAP 1.2/mTLS (`nfeDistDFeInteresse` envolvendo `<nfeDadosMsg>`, leiaute `1.01`) e validação integral de `retDistDFeInt` (`NfeDistDfeResult`, inclusive `cStat` `137`/`138`, `ultNSU`/`maxNSU` e descompactação GZip/Base64 limitada em tamanho de até 50 `docZip`). Teste local valida `distDFeInt`, `retDistDFeInt`, `resNFe` e `resEvento` contra XSD oficiais de `PL_NFeDistDFe_104`. Sem catálogo do Ambiente Nacional, controle de consumo indevido (`656`) ou parser tipado dos XML internos descompactados. |
| Evento de cancelamento (`NFeRecepcaoEvento4`, 110111) | Parcial | Modelo valida chave, UF, CNPJ numérico/checksum e raiz, protocolo de 15 dígitos (P23 do evento 110111), data e justificativa; serializa e assina `infEvento`; parser extrai campos básicos de `retEnvEvento`. Corresponde ao recorte descrito no MOC 7.0, seção 5.9. CNPJ alfanumérico ainda não é suportado neste evento. |
| Inutilização (`NFeInutilizacao4`) | Parcial | Modelo `NfeInutilization`, assinatura de `infInut`, envio SOAP/mTLS e leitura básica de `retInutNFe`; teste local valida XML da requisição, retorno e documento processado contra XSD v4.00 fixados, mais assinatura independente. Não há disponibilidade operacional por UF/autorizador/ambiente verificada nem homologação. |
| Outros eventos (CC-e, manifestação, EPEC, RTC etc.) | Não implementados | Exigem modelos, regras, schemas e respostas próprios; não devem ser considerados cobertos pelo suporte ao cancelamento. |
| XSD de eventos, validação total e homologação | Parcial | Validação local cobre o detalhe, o evento assinado e o lote 110111 pelos esquemas oficiais. Os demais eventos, o esquema de retorno do cancelamento e a homologação seguem pendentes. |

## Comparação com o ACBr Pascal

- O cancelamento foi mapeado pelo contrato do [MOC 7.0, seção 5.9 (nProt: 15 dígitos)](https://www.nfe.fazenda.gov.br/portal/exibirArquivo.aspx?AspxAutoDetectCookieSupport=1&conteudo=LrBx7WT9PuA%3D#page=105) e comparado com o fluxo Pascal [TACBrNFe.Cancelamento/EnviarEvento](https://github.com/frones/ACBr/blob/master/Fontes/ACBrDFe/ACBrNFe/ACBrNFe.pas). Esse código monta o evento 110111 com CNPJ, UF da chave, data, protocolo e justificativa; a crate exige esses dados explicitamente. A cópia trunk2 não está configurada como remote local, então não afirmamos equivalência linha a linha com uma revisão específica. A implementação Rust é só o evento 110111; não porta os demais métodos/eventos do ACBr.
- O fluxo Pascal ACBr expõe inutilização NF-e e catálogo de endpoint por UF/ambiente em [ACBrNFeServicos.ini](https://github.com/frones/ACBr/blob/master/Fontes/ACBrDFe/ACBrNFe/ACBrNFeServicos.ini); Rust implementa o contrato v4.00 síncrono, sem portar o catálogo. O MOC online consultado em 2026-12-01 registra cronograma para eliminação dos serviços até 01/02/2027, sem confirmar status operacional individual por UF/autorizador/ambiente. [MOC — NFeInutilização](https://moc.sped.fazenda.pr.gov.br/NFe_NFCe/NFeInutilizacao.html), [histórico de implantação](https://moc.sped.fazenda.pr.gov.br/NFe_NFCe/HistoricoDeImpla.html).
- Os schemas da inutilização e sua proveniência/hash estão em [Inutilizacao_NFe_v4.00/README.md](../crates/acbr-dfe/tests/schemas/Inutilizacao_NFe_v4.00/README.md): em 2026-12-01, o pacote oficial `PL_010d_v1.03.zip` foi obtido diretamente do Portal Nacional e conferido byte a byte para `leiauteInutNFe_v4.00.xsd`, `procInutNFe_v4.00.xsd`, `tiposBasico_v4.00.xsd`, `DFeTiposBasicos_v1.00.xsd` e `xmldsig-core-schema_v1.01.xsd`; os wrappers globais `inutNFe_v4.00.xsd` e `retInutNFe_v4.00.xsd` foram obtidos diretamente do índice SVRS/PRNFE (onde `leiauteInutNFe_v4.00.xsd` ainda adota o padrão numérico legado `ID[0-9]{41}`, sem CNPJ alfanumérico).
- A consulta de status do serviço (`NFeStatusServico4`) foi mapeada pelo contrato do [MOC online — NFeStatusServico](https://moc.sped.fazenda.pr.gov.br/NFe_NFCe/NFeStatusServico.html), pelos esquemas oficiais em [StatusServico_NFe_v4.00/README.md](../crates/acbr-dfe/tests/schemas/StatusServico_NFe_v4.00/README.md) (SVRS/PRNFE) e por `TNFeStatusServico` / `TConsStatServ` / `TRetConsStatServ` na branch `upstream/trunk2` (`ACBrNFeWebServices.pas`, `pcnConsStatServ.pas`, `pcnRetConsStatServ.pas`).
- A consulta de cadastro (`CadConsultaCadastro4`) foi mapeada pelo contrato do [MOC online — NFeConsultaCadastro](https://moc.sped.fazenda.pr.gov.br/NFe_NFCe/NFeConsultaCadastro.html), pelos esquemas oficiais de `PL_010d_v1.03` em [ConsultaCadastro_NFe_v2.00/README.md](../crates/acbr-dfe/tests/schemas/ConsultaCadastro_NFe_v2.00/README.md) e por `TNFeConsultaCadastro` / `TConsCad` / `TRetConsCad` na branch `upstream/trunk2` (`ACBrNFeWebServices.pas`, `pcnConsCad.pas`, `pcnRetConsCad.pas`). O envelope especial usado por MT (`<consultaCadastro><nfeDadosMsg>`) não é emitido pelo cliente padrão.
- A distribuição de DF-e (`NFeDistribuicaoDFe`) foi mapeada pelo contrato do [MOC online — NFeDistribuicaoDFe](https://moc.sped.fazenda.pr.gov.br/NFe_NFCe/NFeDistribuicaoDFe.html), pelos esquemas oficiais de `PL_NFeDistDFe_104` em [DistribuicaoDFe_NFe_v1.04/README.md](../crates/acbr-dfe/tests/schemas/DistribuicaoDFe_NFe_v1.04/README.md) e por `TDistribuicaoDFe` / `TDistDFeInt` na branch `upstream/trunk2` (`ACBrNFeWebServices.pas`, `pcnDistDFeInt.pas`). O cliente emite `<nfeDistDFeInteresse><nfeDadosMsg>` e devolve o XML UTF-8 descompactado de cada `docZip` sem modelagem tipada do conteúdo interno.
- A lista de serviços e endpoints é publicada no [Portal Nacional da NF-e](https://www.nfe.fazenda.gov.br/portal/WebServices.aspx?AspxAutoDetectCookieSupport=1) e varia por UF, autorizador, serviço e ambiente. A crate exige configuração explícita e não mantém catálogo embutido.

## Como reproduzir

Na raiz do workspace:

```sh
cargo test -p acbr-dfe
cargo fmt --all -- --check
git diff --check
```

Os testes de cancelamento e inutilização usam apenas fixtures e servidor HTTPS em loopback. Nenhuma nota real é enviada. A validação XSD e a assinatura independente são offline.

## Lacunas prioritárias

1. Ampliar grupos e validações NF-e alinhados às notas técnicas/XSD vigentes, incluindo novos leiautes fiscais.
2. Completar modelos de resposta e validar `retEnvEvento` pelo XSD aplicável; ampliar a interpretação estruturada de `retInutNFe`.
3. Adicionar CC-e e outros eventos que sejam aplicáveis ao contribuinte, cada qual com contrato oficial, XSD e parser próprios.
4. Criar catálogo versionado de endpoints por serviço/UF/ambiente, com atualização rastreável a fonte oficial.
5. Desenvolver retries idempotentes e contingência; validar cadeia, validade e revogação do A1; homologar com certificados e documentos de teste autorizados pelo responsável.

Referências de contrato: [MOC 7.0](https://www.nfe.fazenda.gov.br/portal/listaConteudo.aspx?tipoConteudo=ndIjl+iEFdE%3D), [NT 2016.002](https://www.nfe.fazenda.gov.br/portal/exibirArquivo.aspx?AspxAutoDetectCookieSupport=1&conteudo=mqf2EDdt9Ug%3D#page=13), [NT 2023.002 v1.02](https://www.nfe.fazenda.gov.br/portal/listaConteudo.aspx?AspxAutoDetectCookieSupport=1&tipoConteudo=04BIflQt1aY%3D).
