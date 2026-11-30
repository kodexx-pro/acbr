# Revisão do port ACBrBoleto

## Referência e cobertura deste corte

Fonte comum `Fontes/ACBrBoleto/ACBrBoleto.pas`, snapshot do espelho no commit `5501b101a917c819a4d57bd32a30fbe805590d7e`; regras BB CNAB 400 conferidas em `Fontes/ACBrBoleto/ACBrBancoBrasil.pas`, commit `de08b44cb752a83a4b1b103662e36e12b0d7b61f` (SVN `trunk2`). As regras de campo livre e DV do Sicredi foram conferidas em `Fontes/ACBrBoleto/ACBrBancoSicredi.pas`, commit `9cfaf618bfa1c0a492476c6856bb3867a1fdaa4b`. Os sobrescritos CNAB 400 de Athena, Petra e Multiplica foram conferidos nos commits `6948af009cc739194ed9d8db375e118e0c243a47` e `dd14c894a1ff72214ab051fda17a9c49ac84eeef`. As units Asaas, Pense Bank, Pine Bradesco, QI Tech e UY3 foram conferidas nos commits `d0d3a16ef19a34eeca793f5cdecff81317267098`, `71779fc8a364f5e4f10670c4c291b719fe7bc094`, `466551caae71c979231f3e83fe425bc01748e281`, `f3afe4ad2f274fcdebdb573b5592145a1e260fce` e `97070733181aae03c53cccccc100028ed703f849` do espelho.

O port é acompanhado por unit, não pela quantidade de layouts. Neste corte, 12 units têm port integral no escopo das declarações próprias: `ACBrBoletoConversao.pas`, `ACBrBancoAsaas.pas`, `ACBrBancoAthenaBradesco.pas`, `ACBrBancoCora.pas`, `ACBrBancoMultiplicaBradesco.pas`, `ACBrBancoPenseBank.pas`, `ACBrBancoPetraBradesco.pas`, `ACBrBancoPineBradesco.pas`, `ACBrBancoQITech.pas`, `ACBrBancoUY3.pas`, `ACBrBancoUnicredSC.pas` e `ACBrBoletoWS.URL.pas`. Outras 15 units bancárias ainda contêm rotinas específicas parciais.

## Units portadas integralmente

- `ACBrBoletoConversao.pas`: enums, conversões declaradas, constantes e tabela EBCDIC estão cobertos. A diferença de contrato das conversões inválidas está registrada abaixo.
- `ACBrBancoAsaas.pas`: metadados do construtor, campo livre baseado no título, campos impressos do cedente/nosso número, remoção de zeros à esquerda, validação de agência DV desativada e os quatro erros exatos da fonte para remessa/retorno CNAB 240/400.
- `ACBrBancoAthenaBradesco.pas`, `ACBrBancoPetraBradesco.pas` e `ACBrBancoMultiplicaBradesco.pas`: cada unit declara somente sobrescritos CNAB 400 de header e detalhe; ambos estão portados. A base Rust fornece os campos desses headers e gera a substituição de zeros no detalhe conforme cada unit.
- `ACBrBancoUnicredSC.pas`: construtor/metadados, mapeamento de espécie documental, campo livre e detalhe CNAB 400 próprio, incluindo o registro complementar de instruções herdado. O gerador recebe códigos já resolvidos para ocorrência, nosso número e tipo de sacado.
- `ACBrBancoCora.pas`: construtor/metadados, código do cedente, nosso número e código de barras portados. Os cabeçalhos de remessa 240/400 e leitores de retorno 240/400 retornam os mesmos erros de “método não implementado” que a unit Pascal. Não há remessa ou retorno funcional nessa unit de origem.
- `ACBrBancoPenseBank.pas`: metadados do construtor, regras herdadas de convênio e formatação/DV do nosso número, código de barras com campo livre, carteira e código do cedente impressos. Os requisitos de convênio/carteira vazios são erros tipados. O escopo termina na unit e nos métodos herdados que ela usa; não torna CNAB, retorno ou web service do Banco do Brasil/Pense completos.
- `ACBrBancoPineBradesco.pas`: metadados de Bradesco/correspondente Pine, cálculo de carteira/nosso número e DV especial `P`, campos impressos, código de barras e extração das colunas do retorno herdadas de `ACBrBancoPine`. Os outros serviços herdados de Pine, como CNAB, continuam pendentes.
- `ACBrBancoQITech.pas`: metadados do construtor, código de banco, dígito/tamanhos e multiplicadores, parâmetro `MX`, local de pagamento e substituição case-insensitive da marca nas descrições herdadas. O campo livre herda o Bradesco. As demais rotinas herdadas só estão cobertas onde listadas nesta revisão.
- `ACBrBancoUY3.pas`: todos os elementos próprios da unit, que se resumem ao construtor/metadados (nome, código 457, dígito 2 e tamanho máximo 11). O campo livre disponível no port usa o layout Bradesco herdado; os outros serviços herdados não se tornam completos com este corte.
- `ACBrBoletoWS.URL.pas`: contexto de ambiente consultado dinamicamente, três propriedades de URL, `SetPathURI`, `Clear`, concatenação sem normalização de barras e erro quando a URL do ambiente está vazia.

### API portável do Pense Bank

`PenseBankLayout` fornece `formatar_nosso_numero`, `digito_nosso_numero`, `tamanho_maximo_nosso_numero`, `montar_campo_nosso_numero`, `montar_campo_carteira`, `montar_campo_codigo_cedente` e `montar_codigo_barras`, além de implementar `BankLayout` para uso com `EmissorBoleto`. O struct recebe convênio, agência, conta e carteira. `PenseBankError` explicita convênio/carteira ausentes, valor/campo inválido e erro de código de barras. O DV do nosso número reproduz o `ModuloFinal` que a unit BB retorna; o DV geral do código de barras usa a regra FEBRABAN comum.

```rust
use acbr_boleto::{BankLayout, Date, Pagador, PenseBankLayout, Titulo};

let bank = PenseBankLayout {
    convenio: "123456".into(),
    agencia: "1234".into(),
    conta: "12345678".into(),
    carteira: "16".into(),
};
let title = Titulo {
    nosso_numero: "1234567890123".into(),
    numero_documento: "DOC-1".into(),
    especie: "DM".into(),
    aceite: false,
    data_documento: None,
    data_processamento: None,
    vencimento: Date::new(2026, 12, 1)?,
    valor: 123.45,
    carteira: "16".into(),
    instrucoes: vec![],
    pagador: Pagador { nome: "Pagador".into(), documento: "12345678901".into(), ..Default::default() },
};
let barcode = bank.barcode(&title)?;
assert_eq!(barcode.len(), 44);
# Ok::<(), Box<dyn std::error::Error>>(())
```

## Núcleo comum e units bancárias parciais

A cobertura de rotinas nos demais bancos contém o núcleo comum e os adaptadores parciais descritos abaixo:

- Data gregoriana com validação, conversão e aritmética em dias.
- Port integral da unit comum `ACBrBoletoConversao.pas`: enums declarados, conversões de operação, juros, negativação, pagamento, aceite e HTTP, rótulos dos ambientes WS, constantes XML/SOAP e tabela de 100 códigos EBCDIC para código de barras. Conversões inválidas retornam `Result::Err`; no Delphi elas retornam o primeiro enum e sinalizam `ok = false`.
- Fator FEBRABAN conforme o algoritmo de `TACBrBancoClass.CalcularFatorVencimento`, com ciclo 1000–9999 e reset em 22/02/2025.
- Módulo 10, módulo 11 do código de barras, código de barras de 44 dígitos e linha digitável de 47 dígitos.
- Estruturas comuns de título e pagador com validação básica.
- Cálculos comuns do componente: percentual e valor de desconto com arredondamento ABNT, além das mensagens padrão de desconto, abatimento, limite de pagamento, juros/mora, multa, negativação e protesto. `PrazoInstrucao` sincroniza vencimento, data e dias corridos/úteis, como os setters de `TACBrTitulo`; os feriados bancários ainda não são considerados.
- Trait BankLayout para campo livre específico da instituição, com adaptadores para Banco do Brasil (001), Itaú (341), Bradesco (237), Santander (033), Caixa (104), Banrisul (041), Sicoob (756), ABC Brasil (246), Asaas (461), BS2 (218), C6 (336), Sicredi (748), Alfa (025), BTG Pactual (208), Credisan (089), Fibra (224), Industrial do Brasil (604), Pefisa (174), Unicred RS (091), Vórtx (310), Pine Bradesco (237) e Cora (403), Pense Bank (001), QI Tech (329), UY3 (457) e Unicred SC (237). As units QI Tech e UY3 herdam regras Bradesco; a QI mantém os metadados de DV, tamanhos e troca case-insensitive da marca nos motivos de rejeição. Unicred SC herda Unicred RS, mas define código bancário 237, campo livre com agência/carteira/nosso número/conta, mapeamento de espécie documental e detalhe próprio para remessa CNAB 400. Para o Sicredi também estão portados o cálculo do DV do nosso número e do campo livre em casos com emissão pelo cedente ou pelo banco. Para o Banco do Brasil também há formatação do nosso número por convênio/carteira e DV módulo 11; a regra especial Banco do Brasil API não foi portada. O adaptador Pense Bank cobre as regras de sua unit, incluindo o prefixo `000`, carteira 16/18 com convênio de seis dígitos, arredondamento bancário do valor e a formatação impressa.
- `ACBrBoletoWS.URL.pas` está completa, com URLs por ambiente e concatenação de `PathURI` igual à fonte. O cliente OAuth `client_credentials` tem transporte injetável, Basic padrão, headers customizáveis, scope obrigatório, query/payload e cache de token, mas ainda é parcial: faltam execução HTTP, certificados, JWT, callbacks/hooks e os clientes REST/SOAP/endpoints bancários.
- Escrita de registros por posições com controle de largura, alinhamento, preenchimento, sobreposição e ASCII.
- Montagem estrutural de arquivos CNAB com registros de cabeçalho, detalhe e trailer em 240 ou 400 posições, validação de ordem/comprimento e finais de linha CRLF. Há um gerador básico de remessa CNAB 400 do Banco do Brasil: header, detalhe, registro tipo 5 de multa, e-mail opcional e trailer, incluindo convênio de até 6 dígitos e convênio maior que 6 dígitos. O detalhe também inclui o indicador e a mensagem de avalista quando fornecidos. Também há parser do retorno CNAB 400 do BB para header, títulos tipo 1/7, código bruto do motivo, descrição dos códigos de ocorrência CNAB 400, valores e datas. Para o BB CNAB 240, há gerador de cabeçalhos, segmentos P/Q/R, segmento S para e-mail e trailers do lote/arquivo; o parser de retorno lê cabeçalho, segmentos T/U, motivos brutos, valores e datas. Para o Sicredi, geração do código de barras usa o campo livre bancário calculado. A base Bradesco CNAB 400 gera o detalhe principal, a instrução complementar (tipo 2) com descontos 2/3 e o registro de avalista (tipo 7), com sequência e o detalhe opcional estendido para chave NF-e. Athena, Petra e Multiplica têm os dois sobrescritos próprios: cabeçalho de 400 posições e detalhe com zeros nas colunas 21–37. Os campos que em Pascal são calculados por helpers herdados (por exemplo, tipo de ocorrência, espécie e identificação do pagador) são recebidos como códigos prontos na estrutura Rust; o mapeamento automático desses helpers e o restante da classe-base Bradesco ainda não têm paridade completa.

## Estado de compatibilidade

Os métodos genéricos de fator, DV e montagem da fonte Pascal foram usados como referência. Entre as 62 units bancárias, dez estão portadas no escopo das declarações próprias das units (`ACBrBancoAsaas.pas`, `ACBrBancoAthenaBradesco.pas`, `ACBrBancoCora.pas`, `ACBrBancoMultiplicaBradesco.pas`, `ACBrBancoPenseBank.pas`, `ACBrBancoPetraBradesco.pas`, `ACBrBancoPineBradesco.pas`, `ACBrBancoQITech.pas`, `ACBrBancoUY3.pas` e `ACBrBancoUnicredSC.pas`); 15 têm rotinas específicas parciais e 37 ainda não têm port específico. Isso não significa paridade completa das classes-base herdadas: em particular, as operações Bradesco/BB de CNAB, retorno, WS e impressão seguem pendentes quando não estiverem listadas como implementadas. A lista de `BankLayout` não significa port completo de CNAB, retorno, WS ou impressão. A formatação/DV do nosso número foi implementada só para o recorte comum do Banco do Brasil. Faltam regras específicas das demais carteiras e convênios; o Sicredi ainda não tem CNAB ou retorno portados, paridade integral de CNAB 240 do BB (campos e instruções avançadas), layouts CNAB 240/400 e parsers de retorno das outras instituições e mapeamentos de motivo de rejeição do BB, integrações REST/SOAP por banco, OAuth com JWT/certificados e hooks, renderizadores PDF/relatórios e APIs Delphi para componentes/ABI. O gerador BB CNAB 400 cobre apenas um recorte: ocorrência e espécie são fornecidas como códigos, instruções especiais de protesto/baixa e validações/homologação do manual não têm paridade total com a unit Pascal.

Por esse motivo, a crate não deve ser usada para emitir cobranças de produção como se tivesse paridade bancária. Para integração real, cada banco deve ser portado e validado contra seu manual vigente e casos oficiais antes de homologação. O `FixedWidthRecord` oferece uma base para construir registros, mas não é por si só um layout CNAB homologado.

## Emissão integrada do núcleo comum

A API `EmissorBoleto<L>` conecta os dados do cedente e do título ao adaptador de um banco. `emitir` valida os dados comuns, calcula o código de barras pelo campo livre do layout, confere o DV e monta a linha digitável. `emitir_lote` mantém a ordem e retorna erro sem expor uma lista incompleta. Os layouts específicos ainda exigem os dados de carteira/conta conforme cada banco.

```toml
[dependencies]
acbr-boleto = { git = "https://github.com/kodexx-pro/acbr.git", branch = "rust" }
```

```rust
use acbr_boleto::{Cedente, Date, EmissorBoleto, ItauLayout, Pagador, Titulo};

let emissor = EmissorBoleto::new(
    Cedente {
        nome: "Empresa Exemplo".into(),
        documento: "12.345.678/0001-90".into(),
        endereco: "Rua A, 10".into(),
        bairro: "Centro".into(),
        cidade: "Chapecó".into(),
        uf: "SC".into(),
        cep: "89801-000".into(),
    },
    ItauLayout {
        carteira: "109".into(),
        nosso_numero: "12345678".into(),
        nosso_numero_dv: "0".into(),
        agencia: "1234".into(),
        conta: "12345".into(),
        conta_dv: "6".into(),
    },
);
let titulo = Titulo {
    nosso_numero: "12345678".into(),
    numero_documento: "FAT-42".into(),
    especie: "DM".into(),
    aceite: false,
    data_documento: Some(Date::new(2026, 11, 30)?),
    data_processamento: Some(Date::new(2026, 11, 30)?),
    vencimento: Date::new(2026, 12, 30)?,
    valor: 123.45,
    carteira: "109".into(),
    instrucoes: vec!["Não receber após o vencimento".into()],
    pagador: Pagador {
        nome: "Cliente Exemplo".into(),
        documento: "12345678901".into(),
        endereco: "Rua B, 20".into(),
        bairro: "Centro".into(),
        cidade: "Chapecó".into(),
        uf: "SC".into(),
        cep: "89801000".into(),
        email: "cliente@example.test".into(),
    },
};
let emitido = emissor.emitir(&titulo)?;
assert_eq!(emitido.codigo_barras.len(), 44);
assert_eq!(emitido.linha_digitavel.len(), 54);
# Ok::<(), acbr_boleto::BoletoError>(())
```

A validação atual de CPF/CNPJ confere o comprimento numérico, não os dígitos verificadores. Para criar diretamente uma representação FEBRABAN de baixo nível, `Boleto` continua disponível, mas o chamador fornece o campo livre manualmente.

## Retorno CNAB 400 do Banco do Brasil

BancoBrasilCnab400Retorno::parse recebe o arquivo como texto e devolve dados do cabeçalho e títulos tipo 1/7, preservando o código bruto do motivo e oferecendo descrição para os códigos de ocorrência CNAB 400, além de documentos, datas e valores. Outros registros de detalhe, como os tipos 5, são ignorados. O parser não converte os códigos em mensagens equivalentes aos enums ACBr nem atualiza uma lista mutável de títulos.

## Remessa CNAB 240 do Banco do Brasil

`BancoBrasilCnab240Remessa::gerar` monta o arquivo com os cabeçalhos, segmentos P/Q/R por título, segmento S quando o pagador tem e-mail e trailers do lote/arquivo. `render` serializa os registros de 240 caracteres com CRLF. A sequência dos detalhes é calculada a partir dos segmentos efetivamente emitidos.

Exemplo, após preparar `cedente` e `titulos` com `BancoBrasilCnab400Cedente` e `BancoBrasilCnab400Titulo`:

```rust
let remessa = BancoBrasilCnab240Remessa::gerar(
    &cedente,
    "17",
    42,
    Date::new(2026, 11, 30)?,
    "070809",
    87,
    true,
    &titulos,
)?;
let arquivo_cnab = remessa.render()?;
```

Este corte é funcional como estrutura de remessa, mas ainda tem campos simplificados herdados do tipo comum: um único lote, código de ocorrência fornecido pelo chamador, aceite e multa mapeados diretamente, e-mail no segmento S. Não implementa mensagens S, instruções completas de protesto/negativação, descontos 2/3, preferências de emissão/reemissão do boleto nem toda a validação da unit Pascal. O arquivo precisa ser comparado com a saída ACBr e homologado com o banco antes de uso real.

## Retorno CNAB 240 do Banco do Brasil

`BancoBrasilCnab240Retorno::parse` verifica largura dos registros, banco, ordem básica dos cabeçalhos/trailers e documento do cedente. Lê dados do header, títulos do segmento T e liquidação do segmento U, preservando motivos de rejeição como códigos brutos. O retorno inclui valores pagos/recebidos, descontos, juros, IOF, abatimento, despesas/créditos e datas de ocorrência/crédito. Outros segmentos são ignorados; os códigos não são convertidos para enums ACBr e o parser não atualiza uma lista mutável de títulos.

## Remessa CNAB 400 do Banco do Brasil

A API BancoBrasilCnab400Remessa::gerar recebe o cadastro do cedente, a data/identificador da remessa e títulos já preparados com os códigos CNAB de ocorrência e espécie. Ela cria header, um detalhe tipo 1 ou 7 por título, o registro tipo 5 padrão de multa para ocorrência 01, registros de e-mail quando informado e trailer. render serializa os registros em ASCII com CRLF. Os structs e todos os campos obrigatórios estão definidos em src/cnab400_bb.rs.

Exemplo do trecho de geração, após construir cedente e titulos:

```rust
let remessa = BancoBrasilCnab400Remessa::gerar(
    &cedente,
    Date::new(2026, 11, 30)?,
    42,
    &titulos,
)?;
let arquivo_cnab = remessa.render()?;
```

Este recorte ainda não traduz automaticamente os enums de ocorrência, instruções de protesto/baixa, registros de negativação nem toda a validação da unit Pascal. O arquivo precisa ser comparado com a saída ACBr e homologado com o banco antes de uso real.

## Remessa CNAB 400 Bradesco e variantes

`BradescoCnab400Titulo::gerar_detalhe` monta o detalhe tipo 1 com as posições do ACBr, e `gerar_registros(registros_anteriores)` inclui, quando aplicável, a instrução tipo 2 (mensagens adicionais e descontos 2/3) e o beneficiário final tipo 7, atribuindo sequência. `chave_nfe` não vazia estende o detalhe de 400 para 444 caracteres. Os códigos que no Pascal são calculados por helpers são campos explícitos da struct, por exemplo `ocorrencia`, `especie`, `tipo_sacado`, `protesto` e os números já validados.

Para Athena, Petra ou Multiplica, use `Bradesco400Variant::gerar_header_400` e `gerar_registro_transacao_400`; esta última gera apenas o detalhe, como o override Pascal, e substitui por zeros as posições 21–37. O header recebe `Bradesco400HeaderFields`, incluindo a data para manter o resultado determinístico. A estrutura de remessa completa, cabeçalho/trailer de arquivo e os helpers que derivam códigos a partir de um `Titulo` de alto nível ainda não estão implementados para Bradesco.

## Remessa CNAB 400 Unicred SC

`UnicredScCnab400Titulo::gerar_registros(registros_anteriores)` produz o detalhe tipo 1 com as posições específicas da unit e inclui um tipo 2 se houver mensagens adicionais. A primeira mensagem vai no detalhe; as próximas quatro podem ir no complemento, com remoção de acentos e sequência automática. A espécie documental passa pelo mesmo mapeamento `DM/NP/NS/CS/REC/LC/ND/DS/OU` implementado na unit.

## Verificação

A suíte local cobre a conversão de enums e todos os 100 códigos EBCDIC de `ACBrBoletoConversao`, emissão integrada por cedente/título/layout, lote, valores de desconto com arredondamento ABNT e mensagens padrão de cobrança e sincronização de prazos em dias corridos/úteis, datas bissextas, fator de vencimento na virada de 2025, módulos de dígito, OAuth (URL por ambiente, Basic, query/payload, cache/renovação, respostas HTTP e erros), geração/validação de 44 dígitos, linha digitável, dados obrigatórios, campos livres dos adaptadores, unit Cora, layouts QI Tech/UY3/Unicred SC e remessa/retorno BB CNAB 400/240. Para Bradesco, testa tamanhos e posições do detalhe, extensão NF-e, sequência e layout dos registros 2/7, além das variantes Athena/Petra/Multiplica. A suíte completa do workspace passou: 136 testes (135 unitários e 1 doc-test). Não há comparação diferencial de arquivos gerados com o Pascal nem homologação bancária; a paridade restante está descrita acima.
