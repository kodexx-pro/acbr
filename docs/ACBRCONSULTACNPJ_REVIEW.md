# Revisão do port ACBrConsultaCNPJ

## Escopo

Port independente das units ACBrConsultaCNPJ.pas, ACBrConsultaCNPJ.WS.pas e quatro implementações de provedor em Fontes/ACBrTCP/ACBrConsultaCNPJ, snapshot do espelho ACBr no commit 725d2b87b8b0ba135502c5ea9a98e60906b49751 (SVN r49422). Os cabeçalhos declaram LGPL-2.1-or-later e autoria de Daniel Simoes de Almeida, com colaboração de Victor H Gonzales.

O crate acbr-consulta-cnpj consulta BrasilAPI, ReceitaWS, CNPJWS e Minha Receita. Não implementa o antigo fluxo de tela/captcha; na revisão de origem, Consulta só seleciona WebServices e Captcha está obsoleto e sem utilidade.

## Cobertura

| Componente Delphi | Rust |
| --- | --- |
| TACBrCNPJProvedorWS | Provider::{None, BrasilApi, ReceitaWs, CnpjWs, MinhaReceita}. |
| Consulta, validação CNPJ e Clear | ConsultaCnpj::consulta, clear; valida pelo acbr-validador e retorna Result<bool, ConsultaError>. |
| ACBrConsultaCNPJWS.SendHttp, proxy, headers | HttpRequest, HttpResponse, HttpTransport::send; o aplicativo seleciona TLS, timeout, retry e proxy efetivo. |
| Provedores e autenticação | BrasilAPI pública; ReceitaWS token Bearer e sufixo /days/{DefasagemMaximo}; CNPJWS público ou comercial com header x_api_token; Minha Receita. |
| ParserWS e dados expostos | Company, Shareholder, CivilDate; CNAEs, endereço, situação, datas, Simples/MEI, capital social, inscrição estadual, código IBGE e QSA. |
| HTTPResponse, HTTPResultCode | Campos homônimos em snake_case; preservam corpo e status HTTP retornados. |
| IBGE_UF | Company::ibge_uf(), extrai os dois primeiros caracteres do código do município. |
| Usuario, Senha, Proxy*, DefasagemMaximo | Campos públicos de configuração. A senha não é enviada pelos provedores da unit; token/usuário é usado conforme cada API. |
| PesquisarIBGE, IniServicos, opção de remover espaços e captcha | Campos de compatibilidade documentados. A revisão da unit não usa essas opções na consulta por provedores; Captcha é legado. |

A implementação valida o CNPJ original e o normaliza para apenas dígitos antes de montar a URL. Respostas JSON dos quatro provedores são adaptadas para o modelo comum; campos ausentes ficam vazios/zerados, como nas propriedades da resposta Pascal.

## Uso

    [dependencies]
    acbr-consulta-cnpj = { git = "https://github.com/kodexx-pro/acbr.git", branch = "rust" }

    use acbr_consulta_cnpj::{ConsultaCnpj, HttpRequest, HttpResponse, Provider};

    let transport = |request: &HttpRequest| -> Result<HttpResponse, String> {
        // Faça GET com seu cliente HTTP, proxy e política TLS.
        // Retorne o status, corpo UTF-8 e texto de status.
        let _url = &request.url;
        Err("conecte aqui seu cliente HTTP".to_owned())
    };
    let mut consulta = ConsultaCnpj::new(transport);
    consulta.provider = Provider::BrasilApi;
    consulta.proxy_host = "proxy.local".into();
    consulta.proxy_port = "8080".into();
    // consulta.consulta("11.222.333/0001-81")?;
    # Ok::<(), acbr_consulta_cnpj::ConsultaError>(())

O crate não abre conexões por conta própria. O transporte recebe método, URL, headers, campos de proxy e deve retornar a resposta HTTP. Assim, a aplicação escolhe a biblioteca de rede, TLS/certificados, timeout, compressão e retry. Os provedores atuais fazem GET e esperam JSON.

## Diferenças e limites conhecidos

- TACBrConsultaCNPJ é um componente Delphi com RTTI, eventos e propriedades; o crate expõe structs Rust sem ABI Delphi.
- OnSolicitarCaptcha, TStream, TStrings, o arquivo ACBrConsultaCNPJServicos.ini e chamadas de tela/web scraping não fazem parte do fluxo funcional dos quatro provedores dessa revisão.
- Datas são Option<CivilDate> e aceitam ISO YYYY-MM-DD ou DD/MM/YYYY; não usam TDateTime/serial Delphi.
- Erros HTTP, erro de transporte e JSON inválido são ConsultaError; mensagens podem diferir do texto Delphi e dos serviços.
- A unidade Pascal usa os esquemas e endpoints do snapshot r49422. Serviços, campos, autenticação e limites dos fornecedores podem mudar sem alteração no ACBr; confira as condições atuais de cada provedor antes de usar em produção.
- A rotina de validação vem da crate acbr-validador; nenhuma consulta externa é usada para validar o dígito do CNPJ.
- Testes usam fixtures simuladas e não fazem chamadas aos provedores. CI Linux/Windows verifica compilação e comportamento local, mas não disponibilidade, contrato vivo ou equivalência em todas as respostas.

## Verificação

Os testes exercitam validação, configuração de URL/autenticação, mapeamento dos quatro provedores, datas, QSA/inscrições estaduais e erros HTTP. Execute cargo test -p acbr-consulta-cnpj ou cargo test --workspace.
