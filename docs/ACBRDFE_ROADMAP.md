# Roadmap de migração do ACBrDFe

## Escopo inicial: NF-e 4.00, modelo 55

A crate `acbr-dfe` passa a oferecer tipos de domínio e serialização determinística do XML da NF-e 4.00. O primeiro recorte contempla identificação, emitente, destinatário, itens e produtos, grupos de ICMS/PIS/COFINS, totalizadores, transporte/volumes e pagamentos. A chave de acesso é gerada pelos utilitários já existentes na crate e validada antes da serialização; valores fiscais usam decimal exato, sem `f64`.

O XML segue a ordem de elementos do leiaute NF-e 4.00 e declara o namespace oficial `http://www.portalfiscal.inf.br/nfe`. Esta primeira versão implementa somente os grupos/modelos tipados expressamente cobertos na crate; não representa ainda todos os grupos opcionais, exceções ou regras de validação do MOC 7.00 e dos esquemas XSD vigentes.

## Fases

### Fase 1 — Modelagem e XML (em andamento)

- [x] Tipos base para IDE, emitente, destinatário, endereço, produtos, itens, impostos ICMS/PIS/COFINS, totalizadores, transporte, volumes e pagamentos.
- [x] Chave de 44 dígitos e DV integrados aos utilitários existentes.
- [x] Serializador XML ordenado, escapando caracteres de conteúdo e com formatação decimal estável.
- [ ] Completar os grupos e variantes do leiaute por MOC/XSD e ampliar as validações de domínio e consistência tributária.
- [ ] Adicionar validação por XSD oficial e comparar arquivos de referência do ACBr Pascal.

### Fase 2 — Assinatura Digital A1

- [ ] Definir abstrações para certificado A1 e armazenamento de chaves sem expor material secreto.
- [ ] Implementar assinatura XMLDSig envelopada no elemento `infNFe`, usando canonicalização e algoritmos exigidos pelo padrão fiscal vigente.
- [ ] Testar assinatura e verificação com certificados de teste, incluindo erros, cadeia e validade.
- [ ] Validar o XML assinado contra os XSD oficiais.

### Fase 3 — WebServices SEFAZ

- [ ] Implementar configuração por UF, ambiente e versão de serviço com endpoints oficiais atualizáveis.
- [ ] Criar clientes SOAP/TLS para autorização, consulta, inutilização, eventos e distribuição, começando por autorização síncrona/assíncrona.
- [ ] Tratar protocolos, recibos, rejeições, contingência, timeouts, retries e idempotência.
- [ ] Criar testes de contrato e homologar em ambiente de homologação das SEFAZ.

## Referência

Manual de Orientação do Contribuinte — MOC versão 7.0 e anexos de leiaute/regra de validação, publicados no [Portal Nacional da NF-e](https://www.nfe.fazenda.gov.br/portal/listaConteudo.aspx?tipoConteudo=ndIjl+iEFdE%3D). Antes de liberar funcionalidades fiscais, confirmar a versão dos esquemas XSD e notas técnicas adotadas pelos serviços nacionais/estaduais.
