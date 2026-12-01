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
- [ ] Adicionar validação por XSD oficial e comparar arquivos de referência do ACBr Pascal.

### Fase 2 — Assinatura XMLDSig (integração PKCS#12 disponível)

- [x] Implementar C14N 1.0 sem comentários para `infNFe` e `SignedInfo`, digest SHA-1 em Base64 e assinatura RSA-SHA1 envelopada.
- [x] Incluir `KeyInfo/X509Data/X509Certificate`, validar que o certificado X.509 DER corresponde à chave RSA e verificar a assinatura em teste automatizado.
- [x] Ler contêiner A1 `.pfx/.p12` PKCS#12 com senha em memória para identidade TLS e assinar NF-e diretamente com a chave/certificado extraídos; erros não incluem senha ou conteúdo do certificado.
- [ ] Validar validade, cadeia e revogação do certificado; validar o XML assinado contra os XSD oficiais e homologar com SEFAZ.

> RSA-SHA1 foi incluído por compatibilidade com o perfil XMLDSig legado indicado para NF-e. Ele é obsoleto para novos protocolos; não reutilize esta rotina fora da integração fiscal compatível.

### Fase 3 — WebServices SEFAZ (operações iniciais implementadas; sem homologação)

- [x] Transporte SOAP 1.2 via mTLS com TLS mínimo 1.2, timeout configurável, sem redirecionamento e tamanho máximo de resposta.
- [x] Exigir ambiente e URL HTTPS explicitamente; não há fallback de endpoint nem seleção implícita. Namespace e ação são definidos pelas operações suportadas.
- [x] Implementar autorização de lote (`enviNFe`, 1–50 documentos; síncrono limitado a 1), retorno de autorização (`consReciNFe`) e consulta de protocolo (`consSitNFe`), assinando as NF-e do lote com A1.
- [x] Interpretar `retEnviNFe`, `retConsReciNFe`, `retConsSitNFe`, `infProt` e SOAP Fault em resultado estruturado, limitando tamanho e texto e conferindo namespace e ambiente retornado.
- [ ] Implementar configuração/registro versionado de endpoints por UF, autorizador, serviço e ambiente; a aplicação deve consultar as listas oficiais vigentes.
- [ ] Completar os campos de protocolo e os códigos/motivos de rejeição e cobrir variantes de todas as UFs/autorizadores; adicionar inutilização, eventos, status, cadastro e distribuição.
- [ ] Implementar política explícita de retry/idempotência e fluxos de contingência; erros de transporte permanecem genéricos, sem ecoar payload ou credenciais.
- [ ] Criar testes de contrato e homologar em ambiente de homologação das SEFAZ.

O transporte e as operações locais estão implementados, mas não houve conexão a SEFAZ nem envio de nota real. A fase não está completa: o chamador precisa fornecer o endpoint oficial correspondente ao autorizador, serviço e ambiente; os resultados representam apenas os campos cobertos e não substituem a interpretação completa do protocolo fiscal. O XML ainda precisa de validação XSD e homologação. O transporte não valida a cadeia, validade, revogação ou OIDs ICP-Brasil do certificado A1.

## Referência

Manual de Orientação do Contribuinte — MOC versão 7.0 e anexos de leiaute/regra de validação, publicados no [Portal Nacional da NF-e](https://www.nfe.fazenda.gov.br/portal/listaConteudo.aspx?tipoConteudo=ndIjl+iEFdE%3D). Antes de liberar funcionalidades fiscais, confirmar a versão dos esquemas XSD e notas técnicas adotadas pelos serviços nacionais/estaduais.

Referências operacionais oficiais consultadas em 2026-11-30: [MOC 7.0 (TLS 1.2+ e SOAP 1.2)](https://www.nfe.fazenda.gov.br/portal/exibirArquivo.aspx?AspxAutoDetectCookieSupport=1&conteudo=LrBx7WT9PuA%3D#page=52), [NT 2016.002 (serviços, métodos e parâmetros `nfeDadosMsg`/`nfeResultMsg`)](https://www.nfe.fazenda.gov.br/portal/exibirArquivo.aspx?AspxAutoDetectCookieSupport=1&conteudo=mqf2EDdt9Ug%3D#page=13), [Portal Nacional — URLs oficiais por serviço/UF](https://www.nfe.fazenda.gov.br/portal/WebServices.aspx?AspxAutoDetectCookieSupport=1), [Portal SVRS — serviços por UF/ambiente](https://dfe-portal.svrs.rs.gov.br/NFE/Servicos), [SEFAZ-SP — URLs dos Web Services](https://portal.fazenda.sp.gov.br/servicos/nfe/Paginas/URL-WEBSERVICES.aspx) e [SEFAZ-PR — endpoints NF-e 4.00](https://sped.fazenda.pr.gov.br/NFe/Pagina/Enderecos-dos-ambientes-de-homologacao-e-producao-Versao-400). Os endpoints são variáveis; não foram embutidos como defaults.
