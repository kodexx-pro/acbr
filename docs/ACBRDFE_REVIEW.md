# Revisão do port ACBrDFeUtil

## NF-e 4.00: certificado A1 e transporte SEFAZ

Na revisão atual, `acbr-dfe` também inclui o recorte de domínio/XML NF-e 4.00 descrito em [ACBRDFE_ROADMAP.md](ACBRDFE_ROADMAP.md), assinatura XMLDSig e operações iniciais de serviço:

- Leitura em memória de PKCS#12 A1 (`.pfx/.p12`) para identidade mTLS e para assinar NF-e; a senha é usada apenas durante a importação, não é retida e erros não mostram detalhes do segredo. O helper de arquivo limita o tamanho e rejeita symlinks detectados.
- Cliente de transporte SOAP 1.2, mTLS, TLS mínimo 1.2, timeout limitado e redirecionamentos desativados para não encaminhar a identidade a outro host.
- Operações de autorização de lote, retorno do recibo e consulta de protocolo, com payloads NF-e 4.00 e ações/namespaces dos WSDL publicados. O lote assíncrono limita-se a 50 notas; o síncrono exige exatamente uma. A chave privada A1 assina documentos antes da autorização.
- Parsing de respostas SOAP em resultado estruturado: recibo, status/motivo resumidos, chave e protocolo sob `infProt`, ou SOAP Fault. O parser verifica o envelope SOAP 1.2, namespaces do leiaute, tamanho máximo e ambiente retornado; erros não incluem resposta bruta.
- A seleção exige `SefazEnvironment` e URL HTTPS explícitos; o endpoint deve corresponder ao serviço, UF/autorizador e ambiente escolhidos pelo chamador. Redirecionamentos são desativados e nenhuma URL é implicitamente escolhida.
- Testes unitários usam identidade/senha fictícias e arquivos XML locais. Testam assinatura a partir do PKCS#12, senha errada/contêiner inválido, seleção de ambiente, payloads/envelopes, parsing das três respostas, SOAP Fault e namespace inválido. Nenhum teste abre conexão ou transmite XML.

Limites: as operações tipadas cobrem somente autorização, retorno de autorização e consulta de protocolo, com extração parcial dos campos; não há interpretação completa de todos os grupos/protocolos, tabelas de rejeição, retries ou contingência. Não há catálogo versionado de endpoints: consulte a relação oficial e passe uma URL por serviço e ambiente. A importação não valida cadeia, validade, revogação, EKU/OIDs ICP-Brasil; não houve validação XSD nem homologação SEFAZ. Não foi realizada conexão nem transmitida NF-e real. Fontes oficiais: [MOC 7.0](https://www.nfe.fazenda.gov.br/portal/exibirArquivo.aspx?AspxAutoDetectCookieSupport=1&conteudo=LrBx7WT9PuA%3D#page=52), [NT 2016.002](https://www.nfe.fazenda.gov.br/portal/exibirArquivo.aspx?AspxAutoDetectCookieSupport=1&conteudo=mqf2EDdt9Ug%3D#page=13) e [Portal Nacional — endpoints](https://www.nfe.fazenda.gov.br/portal/WebServices.aspx?AspxAutoDetectCookieSupport=1).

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
