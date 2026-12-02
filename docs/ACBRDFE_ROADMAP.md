# Roadmap de migração do ACBrDFe

## Escopo inicial: NF-e 4.00, modelo 55

A crate `acbr-dfe` oferece tipos de domínio e serialização determinística do XML da NF-e 4.00. O recorte implementado contempla identificação, emitente, destinatário, itens/produtos, grupos de ICMS/PIS/COFINS, totalizadores, transporte/volumes, cobrança (`fat` e `dup`), pagamentos e informações adicionais (`infAdFisco`/`infCpl`). A chave de acesso é gerada pelos utilitários existentes e validada antes da serialização; valores fiscais usam decimal exato, sem `f64`.

O XML segue a ordem de elementos do leiaute NF-e 4.00 e declara o namespace oficial `http://www.portalfiscal.inf.br/nfe`. Esta primeira versão implementa somente os grupos/modelos tipados expressamente cobertos na crate; não representa ainda todos os grupos opcionais, exceções ou regras de validação do MOC 7.00 e dos esquemas XSD vigentes.

## Fases

### Fase 1 — Modelagem e XML (base implementada)

- [x] Tipos base para IDE, emitente, destinatário, endereço, produtos, itens, impostos ICMS/PIS/COFINS, totalizadores, transporte, volumes e pagamentos.
- [x] Chave de 44 dígitos e DV integrados aos utilitários existentes.
- [x] Serializador XML ordenado, escapando caracteres de conteúdo e com formatação decimal estável.
- [x] Grupos `cobr/fat/dup` e `infAdic`, na ordem `transp`, `cobr`, `pag`, `infAdic`.
- [ ] Completar os grupos e variantes do leiaute por MOC/XSD e ampliar as validações de domínio e consistência tributária.
- [x] Validar a fixture NF-e gerada contra o pacote NF-e 4.00 PL_010h v1.03, com hashes e proveniência fixados.
- [ ] Completar validação XSD para todos os grupos e variantes fiscais e comparar saídas Pascal.

### Fase 2 — Assinatura XMLDSig (integração PKCS#12 disponível)

- [x] Implementar C14N 1.0 sem comentários para `infNFe` e `SignedInfo`, digest SHA-1 em Base64 e assinatura RSA-SHA1 envelopada.
- [x] Incluir `KeyInfo/X509Data/X509Certificate`, validar que o certificado X.509 DER corresponde à chave RSA e verificar a assinatura em teste automatizado.
- [x] Ler contêiner A1 `.pfx/.p12` PKCS#12 com senha em memória para identidade TLS e assinar NF-e diretamente com a chave/certificado extraídos; erros não incluem senha ou conteúdo do certificado.
- [x] Verificar independentemente XMLDSig com SignedXml no Windows e xmlsec1 no Linux; o conteúdo adulterado é rejeitado.
- [ ] Validar validade, cadeia e revogação do certificado e homologar o XML assinado com SEFAZ.

> RSA-SHA1 foi incluído por compatibilidade com o perfil XMLDSig legado indicado para NF-e. Ele é obsoleto para novos protocolos; não reutilize esta rotina fora da integração fiscal compatível.

### Fase 3 — WebServices SEFAZ (operações tipadas parciais; sem homologação)

- [x] Transporte SOAP 1.2 via mTLS com TLS mínimo 1.2, timeout configurável, sem redirecionamento e tamanho máximo de resposta.
- [x] Exigir ambiente e URL HTTPS explicitamente; não há fallback de endpoint nem seleção implícita. Namespace e ação são definidos pelas operações suportadas.
- [x] Implementar autorização de lote (`enviNFe`, 1–50 documentos; síncrono limitado a 1), retorno de autorização (`consReciNFe`) e consulta de protocolo (`consSitNFe`), assinando as NF-e do lote com A1.
- [x] Implementar consulta de status do serviço (`NFeStatusServico4`, `nfeStatusServicoNF`) com `NfeServiceStatusQuery`, validação estrita de `retConsStatServ` (`NfeServiceStatusResult`) e testes contra XSD oficiais SVRS/PRNFE em servidor mTLS local.
- [x] Implementar consulta de cadastro (`CadConsultaCadastro4`, `consultaCadastro`, leiaute `2.00`) com `NfeRegistrationQuery`, suporte a CNPJ numérico/alfanumérico, validação estrita de `retConsCad` (`NfeRegistrationResult`) e testes contra XSD oficiais de `PL_010d_v1.03` em servidor mTLS local.
- [x] Implementar distribuição de DF-e (`NFeDistribuicaoDFe`, `nfeDistDFeInteresse`, leiaute `1.01`) com `NfeDistDfeQuery` (`distNSU`, `consNSU`, `consChNFe`), validação estrita de `retDistDFeInt`, descompactação GZip/Base64 limitada em tamanho de `docZip`, parser tipado (`NfeDistDfePayload`) para `resNFe_v1.01`, `resEvento_v1.01`, `procEventoNFe_v1.00` e `procNFe_v4.00`, e testes contra XSD oficiais (`DistribuicaoDFe_NFe_v1.04`, `Evento_NFe_PL_010d_v1.03` e `PL_010h_v1.03`) em servidor mTLS local.
- [x] Implementar catálogo versionado de endpoints (`SefazEndpointCatalog`, versão `2026-12-02`) por UF/autorizador e Ambiente Nacional (`AN`), preservando seleção explícita de modelo fiscal (`Nfe`/`Nfce`), serviço, ambiente e roteamento (`Normal`/`ContingencySvc`) e rejeitando lacunas/divergências com `NfeError::UnsupportedSefazEndpoint`.
- [x] Implementar registro de cancelamento (`envEvento`, evento 110111) com `infEvento` assinado por A1, validação dos dados essenciais e leitura do resultado `retEnvEvento/retEvento/infEvento`.
- [x] Implementar Carta de Correção Eletrônica (`envEvento`, evento `110110`, `NfeCorrectionLetter`), Manifestação do Destinatário (`210200`, `210210`, `210220`, `210240`, `NfeRecipientManifestation`, `cOrgao = 91` AN) e parser estrito `retEnvEvento` (`NfeEventBatchResult`) com validação contra XSD oficiais (`Evento_CCe_PL_v1.01`, `Evento_Manifestacao_PL_v1.01` e `Evento_NFe_PL_010d_v1.03`).
- [x] Implementar inutilização síncrona (`NFeInutilizacao4`, método `nfeInutilizacaoNF`) para modelos 55/65; assinar `infInut`, verificar faixa até 10.000 e interpretar status/motivo/protocolo em `retInutNFe`.
- [x] Validar requisição, resposta e documento processado de inutilização contra XSD de leiaute 4.00; cobrir CNPJ alfanumérico conforme NT 2026.004 e assinatura independente em servidor mTLS local. Proveniência/limites do leiaute PL_010d v1.03 e wrappers locais estão no README da fixture.
- [ ] Mapear a disponibilidade operacional da inutilização por autorizador, ambiente e UF antes de transmitir; o MOC vigente lista eliminação dos serviços até 01/02/2027.
- [x] Interpretar `retEnviNFe`, `retConsReciNFe`, `retConsSitNFe`, `retInutNFe`, `infProt` e SOAP Fault em resultados estruturados completos (`NfeAuthorizationResult`, `NfeAuthorizationReturnResult`, `NfeProtocolQueryResult`, `NfeInutilizationResult`), validados contra XSD oficiais fixados (`PL_010h_v1.03`, `Situacao_NFe_PL_010d_v1.03`, `Inutilizacao_NFe_v4.00`) em servidor mTLS local.
- [x] Validar `detEvento`, `evento` e `envEvento` do cancelamento 110111 com XSD oficiais e verificar a assinatura dentro do SOAP em teste local.
- [x] Interpretar integralmente `retEnvEvento` v1.00 (`NfeEventBatchResult`, `NfeEventItemResult`) com validação estrutural/lexical fiel a `retEnvEvento_v1.00.xsd`.
- [ ] Cobrir variantes específicas de UFs/autorizadores (inclusive o envelope de MT em `CadConsultaCadastro4` e desserialização completa dos grupos de `<NFe>` em `procNFe`), adicionar eventos além de cancelamento/CC-e/manifestação (EPEC, Pedido de Prorrogação, Ator Interessado, Comprovante de Entrega, RTC) e completar homologação de `AN`/`SVC`/`MA` e mapa estadual NFC-e → SVRS no catálogo quando confirmado em fonte oficial.
- [ ] Implementar política explícita de retry/idempotência e fluxos de contingência; erros de transporte permanecem genéricos, sem ecoar payload ou credenciais.
- [x] Testar SOAP 1.2/mTLS com certificado de teste em servidor HTTPS local e validação XSD offline.
- [ ] Ampliar contratos de resposta para UFs/autorizadores e homologar em ambiente SEFAZ.

O transporte e as operações locais estão implementados, mas não houve conexão à SEFAZ nem envio de documento real. A fase não está completa: o chamador fornece endpoint oficial do autorizador/serviço/ambiente; os resultados são parciais e não substituem interpretação integral do protocolo fiscal. A validação XSD foi executada para fixtures da crate, não para todo o leiaute NF-e ou evento. Ainda não há validação de cadeia, validade, revogação ou OIDs ICP-Brasil do certificado A1.

O histórico de implantação do MOC consultado em 2026-12-01 registra a eliminação dos serviços de inutilização até 01/02/2027, mas não confirma a situação de cada UF/autorizador nem homologação ou produção. Confirme o estado do serviço e endpoint oficial para o ambiente escolhido antes de transmitir. [MOC — NFeInutilização](https://moc.sped.fazenda.pr.gov.br/NFe_NFCe/NFeInutilizacao.html), [histórico de implantação](https://moc.sped.fazenda.pr.gov.br/NFe_NFCe/HistoricoDeImpla.html).

## Referência

Manual de Orientação do Contribuinte — MOC versão 7.0 e anexos de leiaute/regra de validação, publicados no [Portal Nacional da NF-e](https://www.nfe.fazenda.gov.br/portal/listaConteudo.aspx?tipoConteudo=ndIjl+iEFdE%3D). Antes de liberar funcionalidades fiscais, confirmar a versão dos esquemas XSD e notas técnicas adotadas pelos serviços nacionais/estaduais.

Referências operacionais oficiais consultadas em 2026-12-01: [MOC 7.0, seção 5.9 — cancelamento 110111 e nProt de 15 dígitos](https://www.nfe.fazenda.gov.br/portal/exibirArquivo.aspx?AspxAutoDetectCookieSupport=1&conteudo=LrBx7WT9PuA%3D#page=105), [NT 2016.002 — serviços, métodos e parâmetros `nfeDadosMsg`/`nfeResultMsg`](https://www.nfe.fazenda.gov.br/portal/exibirArquivo.aspx?AspxAutoDetectCookieSupport=1&conteudo=mqf2EDdt9Ug%3D#page=13), [NT 2023.002 v1.02 — publicação oficial e alterações vigentes](https://www.nfe.fazenda.gov.br/portal/listaConteudo.aspx?AspxAutoDetectCookieSupport=1&tipoConteudo=04BIflQt1aY%3D), [Portal Nacional — URLs oficiais por serviço/UF](https://www.nfe.fazenda.gov.br/portal/WebServices.aspx?AspxAutoDetectCookieSupport=1), [Portal SVRS — serviços por UF/ambiente](https://dfe-portal.svrs.rs.gov.br/NFE/Servicos), [SEFAZ-SP — URLs dos Web Services](https://portal.fazenda.sp.gov.br/servicos/nfe/Paginas/URL-WEBSERVICES.aspx), [SEFAZ-PR — endpoints NF-e 4.00](https://sped.fazenda.pr.gov.br/NFe/Pagina/Enderecos-dos-ambientes-de-homologacao-e-producao-Versao-400) e o fluxo Pascal [TACBrNFe.Cancelamento/EnviarEvento em ACBrNFe.pas](https://github.com/frones/ACBr/blob/master/Fontes/ACBrDFe/ACBrNFe/ACBrNFe.pas). A cópia trunk2 não está configurada como remote local; a comparação não é de revisão imutável. Os endpoints são variáveis; não foram embutidos como defaults.

## XSD, assinatura independente e reprodução local

O caso de serialização do teste é validado offline contra o pacote oficial espelhado PL_010h_v1.03; a origem, commit do espelho e hashes SHA-256 estão em [crates/acbr-dfe/tests/schemas/PL_010h_v1.03/README.md](../crates/acbr-dfe/tests/schemas/PL_010h_v1.03/README.md). A verificação de assinatura usa uma segunda implementação (Windows: .NET SignedXml; Linux: xmlsec1). A suíte instala libxml2-utils e xmlsec1 em Ubuntu; no Windows usa Windows PowerShell e os validadores .NET.

Reprodução: cargo test -p acbr-dfe. Casos negativos incluem XML com modelo inválido, assinatura alterada, SOAP com namespace incorreto/Fault, ambiente divergente, senha PKCS#12 incorreta. O teste HTTPS usa apenas fixtures autoassinadas descartáveis e não acessa a rede externa.

A validação XSD cobre as amostras de NF-e e o XML de entrada do evento 110111 enviado ao servidor local. Consulte a [proveniência dos esquemas de cancelamento](../crates/acbr-dfe/tests/schemas/Evento_Canc_PL_v1.01/README.md). O XSD de retorno, a cobertura de variantes fiscais, as regras de negócio, a confiança ICP-Brasil e a homologação SEFAZ seguem pendentes.
