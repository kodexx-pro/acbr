# Revisão do port ACBrDFeUtil

## NF-e 4.00: certificado A1 e transporte SEFAZ

Na revisão atual, `acbr-dfe` também inclui o recorte de domínio/XML NF-e 4.00 descrito em [ACBRDFE_ROADMAP.md](ACBRDFE_ROADMAP.md), assinatura XMLDSig e operações iniciais de serviço:

- Leitura em memória de PKCS#12 A1 (`.pfx/.p12`) para identidade mTLS e para assinar NF-e; a senha é usada apenas durante a importação, não é retida e erros não mostram detalhes do segredo. O helper de arquivo limita o tamanho e rejeita symlinks detectados.
- Cliente de transporte SOAP 1.2, mTLS, TLS mínimo 1.2, timeout limitado e redirecionamentos desativados para não encaminhar a identidade a outro host.
- Operações de autorização de lote, retorno do recibo, consulta de protocolo, consulta de status do serviço (`NFeStatusServico4`, método `nfeStatusServicoNF`), consulta de cadastro (`CadConsultaCadastro4`, método `consultaCadastro`, leiaute `2.00`) e distribuição de DF-e (`NFeDistribuicaoDFe`, método `nfeDistDFeInteresse`, leiaute `1.01`), com payloads e ações/namespaces dos WSDL publicados. O lote assíncrono limita-se a 50 notas; o síncrono exige exatamente uma. A chave privada A1 assina documentos antes da autorização; consulta de status, consulta de cadastro e distribuição de DF-e (incluindo descompactação GZip/Base64 de `docZip`) validam entrada e retorno contra XSD oficiais em servidor mTLS local.
- Os eventos de cancelamento (`110111`), Carta de Correção Eletrônica (`110110`) e Manifestação do Destinatário (`210200`, `210210`, `210220`, `210240`) assinam `infEvento` e passam por validação dos esquemas de detalhe, evento assinado, lote `envEvento` e retorno `retEnvEvento_v1.00.xsd` (`PL_010d_v1.03`), além de verificação independente da assinatura dentro do SOAP em servidor mTLS local. O parser tipado `parse_event_reception` valida até 20 itens `retEvento/infEvento`, ordem/namespaces XSD, `cOrgao` (`11..53`, `90`, `91`, `92`), `dhRegEvento`, `nProt` (`15` ou `17` dígitos) e ambiente.
- Inutilização (`NFeInutilizacao4`) modela modelo 55/65, UF, ano, CNPJ numérico ou alfanumérico com DV, série, faixa e justificativa; aplica faixa máxima de 10.000, monta `infInut`, assina com A1, envia por SOAP/mTLS e lê status/motivo/protocolo de `retInutNFe`. Teste local valida solicitação, retorno e documento processado contra XSD fixados e confere assinatura independente. Proveniência/limites constam no README da fixture. O MOC online mantém a descrição síncrona e lista cronograma de eliminação até 01/02/2027; disponibilidade de cada autorizador/ambiente não foi consultada nem comprovada.
- Parsing de respostas SOAP em resultado estruturado: recibo, status/motivo resumidos, chave e protocolo sob `infProt`, ou SOAP Fault. O parser verifica o envelope SOAP 1.2, namespaces do leiaute, tamanho máximo e ambiente retornado; erros não incluem resposta bruta.
- A seleção exige `SefazEnvironment` e URL HTTPS explícitos; o endpoint deve corresponder ao serviço, UF/autorizador e ambiente escolhidos pelo chamador. Redirecionamentos são desativados e nenhuma URL é implicitamente escolhida.
- Testes usam identidade e senha fictícias. Cobrem importação PKCS#12, assinatura A1, XSD PL_010h v1.03 e leiaute de inutilização PL_010d v1.03 com identificador CNPJ alfanumérico, verificação XMLDSig independente e SOAP 1.2/mTLS em HTTPS local. Incluem cenários negativos; nenhuma conexão à SEFAZ ou nota real.

Limites: as operações tipadas cobrem autorização, retorno, consulta de protocolo, consulta de status, consulta de cadastro, distribuição de DF-e, eventos (`110111`, `110110`, `210200`–`210240`) e inutilização, com extração parcial nos retornos além de `retConsStatServ`, `retConsCad`, `retDistDFeInt` e `retEnvEvento`. Não há envio em lote múltiplo para eventos, interpretação de outros eventos (EPEC, Prorrogação, RTC etc.), retries, controle do intervalo mínimo de 3 minutos em `NFeStatusServico4`, controle de consumo indevido (`656`) em `NFeDistribuicaoDFe`, envelope específico de MT em `CadConsultaCadastro4` ou contingência; endpoints são fornecidos explicitamente pelo chamador, sem catálogo versionado. A importação não valida cadeia, validade, revogação ou EKU/OIDs ICP-Brasil (inclusive OID `2.16.76.1.3.3`). XSD valida somente a estrutura de fixtures; não cobre todos os grupos e regras. Não houve homologação ou conexão SEFAZ. Fontes oficiais: [MOC 7.0](https://www.nfe.fazenda.gov.br/portal/exibirArquivo.aspx?AspxAutoDetectCookieSupport=1&conteudo=LrBx7WT9PuA%3D#page=52), [NT 2016.002](https://www.nfe.fazenda.gov.br/portal/exibirArquivo.aspx?AspxAutoDetectCookieSupport=1&conteudo=mqf2EDdt9Ug%3D#page=13), [NT 2023.002 v1.02](https://www.nfe.fazenda.gov.br/portal/listaConteudo.aspx?AspxAutoDetectCookieSupport=1&tipoConteudo=04BIflQt1aY%3D), [MOC — status do serviço](https://moc.sped.fazenda.pr.gov.br/NFe_NFCe/NFeStatusServico.html), [MOC — consulta cadastro](https://moc.sped.fazenda.pr.gov.br/NFe_NFCe/NFeConsultaCadastro.html), [MOC — distribuição de DF-e](https://moc.sped.fazenda.pr.gov.br/NFe_NFCe/NFeDistribuicaoDFe.html), [MOC — eventos parte geral](https://moc.sped.fazenda.pr.gov.br/NFe_NFCe/NFe_NFCe/RecepcaoEventoGeral.html), [MOC — CC-e](https://moc.sped.fazenda.pr.gov.br/NFe_NFCe/NFe_NFCe/RecepcaoEventoCartaCorrecao.html), [MOC — manifestação do destinatário](https://moc.sped.fazenda.pr.gov.br/NFe_NFCe/NFe_NFCe/RecepcaoEventoManifestacao.html), [MOC — inutilização](https://moc.sped.fazenda.pr.gov.br/NFe_NFCe/NFeInutilizacao.html), [histórico de implantação](https://moc.sped.fazenda.pr.gov.br/NFe_NFCe/HistoricoDeImpla.html) e [Portal Nacional — endpoints](https://www.nfe.fazenda.gov.br/portal/WebServices.aspx?AspxAutoDetectCookieSupport=1).

Fonte principal: `Fontes/ACBrDFe/ACBrDFeUtil.pas`, SVN r49417, com dependências ACBrUtil/ACBrValidador da revisão r49422.

## Cobertura implementada

- Formatação de número fiscal e chave de acesso; geração do código numérico e da chave a partir dos campos normalizados.
- Dígitos de chave e município; validação de UF/município, código de país, serviços, modelo, AAMM e municípios com exceção histórica.
- Validação de DIDSI, DIRE, RE, Drawback, SUFRAMA, RECOPI, NVE, CPF/CNPJ/IE/ISUF/GTIN, chave, protocolo e recibo.
- Extração de modelo, UF, documento, série, número, código, tipo de emissão e dígito; busca de chave/protocolo/recibo em mensagens.
- Hash CSRT e hash de dados/arquivo com SHA-1 + Base64.
- Consulta de municípios a partir do arquivo `ACBrIBGE.txt` entregue pelo consumidor.
- Detecção lexical de assinatura, URI XML e extração do grupo DFe.

## Diferenças e limites conhecidos

- As APIs retornam `Option`/`Result`/`bool` e usam strings UTF-8; elas não reproduzem classes, exceções nem ABI do Delphi.
- `gerar_chave_acesso` recebe `AAMM`; `gerar_chave_acesso_datetime` deriva o período de um `TDateTime` numérico. Código `0`/`-1` aciona geração pseudoaleatória sob `std`; valores `<= -2` mantêm o código zerado, como no Pascal. A conversão usa o mesmo offset de UF sem alterar a data.
- `TabelaIbge` precisa receber o conteúdo de uma tabela compatível com `ACBrIBGE.txt`; a crate não embute uma cópia mutável dos dados de municípios.
- `obter_dfe_xml` e `encontrar_uri` são operações textuais, não parser XML com namespace/C14N. Não use esses helpers para validar assinaturas XML.
- `signature_element()` no helper portado continua reproduzindo o retorno vazio da rotina Pascal de referência. A assinatura XMLDSig da NF-e é uma implementação separada no módulo `nfe::signature`; isso não altera a compatibilidade daquele helper lexical.
- `DataHoraTimeZoneModoDeteccao` recebe `TACBrDFe` no Pascal; o Rust oferece uma adaptação que recebe `TimeZoneConf` e o offset local explicitamente, sem depender das classes do componente.
- Hashes e validações foram comparados com algoritmos da fonte e têm testes locais; ainda falta executar uma suíte diferencial contra FPCUnit para todo o corpus da unit.

## Testes executados

Os testes Rust exercitam chaves, dígitos, validações, hash CSRT/dados, XML lexical e carregamento da tabela IBGE. Isso não comprova paridade integral em todos os documentos fiscais nem homologação SEFAZ. O CI da branch verifica Linux e Windows após o push.

### Evidência automatizada independente (2026-11-30)

- XSD da NF-e e do cancelamento 110111. Os pacotes fixados `PL_010h_v1.03` e `Evento_Canc_PL_v1.01` têm proveniência e SHA-256 registrados no diretório `crates/acbr-dfe/tests/schemas/`.
- XMLDSig: verificação fora do código que assina: SignedXml.CheckSignature(cert, true) no Windows ou xmlsec1 --verify no Linux; o teste também altera o conteúdo assinado e espera rejeição.
- SOAP/mTLS: servidor local requer certificado cliente e retorna fixture SOAP 1.2. Não há endpoint externo nos testes; certificados de fixture são exclusivos de teste.

Reproduzir com cargo test -p acbr-dfe. No Ubuntu, CI instala libxml2-utils e xmlsec1; no Windows, os testes independentes usam Windows PowerShell/.NET. A compilação local Windows foi tentada, mas o build openssl vendorizado falhou antes da compilação Rust porque perl não está disponível no PATH; o workflow agora provisiona Perl e deve confirmar o resultado em runner Windows. Não afirmar conformidade fiscal total: tipos NF-e e cobertura de XSD permanecem parciais; XML Schema não executa as regras dinâmicas da SEFAZ.
