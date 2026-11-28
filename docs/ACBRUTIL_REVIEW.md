# Revisão do port ACBrUtil

Fonte de referência: snapshot `trunk2` fixado no SVN r49422, conforme `NOTICE.md`. O objetivo desta crate é oferecer equivalentes Rust portáveis das rotinas comuns, sem imitar ABI, classes ou exceções do Delphi.

## Units revisadas

| Unit Pascal | Port Rust | Diferenças e limites |
| --- | --- | --- |
| `ACBrUtil.Strings` | Funções de texto, filtros, padding, codificação explícita e codepages suportadas em `acbr-util` | `TStringList`/arrays dinâmicos são `Vec`; posição/contagem de strings usa tipos Rust; o texto nativo é UTF-8, sem codepage implícita do SO. |
| `ACBrUtil.Base` | Formatação/conversão numérica, EAN-13, códigos UF, datas e verificações simples | `RttiSetProp` não tem equivalente genérico em Rust; sobrecargas Delphi que lançam exceções retornam `Result` ou `bool`. `AscToString` é exposta como `asc_to_string` com bytes explícitos. Formatação cobre os formatos ACBr de uso comum. |
| `ACBrUtil.Compatibilidade` | Arredondamento, condição, busca em string, conjunto de caracteres e `FormatSettings` | `TBytesStream` é representado por `Cursor<Vec<u8>>`; propriedades RTL específicas não são replicadas. |
| `ACBrUtil.DateTime` | `TDateTime` numérico, calendário, Páscoa/Carnaval, dias úteis, ISO 8601, offset, UTC/UF, fusos e conversões Unix | `TTimeZoneConf` é um valor Rust, não singleton Delphi. Formatos personalizados cobrem tokens usuais; parsing dependente de locale e callbacks globais do componente precisam ser adaptados no consumidor. O offset do sistema usa `chrono` quando `std` está habilitado. |
| `ACBrUtil.FilesIO` | Arquivos/diretórios, busca wildcard simples, CRC, compressão ZLib, cópia, leitura, escrita, comandos, URL, checks de conteúdo e caminhos | `InPort`/`OutPort`, bloqueio/foreground de janela, desligamento, carregamento `InpOut`, detalhes de erro do Windows e versão de executável dependem do SO/driver e não têm equivalente portátil nesta crate. As rotinas portáveis incluem exclusão com tentativas (`try_delete_file`), leitura/gravação, compactação, cópia, busca e execução de processos. |
| `ACBrUtil.XMLHTML` | XML/HTML, declaração XML, tags, entidades ACBr, escapes, URL e remoção de tags | `&str` já é UTF-8; conversão ANSI implícita deve ser feita com a API explícita de codepage. `StripHTML` é a remoção de tags do ACBr, não um parser HTML5. |
| `ACBrUtil.Siscomex.TabelaURF` | 170 pares URF/descrição e classificação por prefixo | Dados fixos correspondem somente à revisão de referência. |
| `ACBrUtil.pas` | Reexports no crate | O crate não reproduz nomes de unit, namespaces, overload resolution ou ABI do Delphi. |

## Units de integração Delphi

`ACBrUtil.FPDF.pas` e `ACBrUtil.FR.pas` estendem classes e datasets específicos de FPDF/FastReport/Lazarus. Elas não formam uma API utilitária independente e não foram convertidas como substitutos desses frameworks. Integrações equivalentes exigem crates e decisões próprias de biblioteca de relatório.

## Validação executada

As funções adicionadas têm testes unitários Rust para conversão numérica, calendários, fuso brasileiro histórico, codepages DOS, tabela URF, XML/entidades, filesystem e round-trip ZLib. `cargo test --workspace` e `cargo check -p acbr-util --no-default-features` devem permanecer verdes. O workflow CI também executa a suíte em Linux e Windows. Esses testes não demonstram paridade integral com todas as entradas do Delphi; a suíte diferencial existente cobre apenas as rotinas de strings já incluídas no script.
