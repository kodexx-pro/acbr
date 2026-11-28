# Revisão do port ACBrDFeUtil

Fonte principal: `Fontes/ACBrDFe/ACBrDFeUtil.pas`, SVN r49417, com dependências ACBrUtil/ACBrValidador da revisão r49422.

## Cobertura implementada

- Formatação de número fiscal e chave de acesso; geração do código numérico e da chave a partir dos campos normalizados.
- Dígitos de chave e município; validação de UF/município, código de país, serviços, modelo, AAMM e municípios com exceção histórica.
- Validação de DIDSI, DIRE, RE, Drawback, SUFRAMA, RECOPI, NVE, CPF/CNPJ/IE/ISUF/GTIN, chave, protocolo e recibo.
- Extração de modelo, UF, documento, série, número, código, tipo de emissão e dígito; busca de chave/protocolo/recibo em mensagens.
- Hash CSRT e hash de dados/arquivo com SHA-1 + Base64.
- Consulta de municípios a partir do arquivo `ACBrIBGE.txt` entregue pelo consumidor.
- Detecção lexical de assinatura, URI XML e extração do grupo DFe.

## Diferenças e limites conhecidos

- As APIs retornam `Option`/`Result`/`bool` e usam strings UTF-8; elas não reproduzem classes, exceções nem ABI do Delphi.
- `gerar_chave_acesso` recebe `AAMM`; `gerar_chave_acesso_datetime` deriva o período de um `TDateTime` numérico. Código `0`/`-1` aciona geração pseudoaleatória sob `std`; valores `<= -2` mantêm o código zerado, como no Pascal. A conversão usa o mesmo offset de UF sem alterar a data.
- `TabelaIbge` precisa receber o conteúdo de uma tabela compatível com `ACBrIBGE.txt`; a crate não embute uma cópia mutável dos dados de municípios.
- `obter_dfe_xml` e `encontrar_uri` são operações textuais, não parser XML com namespace/C14N. Não use esses helpers para validar assinaturas XML.
- `signature_element()` retorna string vazia porque o corpo ativo de `SignatureElement` no Pascal de referência está comentado. A assinatura criptográfica/canonicalização XML não foi implementada.
- `DataHoraTimeZoneModoDeteccao` recebe `TACBrDFe` no Pascal; o Rust oferece uma adaptação que recebe `TimeZoneConf` e o offset local explicitamente, sem depender das classes do componente.
- Hashes e validações foram comparados com algoritmos da fonte e têm testes locais; ainda falta executar uma suíte diferencial contra FPCUnit para todo o corpus da unit.

## Testes executados

Os testes Rust exercitam chaves, dígitos, validações, hash CSRT/dados, XML lexical e carregamento da tabela IBGE. Isso não comprova paridade integral em todos os documentos fiscais nem homologação SEFAZ. O CI da branch verifica Linux e Windows após o push.
