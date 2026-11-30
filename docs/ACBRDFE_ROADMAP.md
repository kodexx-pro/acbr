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

### Fase 2 — Assinatura XMLDSig (assinatura com PEM implementada; integração A1 em andamento)

- [x] Implementar C14N 1.0 sem comentários para `infNFe` e `SignedInfo`, digest SHA-1 em Base64 e assinatura RSA-SHA1 envelopada.
- [x] Incluir `KeyInfo/X509Data/X509Certificate`, validar que o certificado X.509 DER corresponde à chave RSA e verificar a assinatura em teste automatizado.
- [ ] Adicionar leitura segura de contêineres A1 `.pfx/.p12` protegidos por senha; atualmente a API recebe chave RSA PEM sem senha e certificado DER.
- [ ] Validar validade, cadeia e revogação do certificado; validar o XML assinado contra os XSD oficiais e homologar com SEFAZ.

> RSA-SHA1 foi incluído por compatibilidade com o perfil XMLDSig legado indicado para NF-e. Ele é obsoleto para novos protocolos; não reutilize esta rotina fora da integração fiscal compatível.

### Fase 3 — WebServices SEFAZ

- [ ] Implementar configuração por UF, ambiente e versão de serviço com endpoints oficiais atualizáveis.
- [ ] Criar clientes SOAP/TLS para autorização, consulta, inutilização, eventos e distribuição, começando por autorização síncrona/assíncrona.
- [ ] Tratar protocolos, recibos, rejeições, contingência, timeouts, retries e idempotência.
- [ ] Criar testes de contrato e homologar em ambiente de homologação das SEFAZ.

## Referência

Manual de Orientação do Contribuinte — MOC versão 7.0 e anexos de leiaute/regra de validação, publicados no [Portal Nacional da NF-e](https://www.nfe.fazenda.gov.br/portal/listaConteudo.aspx?tipoConteudo=ndIjl+iEFdE%3D). Antes de liberar funcionalidades fiscais, confirmar a versão dos esquemas XSD e notas técnicas adotadas pelos serviços nacionais/estaduais.
