# Revisão técnica final do ACBrBoleto

## Referência e alcance

Comparação com as units bancárias Pascal da branch upstream/trunk2; os últimos layouts do parser Caixa/Santander foram conferidos no snapshot 43569ea. A matriz enumera as 62 units bancárias e seus estados por escopo declarado.

A categoria portado no escopo declarado não afirma paridade completa da unit, da classe-base ACBr, nem homologação de produção. Há 10 units nessa categoria, 19 parciais e 33 sem regras bancárias específicas. A fábrica conhece as 62 entradas; 10 layouts são instanciáveis e os demais sem configuração resultam em UnsupportedLayout.

## Arquitetura e núcleo comum

- Estruturas de boleto e partes relacionadas, validação, cálculos FEBRABAN, fator de vencimento, módulos verificadores, código de barras e linha digitável.
- Trait BankLayout para validação e geração/validação de campos comuns; contrato Cnab400TitleRecords para serialização de detalhes de títulos.
- Registro/fábrica modular que cataloga as 62 units e instancia Itaú, Caixa, Santander, Sicoob, Sicredi, Banco do Brasil, Bradesco, Pense Bank, Unicred RS e Unicred SC.
- Cálculos de DV bancário implementados para Itaú, Sicoob e Sicredi. Layouts não configurados falham com UnsupportedLayout.

## CNAB 400

| Banco | Remessa entregue | Retorno entregue | Limites conhecidos |
|---|---|---|---|
| Banco do Brasil | Estruturas de remessa CNAB 400 disponíveis. | Parser específico de retorno CNAB 400; o parser comum também trata registros tipo 1 e 7. | Regras variam com convênio/carteira; validações, ocorrências e instruções não têm paridade total. |
| Bradesco | Arquivo completo CNAB 400 com header genérico herdado, detalhes e trailer; detalhes podem incluir Tipo 2 de instruções e Tipo 7 avalista conforme dados do título. | Parser comum com layout herdado do leitor genérico Pascal. | Arquivos estendidos de chave NF-e (444 colunas), variantes e regras de carteira adicionais precisam de validação/escopo próprio. |
| Itaú | Arquivo completo CNAB 400 com header bancário, detalhes Tipo 1/Tipo 2 de multa e trailer. | Parser comum conforme ACBrBancoItau. | Variações de carteira e instruções adicionais pendem. |
| Caixa | Arquivo completo: header, detalhes, complemento Tipo 2 e trailer. | Parser comum conforme ACBrBancoCaixa; detalhes Tipo 1 e 7. | Tipo 3 de e-mail e carteira sem registro pendem. |
| Santander | Arquivo completo: header, detalhes, complemento Tipo 2 e trailer. | Parser comum conforme ACBrBancoSantander; códigos 033/353. | PIX Tipo 8 e variações adicionais de retorno pendem. |
| Sicoob | Arquivo completo: header, detalhes e trailer. | Parser comum. | Complementos e cobertura integral das regras da unit pendem. |
| Sicredi | Arquivo completo: header, detalhes e trailer. | Parser comum. | Escopo de remessa atual é cobrança registrada; complementos pendem. |
| Unicred RS/SC | Detalhes CNAB 400 e complementos de mensagem implementados. | Não incluído no parser comum deste corte. | Arquivo completo e retorno bancário pendem. |

Cnab400ReturnParser valida registros ASCII com 400 colunas, código bancário do header e tipo do trailer; extrai identificadores, código de ocorrência, datas e valores em centavos. A estrutura não substitui tabelas completas de motivos nem interpreta todos os complementos de cada banco.

## CNAB 240, APIs e impressão

- CNAB 240: existem estruturas BB de remessa e retorno, mas não há paridade completa de todos os cenários do BB nem suporte amplo para os demais bancos.
- APIs bancárias: configurações e OAuth estão parciais; clientes REST/SOAP, certificados, fluxos de boleto/PIX e tratamento de cada banco não estão completos.
- Impressão: a emissão em memória prepara representações de pagamento; PDF/HTML, relatórios e integração com impressão não têm paridade completa.
- Também faltam regras próprias nas 52 units que estão parciais ou sem port específico, além de comparação diferencial automatizada e homologação bancária.

## Validação

- cargo test -p acbr-boleto: 97 testes aprovados após incluir montadores de remessa Itaú/Bradesco.
- cargo fmt --all -- --check: aprovado.
- git diff --check: aprovado.
- Os testes verificam regras e posições selecionadas; não foram validados com arquivos bancários reais em ambiente de homologação.

As remessas completas Itaú e Bradesco usam `Cnab400TitleRecords` para obter os registros dos títulos, aplicam numeração sequencial após o header e fecham com trailer tipo 9, totalizando header, detalhes e trailer. Os arquivos são serializados com CRLF e cada registro do perfil CNAB 400 deve ter exatamente 400 caracteres; o detalhe Bradesco estendido com chave NF-e (444 caracteres) não é aceito por esses montadores.

A lista de cada unit e o status de compatibilidade estão em ACBRBOLETO_MATRIX.md.
