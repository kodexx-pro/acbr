# Revisão do port ACBrCEP

## Escopo

Port baseado em `Fontes/ACBrTCP/ACBrCEP.pas` no snapshot do espelho ACBr `6ee2f9617f3c8ac9ed5cfe2775509b8e32f0a47c` (SVN `trunk2`). Implementado em `crates/acbr-cep`.

A API cobre consulta por CEP e consulta por logradouro conforme os provedores implementam na unit original. Estão modelados os dados `CEP`, tipo e nome do logradouro, complemento, bairro, município, UF, código IBGE, altitude, latitude e longitude; `ibge_uf()` deriva o prefixo do código municipal.

## Provedores

| Serviço ACBr | Rust | CEP | Logradouro | Formato/autenticação |
| --- | --- | ---: | ---: | --- |
| BuscarCEP | `BuscarCep` | Sim | Sim | Query string codificada |
| CEPLivre | `CepLivre` | Sim | Sim | CSV; chave |
| República Virtual | `RepublicaVirtual` | Sim | Não | XML |
| Bases4you | `Bases4you` | Sim | Não | SOAP/XML; chave |
| RN Soluções | `RnSolucoes` | Sim | Sim | POST/XML; chave |
| KingHost | `KingHost` | Sim | Não | XML; chave |
| ByJG | `ByJg` | Sim | Sim | Resposta pipe/CSV; usuário e senha |
| Correios | `Correios` | Sim | Não | SOAP/XML, mesmo adaptador SIGEP |
| DevMedia | `DevMedia` | Sim | Não | XML; chave |
| ViaCEP | `ViaCep` | Sim | Sim | JSON |
| Correios SIGEP | `CorreiosSigep` | Sim | Não | SOAP/XML, credenciais |
| CEP Aberto | `CepAberto` | Sim | Sim | JSON; token |
| WSCep | `WsCep` | Sim | Não | XML; chave |
| OpenCEP | `OpenCep` | Sim | Não | JSON |
| BrasilAPI | `BrasilApi` | Sim | Não | JSON |
| CEP AwesomeAPI | `CepAwesomeApi` | Sim | Não | JSON |

Os nomes Pascal e o alias `wsCorreios` permanecem reconhecíveis. `Correios` e `CorreiosSIGEP` usam o adaptador SIGEP, conforme `SetWebService` na fonte. Busca de logradouro em serviço que não a implementa retorna `UnsupportedSearch`.

## Uso

A crate recebe `HttpTransport` por injeção, para funcionar com o cliente HTTP escolhido pela aplicação e para permitir testes sem chamadas externas. O closure abaixo ilustra a interface; em produção, conecte um cliente HTTP real que aplique método, URL, cabeçalhos, corpo, proxy e timeout.

```toml
[dependencies]
acbr-cep = { git = "https://github.com/kodexx-pro/acbr.git", branch = "rust" }
```

```rust
use acbr_cep::{CepClient, CepProvider, HttpRequest, HttpResponse};

fn main() -> Result<(), acbr_cep::CepError> {
let mut cep = CepClient::new(|request: &HttpRequest| {
    // Substitua por seu cliente HTTP. A resposta deve conter status e corpo.
    let _ = request;
    Ok::<_, String>(HttpResponse {
        status: 200,
        status_text: "OK".into(),
        body: r#"{"cep":"89801-000","logradouro":"Rua A","bairro":"Centro","localidade":"Chapecó","uf":"SC","ibge":"4204202"}"#.into(),
    })
});
cep.provider = CepProvider::ViaCep;
cep.buscar_por_cep("89801-000")?;
assert_eq!(cep.addresses[0].municipio, "Chapecó");
Ok(())
}
```

Configure `access_key`, `username`, `password` e propriedades de proxy no `CepClient` conforme o serviço. A opção de resolver IBGE é uma closure injetável, evitando acoplamento com a crate ACBrIBGE.

## Diferenças e limites

- O port é uma API Rust independente; não oferece componentes visuais, propriedades Delphi, `TACBrSocket` ou ABI Delphi.
- Transporte HTTP, configuração TLS, timeout, política de retry e proxy efetivo ficam a cargo do adaptador `HttpTransport` do consumidor.
- A consulta externa de IBGE é opcional e injetada; o default não faz uma segunda chamada automática.
- Parsers seguem os formatos implementados na revisão indicada. Os endpoints de terceiros podem estar indisponíveis, mudar autenticação ou alterar schemas; as URLs são as constantes históricas do ACBr, não uma garantia de disponibilidade atual.
- Erros de transporte, status HTTP, seleção do provedor, credenciais e parsing são representados por `CepError`.

## Verificação

Testes unitários usam transportes simulados e fixtures; não acessam os provedores externos. As verificações do workspace e CI Linux/Windows são acompanhadas no commit do corte.
