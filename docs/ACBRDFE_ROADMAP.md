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
- [x] Implementar registro de cancelamento (`envEvento`, evento 110111) com `infEvento` assinado por A1, validação dos dados essenciais e leitura do resultado `retEnvEvento/retEvento/infEvento`.
- [ ] Inutilização não exposta como operação: a NT 2023.002 v1.02 publicada em 27/10/2026 anuncia eliminação dos serviços de inutilização; não foi implementado envio legado. Reavaliar apenas se nova NT oficial estabelecer serviço substituto ou cronograma de transição aplicável.
- [x] Interpretar `retEnviNFe`, `retConsReciNFe`, `retConsSitNFe`, `infProt` e SOAP Fault em resultado estruturado, limitando tamanho e texto e conferindo namespace e ambiente retornado.
- [x] Interpretar resultado básico do evento (`retEnvEvento/retEvento/infEvento`); o extrator expõe status, motivo, chave e protocolo quando presentes.
- [ ] Implementar configuração/registro versionado de endpoints por UF, autorizador, serviço e ambiente; a aplicação deve consultar as listas oficiais vigentes.
- [ ] Completar os campos de protocolo e os códigos/motivos de rejeição e cobrir variantes de todas as UFs/autorizadores; adicionar eventos além do cancelamento, status, cadastro e distribuição.
- [ ] Implementar política explícita de retry/idempotência e fluxos de contingência; erros de transporte permanecem genéricos, sem ecoar payload ou credenciais.
- [x] Testar SOAP 1.2/mTLS com certificado de teste em servidor HTTPS local e validação XSD offline.
- [ ] Ampliar contratos de resposta para UFs/autorizadores e homologar em ambiente SEFAZ.

O transporte e as operações locais estão implementados, mas não houve conexão à SEFAZ nem envio de documento real. A fase não está completa: o chamador fornece endpoint oficial do autorizador/serviço/ambiente; os resultados são parciais e não substituem interpretação integral do protocolo fiscal. A validação XSD foi executada para fixtures da crate, não para todo o leiaute NF-e ou evento. Ainda não há validação de cadeia, validade, revogação ou OIDs ICP-Brasil do certificado A1.

O Portal Nacional publicou a NT 2023.002 v1.02 em 27/10/2026 com a descrição de eliminação da autorização assíncrona e dos serviços de inutilização. Como não encontrei no aviso oficial consultado um cronograma detalhado aplicável a cada autorizador/UF, esta crate não assume uma data uniforme e não oferece a operação de inutilização. A autorização assíncrona permanece no cliente legado por compatibilidade do contrato, mas não deve ser escolhida sem confirmar a disponibilidade oficial do ambiente.

## Referência

Manual de Orientação do Contribuinte — MOC versão 7.0 e anexos de leiaute/regra de validação, publicados no [Portal Nacional da NF-e](https://www.nfe.fazenda.gov.br/portal/listaConteudo.aspx?tipoConteudo=ndIjl+iEFdE%3D). Antes de liberar funcionalidades fiscais, confirmar a versão dos esquemas XSD e notas técnicas adotadas pelos serviços nacionais/estaduais.

Referências operacionais oficiais consultadas em 2026-12-01: [MOC 7.0, seção 5.9 — cancelamento 110111 e nProt de 15 dígitos](https://www.nfe.fazenda.gov.br/portal/exibirArquivo.aspx?AspxAutoDetectCookieSupport=1&conteudo=LrBx7WT9PuA%3D#page=105), [NT 2016.002 — serviços, métodos e parâmetros `nfeDadosMsg`/`nfeResultMsg`](https://www.nfe.fazenda.gov.br/portal/exibirArquivo.aspx?AspxAutoDetectCookieSupport=1&conteudo=mqf2EDdt9Ug%3D#page=13), [NT 2023.002 v1.02 — publicação oficial e alterações vigentes](https://www.nfe.fazenda.gov.br/portal/listaConteudo.aspx?AspxAutoDetectCookieSupport=1&tipoConteudo=04BIflQt1aY%3D), [Portal Nacional — URLs oficiais por serviço/UF](https://www.nfe.fazenda.gov.br/portal/WebServices.aspx?AspxAutoDetectCookieSupport=1), [Portal SVRS — serviços por UF/ambiente](https://dfe-portal.svrs.rs.gov.br/NFE/Servicos), [SEFAZ-SP — URLs dos Web Services](https://portal.fazenda.sp.gov.br/servicos/nfe/Paginas/URL-WEBSERVICES.aspx), [SEFAZ-PR — endpoints NF-e 4.00](https://sped.fazenda.pr.gov.br/NFe/Pagina/Enderecos-dos-ambientes-de-homologacao-e-producao-Versao-400) e o fluxo Pascal [TACBrNFe.Cancelamento/EnviarEvento em ACBrNFe.pas](https://github.com/frones/ACBr/blob/master/Fontes/ACBrDFe/ACBrNFe/ACBrNFe.pas). A cópia trunk2 não está configurada como remote local; a comparação não é de revisão imutável. Os endpoints são variáveis; não foram embutidos como defaults.

## XSD, assinatura independente e reprodução local

O caso de serialização do teste é validado offline contra o pacote oficial espelhado PL_010h_v1.03; a origem, commit do espelho e hashes SHA-256 estão em [crates/acbr-dfe/tests/schemas/PL_010h_v1.03/README.md](../crates/acbr-dfe/tests/schemas/PL_010h_v1.03/README.md). A verificação de assinatura usa uma segunda implementação (Windows: .NET SignedXml; Linux: xmlsec1). A suíte instala libxml2-utils e xmlsec1 em Ubuntu; no Windows usa Windows PowerShell e os validadores .NET.

Reprodução: cargo test -p acbr-dfe. Casos negativos incluem XML com modelo inválido, assinatura alterada, SOAP com namespace incorreto/Fault, ambiente divergente, senha PKCS#12 incorreta. O teste HTTPS usa apenas fixtures autoassinadas descartáveis e não acessa a rede externa.

Limites: a validação XSD é só para o XML gerado por fixtures existentes, não para todo grupo fiscal/variante NF-e nem prova regras de negócio ou aceite. O pacote é uma cópia local identificada por hashes e versão; confirme no catálogo oficial antes de atualizar. Testes locais não substituem homologação SEFAZ, confiança/cadeia ICP-Brasil, validade/revogação do A1, nem garantem endpoint real.
