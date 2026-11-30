# Revisão do port `ACBrIBGE`

## Escopo

Port independente da unit `Fontes/ACBrTCP/ACBrIBGE.pas`, snapshot SVN `r49422` do espelho ACBr registrado em [NOTICE.md](../NOTICE.md). A fonte declara LGPL-2.1-or-later. O crate `acbr-ibge` não usa componentes Delphi nem define ABI compatível com Delphi.

## Cobertura implementada

| API Pascal / comportamento | Rust |
| --- | --- |
| `TACBrIBGEUF`, `TACBrIBGECidade`, `AsString` | `IbgeUf`, `IbgeMunicipality`, `as_string` / `from_string`; mantém os registros pipe-delimited usados pelo cache. |
| Listas de UFs/municípios, ordenação e busca | Vetores públicos do client; `sort_ufs_by_code/name`, `sort_municipalities_by_code/name`; busca por código, UF e nome (exata ou prefixo), com ordenação determinística. |
| `ObterUFs`, `ObterCidades` geral/por código | `fetch_ufs`, `fetch_municipalities`, `fetch_municipalities_uf`. |
| Estatísticas de área e população de UF/cidade | `fetch_uf_statistics`, `fetch_municipality_statistics`, `fetch_uf_municipality_statistics`, `fetch_municipality_statistics_list`. A busca em lote limita cada requisição a 25 municípios, como o componente. |
| `IgnorarCaixaEAcentos` | `ignore_case_accents` e normalização de busca/cache; use `set_ignore_case_accents` para invalidar a leitura de cache já feita. |
| `CarregarCache`, `SalvarCache`, idade máxima e hooks | `load_cache`, `save_cache`, `set_cache_ttl`, `set_cache_file`, `set_cache_callbacks`. Cache texto mantém o formato serializado da unit. |
| `SalvarCidades` em lista/arquivo | `export_municipalities_text`, `save_municipalities_file`, e `cache_text`. |
| `OnBuscaEfetuada` | `set_on_search`, callback chamado após os métodos `search_*`. |
| HTTP/TLS e descompressão | `HttpTransport::get` injetável recebe a URL e devolve texto JSON já decodificado/descomprimido. A aplicação seleciona cliente, timeout, TLS, política de retry e descompressão. |

## Uso

```toml
[dependencies]
acbr-ibge = { git = "https://github.com/kodexx-pro/acbr.git", branch = "rust" }
```

```rust
use acbr_ibge::{IbgeClient, HttpTransport};

struct Http;
impl HttpTransport for Http {
    fn get(&mut self, url: &str) -> Result<String, String> {
        // Faça GET com sua implementação HTTP e retorne o JSON UTF-8.
        Err(format!("configure o transporte para {url}"))
    }
}

let mut ibge = IbgeClient::new(Http);
ibge.ignore_case_accents = true;
let municipios = ibge.search_name("Chapecó", Some("SC"), true)?;
# Ok::<(), acbr_ibge::IbgeError>(())
```

O crate não embute cliente HTTP: o consumidor precisa fornecer `HttpTransport` e descompactar gzip/deflate antes de retornar o corpo. Isso evita dependência de runtime e permite usar a mesma lógica em Linux e Windows. O padrão de cache é `ACBrIBGE.txt`; pode ser desativado com `set_cache_file(None)`, por exemplo, em testes ou aplicações que armazenam o conteúdo pelos callbacks.

## Diferenças e limites conhecidos

- A classe Delphi é componente visual/RTTI baseado em `TACBrHTTP`; o client Rust é uma struct genérica e síncrona. A aplicação injeta o transporte e decide como executar chamadas síncronas em seus próprios workers/threads.
- Não são portados `TStrings`, `TStream`, `TComponent`, atributos de plataforma nem `TACBrHTTP`. Use `Vec<String>`, bytes/arquivos e closures Rust.
- Estatísticas usam o último valor por ano conforme recebido no JSON; áreas são `f64`, populações são inteiros truncados como na origem.
- A normalização de acentos cobre caracteres latinos pré-compostos comuns. Não aplica normalização Unicode canônica completa para marcas combinantes.
- O parser aceita as estruturas de localidade antiga (`microrregiao/mesorregiao/UF`) e nova (`regiao-imediata/regiao-intermediaria/UF`) retornadas pelo serviço IBGE. Se o serviço alterar o contrato, revise fixtures e parser.
- Assim como no cache original, o formato separado por `|` não escapa esse caractere em nomes. Linhas malformadas são ignoradas na leitura do arquivo cache para reproduzir o comportamento tolerante da unit.
- O componente Pascal faz a descompressão HTTP. O transporte Rust deve entregar JSON já descomprimido; credenciais, proxy, TLS, timeout e retentativas ficam sob controle do aplicativo.
- O espelho usa revisão identificada; os endpoints são serviço externo vivo. Os testes são determinísticos com respostas simuladas e não consultam o IBGE.

## Verificação

Cobertura automatizada no crate inclui formato dos registros, parse do cache, resposta simulada de UFs/municípios, busca exata/prefixo, normalização de acentos e rejeição de linha inválida. O conjunto completo é executado por `cargo test --workspace`; o workflow CI executa Linux e Windows. Esses testes não são homologação de serviço nem provam paridade para todo JSON histórico.
