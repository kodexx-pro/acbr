# ACBr Rust

Port independente e experimental de funcionalidades do Projeto ACBr. A fonte original está no [SVN oficial](https://svn.code.sf.net/p/acbr/code/trunk2); este repositório inclui um [espelho não oficial](https://github.com/kodexx-pro/acbr/tree/upstream/trunk2).

## Crates e cobertura

| Crate | Recorte implementado | Referência |
| --- | --- | --- |
| `acbr-dfe` | Recorte tipado e XML NF-e 4.00 modelo 55; assinatura XMLDSig RSA-SHA1 integrada ao PKCS#12 A1; cliente SOAP 1.2/mTLS TLS 1.2+ com autorização de lote, retorno de autorização e consulta de protocolo. Ambiente e URL HTTPS são explícitos. | O modelo não cobre todos os grupos/regras do MOC/XSD; as respostas são interpretadas parcialmente e não há catálogo de endpoint, cadeia/revogação, retries/contingência nem homologação. Os testes usam apenas fixtures locais e não transmitem notas. URLs oficiais variam por UF/serviço. Consulte o [roadmap DFe](docs/ACBRDFE_ROADMAP.md) e a [revisão DFe](docs/ACBRDFE_REVIEW.md). |
| `acbr-util` | Strings/codepages, funções base e compatibilidade, datas e fusos, XML/HTML, operações portáveis de arquivos e compressão ZLib, tabela Siscomex URF. APIs Delphi de listas usam `Vec`; APIs que dependem de hardware, GUI e frameworks Delphi estão mapeadas como incompatíveis ou pendentes. | Units `ACBrUtil.*.pas`, SVN snapshot r49422. |
| `acbr-math` | Port das APIs de `ACBrUtil.Math`: arredondamento, comparação, bits, binário, BCD, endian, hexadecimal e escapes binários; inclui módulo 11. | `ACBrUtil.Math.pas` e `TACBrCalcDigito`, SVN r49422. |
| `acbr-validador` | Todos os 17 tipos de validação, incluindo inscrição estadual por UF e e-mail; formatação e calculador de dígitos. | `ACBrValidador.pas`, SVN r49422. |
| `acbr-ibge` | Tabelas de UFs e municípios, busca por código/nome/UF, indicadores de área/população, transporte HTTP injetável e cache texto compatível. | `ACBrIBGE.pas`, SVN snapshot r49422. Consulte a [revisão ACBrIBGE](docs/ACBRIBGE_REVIEW.md). |
| `acbr-consulta-cnpj` | Consulta CNPJ por BrasilAPI, ReceitaWS, CNPJWS e Minha Receita; validação, mapeamento comum dos dados, autenticação configurável e transporte HTTP injetável. | Units `ACBrConsultaCNPJ*`, commit de referência registrado em `NOTICE.md`. Consulte a [revisão ConsultaCNPJ](docs/ACBRCONSULTACNPJ_REVIEW.md). |
| `acbr-cep` | 16 provedores de CEP, busca por CEP/logradouro conforme suporte de cada serviço, parsers JSON/XML/SOAP/CSV/pipe e HTTP injetável. | `ACBrCEP.pas`, snapshot registrado em `NOTICE.md`. Consulte a [revisão ACBrCEP](docs/ACBRCEP_REVIEW.md). |
| acbr-boleto | Núcleo FEBRABAN, trait BankLayout, contrato Cnab400TitleRecords e catálogo/fábrica das 62 units (10 layouts instanciáveis). Remessas CNAB 400 completas para Caixa, Santander, Sicoob e Sicredi; parsing de retorno CNAB 400 para Banco do Brasil, Bradesco, Itaú, Caixa, Santander, Sicoob e Sicredi. BB tem estruturas selecionadas CNAB 240/400; Itaú, Bradesco e Unicred RS/SC têm detalhes específicos. | O catálogo não implica port integral: 19 units estão parciais e 33 sem regras bancárias próprias; há lacunas CNAB, APIs e impressão. Consulte a [matriz de compatibilidade](docs/ACBRBOLETO_MATRIX.md) e a [revisão técnica](docs/ACBRBOLETO_REVIEW.md). |

O componente oferece os 17 tipos, formatadores, calculador, opções e resultados detalhados com mensagem, documento, dígito e callback. A comparação cobre a revisão fixada do ACBr; paridade integral em todas as entradas e plataformas ainda não está demonstrada. Consulte a [revisão](docs/ACBRVALIDADOR_REVIEW.md).

`acbr-util` inclui as rotinas portáveis das units comuns. Conversões Unicode são UTF-8 no Rust; conversões ANSI aceitam codepage explícita e incluem CP1252, Windows-1250 a 1258/874, ISO-8859-1/2 e DOS 437/737/775/850/852/858/860/861/862/863/865/866. As APIs de lista usam coleções Rust. Recursos dependentes de hardware, interface gráfica, RTTI Delphi e wrappers FastReport/FPDF não são substituições binárias. A crate usa `std` por padrão; `--no-default-features` mantém disponível o núcleo `no_std`. Consulte a [revisão do port util](docs/ACBRUTIL_REVIEW.md) para a cobertura e as diferenças conhecidas. O port ainda é experimental e sem homologação fiscal.

## Uso

```toml
[dependencies]
acbr-dfe = { git = "https://github.com/kodexx-pro/acbr.git", branch = "rust" }
acbr-validador = { git = "https://github.com/kodexx-pro/acbr.git", branch = "rust" }
acbr-util = { git = "https://github.com/kodexx-pro/acbr.git", branch = "rust" }
acbr-ibge = { git = "https://github.com/kodexx-pro/acbr.git", branch = "rust" }
acbr-consulta-cnpj = { git = "https://github.com/kodexx-pro/acbr.git", branch = "rust" }
acbr-cep = { git = "https://github.com/kodexx-pro/acbr.git", branch = "rust" }
acbr-boleto = { git = "https://github.com/kodexx-pro/acbr.git", branch = "rust" }
```

```rust
use acbr_validador::{validar_cpf, validar_cnpj, validar_gtin, validar_cep};

assert!(validar_cpf("529.982.247-25").is_ok());
assert!(validar_cnpj("11.222.333/0001-81").is_ok());
assert!(validar_gtin("7894900011517").is_ok());
assert!(validar_cep("88000-000", "SC").is_ok());
```

Exemplo de utilitários:

```rust
use acbr_util::{date_to_iso8601, string_to_float, translate_string};

assert_eq!(string_to_float("1.234,56"), Ok(1234.56));
assert_eq!(date_to_iso8601(25569.0).as_deref(), Some("1970-01-01"));
let cp1252 = translate_string(&[0xD5], 1252, 858).unwrap();
assert_eq!(cp1252, [0x80]); // CP858 -> CP1252
```

Exemplo DFe com `AAMM` e código numérico já definidos:

```rust
use acbr_dfe::{gerar_chave_acesso, validar_chave};

let chave = gerar_chave_acesso(35, "2611", "11222333000181", 55, 1, 1, 1, 12345678, None).unwrap();
assert!(validar_chave(&chave));
```

Para a emissão integrada de boleto, configure um `Cedente`, um `Titulo` e o adaptador do banco. O emissor retorna os dados originais e as duas representações para pagamento:

```rust
use acbr_boleto::{Cedente, EmissorBoleto, ItauLayout};

let emissor = EmissorBoleto::new(cedente, ItauLayout {
    carteira: "109".into(),
    nosso_numero: "12345678".into(),
    nosso_numero_dv: "0".into(),
    agencia: "1234".into(),
    conta: "12345".into(),
    conta_dv: "6".into(),
});
let boleto = emissor.emitir(&titulo)?;
println!("{}", boleto.linha_digitavel);
```

Este fluxo cobre emissão em memória; layouts bancários, CNAB, web services e impressão ainda não têm paridade completa. Confira a [revisão ACBrBoleto](docs/ACBRBOLETO_REVIEW.md) antes de usar cada banco.

As funções retornam `Result<(), ValidationError>`. A struct `Validador` permite selecionar tipo, documento, complemento, caracteres ignorados, ajuste de tamanho e vazio permitido; `validar_com_evento` recebe um callback Rust com a categoria de erro. Os valores de erro são categorias próprias de Rust, não as mensagens do ACBr. O recorte usa as opções padrão do componente: remove `.`, `/` e `-`, converte letras ASCII para maiúsculas, não completa o tamanho nem permite valor vazio. Não generalize essa API para todas as configurações possíveis do ACBr. Para CNS, a implementação rejeita explicitamente caracteres não ASCII para evitar falhas em limites UTF-8; a equivalência com a referência nesses casos não foi estabelecida.

Para obter as propriedades equivalentes a `MsgErro`, `DoctoValidado` e `DigitoCalculado`, com a opção equivalente a `ExibeDigitoCorreto`:

```rust
use acbr_validador::{TipoDocumento, Validador};

let validador = Validador {
    tipo: TipoDocumento::Cpf,
    documento: "529.982.247-24".into(),
    ..Default::default()
};
let resultado = validador.validar_detalhado(true);
assert!(!resultado.valido);
assert_eq!(resultado.documento_validado, "52998224724");
assert_eq!(resultado.digito_calculado, "25");
assert_eq!(resultado.mensagem, "CPF inválido... Dígito calculado: 25");

// O callback recebe a mensagem quando a validação falha.
let resultado = validador.validar_detalhado_com_evento(true, |mensagem| {
    eprintln!("{mensagem}");
});
assert!(resultado.is_err());
```

O callback é texto UTF-8 e a falha é retornada em `Result`, preservando o resultado detalhado; não são exceções nem eventos binários Delphi. A categoria `erro` é uma classificação Rust e não substitui a mensagem. O comportamento de codificação de textos pode depender da plataforma de origem.

Crates Git podem ser fixadas por `rev` em vez de `branch`; mantenha `Cargo.lock` no projeto consumidor.

## Testes

```bash
git clone --single-branch --branch rust https://github.com/kodexx-pro/acbr.git acbr-rust
cd acbr-rust
cargo test --workspace
```

Para comparações diferenciais, instale Python 3 e Free Pascal e aponte para um clone do espelho contendo os commits identificados em [NOTICE.md](NOTICE.md):

```bash
export ACBR_MIRROR_DIR=/caminho/para/o/clone-do-espelho
python3 scripts/verify_differential.py
python3 scripts/verify_util_differential.py
python3 scripts/verify_validador_differential.py
python3 scripts/verify_format_differential.py
python3 scripts/verify_calc_differential.py
```

Os scripts individuais compilam funções ou métodos Pascal extraídos com adaptadores. Para compilar a **unit completa**, é necessário Lazarus com as unidades de desenvolvimento, Free Pascal com FCL e os fontes originais disponíveis no espelho. Em Ubuntu 24.04, os pacotes usados na VPS são `fp-compiler`, `fp-units-fcl` e `lazarus-src-3.0` (com `--no-install-recommends`). Depois execute:

```bash
export ACBR_MIRROR_DIR=/caminho/para/o/clone-do-espelho
# Opcional se o Lazarus estiver em outro caminho:
export LAZARUS_DIR=/usr/lib/lazarus/3.0
scripts/verify_full_component.sh
```

Na VPS Linux ARM64, a unit completa coincidiu com o Rust em **130.976 validações**, **15.000 formatações** e **12.000 cálculos** e **20.210 resultados detalhados**, incluindo mensagens, documento, dígito e callback. O corpus é determinístico e não prova equivalência para toda entrada ou plataforma. A revisão detalhada está em [ACBRVALIDADOR_REVIEW.md](docs/ACBRVALIDADOR_REVIEW.md).

## Compatibilidade e origem

A função Pascal `ValidarCodigoUF` contém `91` sem o delimitador final na constante e retorna `false`; o port reproduz o comportamento, sem afirmar que seja a regra fiscal correta. CEP e prefixos GTIN reproduzem tabelas fixadas no ACBr e não consultam fontes online.

O cabeçalho original, a autoria, os caminhos e as revisões estão em [NOTICE.md](NOTICE.md). Os trechos citados declaram LGPL-2.1-or-later; consulte [LICENSE](LICENSE). Os avisos originais citam ainda origens específicas, incluindo JCL. Outras units devem ser examinadas antes de portá-las.

A adaptação automática por agentes ainda não foi implementada; atualmente o espelho SVN → Git é automático e os ports são desenvolvidos e verificados manualmente.
