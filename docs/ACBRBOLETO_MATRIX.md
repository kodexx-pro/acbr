# Matriz de compatibilidade ACBrBoleto
Referência Pascal: branch upstream/trunk2; units bancárias conferidas no snapshot 43569ea. A tabela lista as 62 units ACBrBanco*.pas de Fontes/ACBrBoleto.

Os estados medem o port das declarações específicas de cada unit, não a paridade integral das classes-base, homologação bancária ou cobertura de todos os serviços.

| Status | Units | Significado |
|---|---:|---|
| Portada no escopo declarado | 10 | Há implementação própria para o escopo declarado da unit; isso não significa CNAB, APIs ou impressão completos. |
| Parcial | 19 | Parte das regras e layouts próprios está portada. |
| Sem port específico | 33 | A unit está catalogada, mas ainda sem regras bancárias próprias em Rust. |

**Total: 62 units bancárias.** O registro/fábrica cataloga as 62; os 10 layouts instanciáveis são Itaú, Caixa, Santander, Sicoob, Sicredi, Banco do Brasil, Bradesco, Pense Bank, Unicred RS e Unicred SC. Units sem implementação configurada retornam UnsupportedLayout.

## Units

| Unit Pascal | Código | Banco | Status |
|---|---:|---|---|
| `ACBrBancoABCBrasil` | 246 | ABC Brasil | Parcial |
| `ACBrBancoAilos` | 085 | Ailos | Sem port específico |
| `ACBrBancoAlfa` | 025 | Banco Alfa | Parcial |
| `ACBrBancoAmazonia` | 003 | Banco da Amazonia | Sem port específico |
| `ACBrBancoAsaas` | 461 | Asaas | Portada no escopo declarado |
| `ACBrBancoAthenaBradesco` | 237 | Athena Bradesco | Portada no escopo declarado |
| `ACBrBancoBRB` | 070 | BRB | Sem port específico |
| `ACBrBancoBS2` | 218 | Banco BS2 | Parcial |
| `ACBrBancoBTGPactual` | 208 | BTG Pactual | Parcial |
| `ACBrBancoBanese` | 047 | Banese | Sem port específico |
| `ACBrBancoBanestes` | 021 | Banestes | Sem port específico |
| `ACBrBancoBanrisul` | 041 | Banrisul | Parcial |
| `ACBrBancoBic` | 237 | Bradesco BIC | Sem port específico |
| `ACBrBancoBocomBBM` | 237 | BoCom BBM | Sem port específico |
| `ACBrBancoBradesco` | 237 | Bradesco | Parcial |
| `ACBrBancoBradescoMoneyPlus` | 274 | MoneyPlus | Sem port específico |
| `ACBrBancoBradescoSICOOB` | 237 | Bradesco Sicoob | Sem port específico |
| `ACBrBancoBrasil` | 001 | Banco do Brasil | Parcial |
| `ACBrBancoBrasilSicoob` | 001 | Banco do Brasil Sicoob | Sem port específico |
| `ACBrBancoC6` | 336 | C6 Bank | Parcial |
| `ACBrBancoCaixa` | 104 | Caixa Economica Federal | Parcial |
| `ACBrBancoCaixaSICOB` | 104 | Caixa SICOB | Sem port específico |
| `ACBrBancoCitiBank` | 745 | Citibank | Sem port específico |
| `ACBrBancoCora` | 403 | Cora | Portada no escopo declarado |
| `ACBrBancoCredisan` | 089 | Credisan | Parcial |
| `ACBrBancoCredisis` | 097 | CrediSIS | Sem port específico |
| `ACBrBancoCresol` | 133 | Cresol | Sem port específico |
| `ACBrBancoCresolSCRS` | 237 | Cresol SCRS | Sem port específico |
| `ACBrBancoDaycoval` | 707 | Banco Daycoval | Sem port específico |
| `ACBrBancoFibra` | 224 | Fibra | Parcial |
| `ACBrBancoHSBC` | 399 | HSBC | Sem port específico |
| `ACBrBancoIndustrialBrasil` | 604 | Banco Industrial do Brasil | Parcial |
| `ACBrBancoInter` | 077 | Inter | Sem port específico |
| `ACBrBancoItau` | 341 | Banco Itau | Parcial |
| `ACBrBancoMercantil` | 389 | Banco Mercantil | Sem port específico |
| `ACBrBancoMultiplicaBradesco` | 237 | Multiplica Bradesco | Portada no escopo declarado |
| `ACBrBancoNordeste` | 004 | Banco do Nordeste | Sem port específico |
| `ACBrBancoOriginal` | 212 | Banco Original | Sem port específico |
| `ACBrBancoPefisa` | 174 | Pefisa | Parcial |
| `ACBrBancoPenseBank` | 001 | Pense Bank | Portada no escopo declarado |
| `ACBrBancoPetraBradesco` | 237 | Petra Bradesco | Portada no escopo declarado |
| `ACBrBancoPine` | 643 | Pine | Sem port específico |
| `ACBrBancoPineBradesco` | 237 | Pine Bradesco | Portada no escopo declarado |
| `ACBrBancoQITech` | 329 | QI Tech | Portada no escopo declarado |
| `ACBrBancoRendimento` | 633 | Banco Rendimento | Sem port específico |
| `ACBrBancoSafra` | 422 | Banco Safra | Sem port específico |
| `ACBrBancoSafraBradesco` | 237 | Safra Bradesco | Sem port específico |
| `ACBrBancoSantander` | 033 | Banco Santander | Parcial |
| `ACBrBancoSicoob` | 756 | Sicoob | Parcial |
| `ACBrBancoSicredi` | 748 | Sicredi | Parcial |
| `ACBrBancoSisprime` | 084 | Sisprime | Sem port específico |
| `ACBrBancoSofisa` | 637 | Banco Sofisa | Sem port específico |
| `ACBrBancoSofisaItau` | — | Sofisa ItaÃº | Sem port específico |
| `ACBrBancoSofisaSantander` | 033 | Sofisa Santander | Sem port específico |
| `ACBrBancoSulcredi` | 322 | Sulcredi | Sem port específico |
| `ACBrBancoUY3` | 457 | UY3 | Portada no escopo declarado |
| `ACBrBancoUnicredES` | 136 | Unicred ES | Sem port específico |
| `ACBrBancoUnicredRS` | 091 | Unicred RS | Parcial |
| `ACBrBancoUnicredSC` | 237 | Unicred SC | Portada no escopo declarado |
| `ACBrBancoUniprime` | 099 | Uniprime | Sem port específico |
| `ACBrBancoVortx` | 310 | Vortx | Parcial |
| `ACBrBancoVotorantim` | 655 | Banco Votorantim | Sem port específico |

## Compatibilidade por recurso

| Recurso | Entregue | Lacunas conhecidas |
|---|---|---|
| Núcleo FEBRABAN | Estruturas comuns, fator de vencimento/DVs, código de barras, linha digitável, validação e conversões auxiliares. | Nem todos os helpers e exceções das 62 units foram portados. |
| Trait e fábrica | BankLayout, Cnab400TitleRecords e registro/fábrica das 62 units; 10 layouts são instanciáveis. | As outras 52 units seguem parciais ou sem regras específicas; constar no catálogo não implica suporte de produção. |
| CNAB 400 — remessa | Arquivos completos com header, detalhes, trailer e CRLF para Itaú, Bradesco, Caixa, Santander, Sicoob e Sicredi. BB tem estruturas de remessa 400; Unicred RS/SC têm detalhes e complementos específicos. | Header/trailer e arquivo completo ainda não existem para todos; faltam variações de carteira, instruções e campos derivados do título. Bradesco com chave NF-e usa registro estendido de 444 colunas, fora do montador CNAB400 de 400 colunas. |
| CNAB 400 — retorno | Cnab400ReturnParser trata Sicoob, Sicredi, Itaú, Bradesco, Banco do Brasil, Caixa e Santander; valida largura/código bancário e extrai identificadores, ocorrência, datas e valores em centavos. | Tabelas completas de motivos por versão/carteira, registros complementares e homologação com arquivos reais ainda faltam. |
| CNAB 240 | Há estruturas de remessa e retorno para BB. | Sem paridade completa para todos os cenários do BB e sem cobertura ampla dos demais bancos. |
| APIs bancárias | Há estruturas de configuração/OAuth parciais no projeto. | Clientes REST/SOAP, OAuth/certificados e fluxos de boleto/PIX não estão completos por banco. |
| Impressão | Os dados do boleto podem ser preparados em memória. | Renderização PDF/HTML, relatórios e integração de impressão não têm paridade completa. |

## Verificação

Validação desta entrega: cargo test -p acbr-boleto — 97 testes aprovados; cargo fmt --all -- --check e git diff --check aprovados. Os testes não substituem comparação diferencial com Pascal nem homologação bancária.
