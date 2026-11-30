# Revisão do port ACBrBoleto

## Referência e cobertura deste corte

Fonte comum `Fontes/ACBrBoleto/ACBrBoleto.pas`, snapshot do espelho no commit `5501b101a917c819a4d57bd32a30fbe805590d7e`; regras BB CNAB 400 conferidas em `Fontes/ACBrBoleto/ACBrBancoBrasil.pas`, commit `de08b44cb752a83a4b1b103662e36e12b0d7b61f` (SVN `trunk2`). As regras de campo livre e DV do Sicredi foram conferidas em `Fontes/ACBrBoleto/ACBrBancoSicredi.pas`, commit `9cfaf618bfa1c0a492476c6856bb3867a1fdaa4b`.

A cobertura implementada até aqui em `crates/acbr-boleto` contém o núcleo comum e adaptadores parciais por banco:

- Data gregoriana com validação, conversão e aritmética em dias.
- Fator FEBRABAN conforme o algoritmo de `TACBrBancoClass.CalcularFatorVencimento`, com ciclo 1000–9999 e reset em 22/02/2025.
- Módulo 10, módulo 11 do código de barras, código de barras de 44 dígitos e linha digitável de 47 dígitos.
- Estruturas comuns de título e pagador com validação básica.
- Trait BankLayout para campo livre específico da instituição, com adaptadores para Banco do Brasil (001), Itaú (341), Bradesco (237), Santander (033), Caixa (104), Banrisul (041), Sicoob (756), ABC Brasil (246), Asaas (461), BS2 (218), C6 (336), Sicredi (748), Alfa (025), BTG Pactual (208), Credisan (089), Fibra (224), Industrial do Brasil (604), Pefisa (174), Unicred RS (091) e Vórtx (310). Para o Sicredi também estão portados o cálculo do DV do nosso número e do campo livre em casos com emissão pelo cedente ou pelo banco. Para o Banco do Brasil também há formatação do nosso número por convênio/carteira e DV módulo 11; a regra especial Banco do Brasil API não foi portada.
- Escrita de registros por posições com controle de largura, alinhamento, preenchimento, sobreposição e ASCII.
- Montagem estrutural de arquivos CNAB com registros de cabeçalho, detalhe e trailer em 240 ou 400 posições, validação de ordem/comprimento e finais de linha CRLF. Há agora um gerador básico de remessa CNAB 400 do Banco do Brasil: header, detalhe, registro tipo 5 de multa, e-mail opcional e trailer, incluindo convênio de até 6 dígitos e convênio maior que 6 dígitos. O detalhe também inclui o indicador e a mensagem de avalista quando fornecidos. Também há parser do retorno CNAB 400 do BB para header, títulos tipo 1/7, código bruto do motivo, descrição dos códigos de ocorrência CNAB 400, valores e datas. Para o BB CNAB 240, há gerador de cabeçalhos, segmentos P/Q/R, segmento S para e-mail e trailers do lote/arquivo; o parser de retorno lê cabeçalho, segmentos T/U, motivos brutos, valores e datas. Para o Sicredi, geração do código de barras usa o campo livre bancário calculado.

## Estado de compatibilidade

Os métodos genéricos de fator, DV e montagem da fonte Pascal foram usados como referência. O campo livre de 25 dígitos é deliberadamente fornecido por um BankLayout; os adaptadores são parciais e 20 das 62 units bancárias têm algum código portado, e a maioria ainda tem apenas recortes parciais. A formatação/DV do nosso número foi implementada só para o recorte comum do Banco do Brasil. Faltam regras específicas das demais carteiras e convênios; o Sicredi ainda não tem CNAB ou retorno portados, paridade integral de CNAB 240 do BB (campos e instruções avançadas), layouts CNAB 240/400 e parsers de retorno das outras instituições e mapeamentos de motivo de rejeição do BB, integrações REST/SOAP por banco, renderizadores PDF/relatórios e APIs Delphi para componentes/ABI. O gerador BB CNAB 400 cobre apenas um recorte: ocorrência e espécie são fornecidas como códigos, instruções especiais de protesto/baixa e validações/homologação do manual não têm paridade total com a unit Pascal.

Por esse motivo, a crate não deve ser usada para emitir cobranças de produção como se tivesse paridade bancária. Para integração real, cada banco deve ser portado e validado contra seu manual vigente e casos oficiais antes de homologação. O `FixedWidthRecord` oferece uma base para construir registros, mas não é por si só um layout CNAB homologado.

## Uso do núcleo

```toml
[dependencies]
acbr-boleto = { git = "https://github.com/kodexx-pro/acbr.git", branch = "rust" }
```

```rust
use acbr_boleto::{Boleto, Date};

let boleto = Boleto {
    bank_code: "001".into(),
    currency_code: '9',
    due_date: Date::new(2025, 2, 22)?,
    amount: 123.45,
    // Exemplo sintético para demonstrar o formato; campo livre real depende do banco.
    free_field: "1234567890123456789012345".into(),
};
let barcode = boleto.barcode()?;
let linha = boleto.linha_digitavel()?;
# Ok::<(), acbr_boleto::BoletoError>(())
```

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

## Verificação

Testes locais cobrem datas bissextas, fator de vencimento na virada de 2025, módulos de dígito, geração/validação de 44 dígitos, linha digitável, dados obrigatórios, campos livres dos 20 adaptadores, formatação/DV do nosso número BB e Sicredi, registros posicionais/estrutura CNAB, geração/leitura CNAB 400 BB e remessa e leitura de retorno CNAB 240 BB (P/Q/R, S por e-mail, trailers, T/U). Ainda não há comparação diferencial com arquivo produzido pela unit Pascal ou homologação com bancos.
