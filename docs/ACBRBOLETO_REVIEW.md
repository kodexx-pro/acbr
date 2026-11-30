# Revisão do port ACBrBoleto

## Referência e cobertura deste corte

Fonte `Fontes/ACBrBoleto/ACBrBoleto.pas`, snapshot do espelho no commit `5501b101a917c819a4d57bd32a30fbe805590d7e` (SVN `trunk2`). O componente completo inclui 62 units de bancos, layouts CNAB 240/400, registro/consulta por web services, retornos bancários e renderizadores dependentes de frameworks gráficos.

A cobertura implementada até aqui em `crates/acbr-boleto` contém o núcleo comum e adaptadores parciais por banco:

- Data gregoriana com validação, conversão e aritmética em dias.
- Fator FEBRABAN conforme o algoritmo de `TACBrBancoClass.CalcularFatorVencimento`, com ciclo 1000–9999 e reset em 22/02/2025.
- Módulo 10, módulo 11 do código de barras, código de barras de 44 dígitos e linha digitável de 47 dígitos.
- Estruturas comuns de título e pagador com validação básica.
- Trait BankLayout para campo livre específico da instituição, com adaptadores para Banco do Brasil (001), Itaú (341), Bradesco (237), Santander (033), Caixa (104), Banrisul (041), Sicoob (756), ABC Brasil (246), Asaas (461), BS2 (218) e C6 (336). Para o Banco do Brasil também há formatação do nosso número por convênio/carteira e DV módulo 11; a regra especial Banco do Brasil API não foi portada.
- Escrita de registros por posições com controle de largura, alinhamento, preenchimento, sobreposição e ASCII.
- Montagem estrutural de arquivos CNAB com registros de cabeçalho, detalhe e trailer em 240 ou 400 posições, validação de ordem/comprimento e finais de linha CRLF. Esse contêiner não gera os registros bancários.

## Estado de compatibilidade

Os métodos genéricos de fator, DV e montagem da fonte Pascal foram usados como referência. O campo livre de 25 dígitos é deliberadamente fornecido por um BankLayout; os adaptadores são parciais e apenas 11 das 62 units bancárias têm algum código portado. A formatação/DV do nosso número foi implementada só para o recorte comum do Banco do Brasil. Faltam regras específicas das demais carteiras e convênios, geração de registros bancários reais para CNAB 240/400, leitura de retornos, integrações REST/SOAP por banco, renderizadores PDF/relatórios e APIs Delphi para componentes/ABI.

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

## Verificação

Testes locais cobrem datas bissextas, fator de vencimento na virada de 2025, módulos de dígito, geração/validação de 44 dígitos, linha digitável, dados obrigatórios, campos livres dos 11 adaptadores, formatação/DV do nosso número BB e registros posicionais/estrutura CNAB. Ainda não há comparação diferencial de arquivos CNAB ou homologação com bancos. A cobertura não é completa nem deve ser tratada como integração bancária pronta para produção.
