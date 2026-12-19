# RunnerAuto 1.3.4 | Compilação e auditoria

Esta entrega consolida as alterações de desempenho, interface e segurança na versão 1.3.4, ainda não publicada. Os novos padrões de monitoramento, a remoção das referências manuais, o menu PRESET e os ajustes visuais do histórico e dos controles alteram os executáveis; use apenas os hashes do pacote consolidado. Não há commit ou atestado do GitHub associado a estes arquivos. O fluxo de CI está pronto para validação no repositório.

## Como repetir

Em uma cópia limpa no Linux x86_64 (CI em Ubuntu 24.04), use rustup, GCC, Python 3.11 ou superior, 7z com suporte a NSIS, curl, dpkg-deb, tar e Git. Reserve espaço para duas compilações sucessivas e acesso aos repositórios de dependências. Na raiz, execute

```bash
rustup toolchain install 1.100.1 --profile minimal --target x86_64-pc-windows-gnu
export RUSTUP_TOOLCHAIN=1.100.1
cargo test --locked
bash scripts/release/tools.sh
(cd dist/reproducible && sha256sum -c SHA256SUMS.txt)
```

Guarde resultados anteriores fora de dist/reproducible. O script verifica os oito pacotes da cadeia MinGW e NSIS com scripts/release/toolchain.sha256, confere o cache do Cargo e recompila duas vezes com Cargo.lock congelado. Mantém a pasta relativa target e normaliza caminhos e datas. Mudar o caminho de saída alterou os bytes em um ensaio. A comparação vale para esta receita e ambiente. Os scripts nativos de Windows e o MSI ficam fora da comparação.

Com o código publicado, execute Verified RunnerAuto Windows builds manualmente em Actions. A tag v1.3.4 deve corresponder ao Cargo.toml e aciona também o atestado de procedência. Confira o commit, a execução e as ferramentas em build.txt. O atestado do GitHub e o SHA-256 têm funções diferentes da assinatura Authenticode. Nenhuma assinatura foi aplicada nesta entrega.

## Evidências locais

Dois builds locais com o mesmo layout produziram arquivos idênticos. Os SHA-256 da entrega são

```text
039567639ad905d8dc63ea5224203d84bef39fa1f782a5a480ce42663c5a5517  RunnerAuto-setup-x64.exe
c298990a9890c9362e405588b3bc27079dbb5bc48c1b5652db270204b7b4b19e  RunnerAuto-portable.exe
```

O instalador NSIS tem inicializador x86 e aplicativo x64 idêntico ao portátil. O 7z indicou BadCmd=13 na interpretação do script, mas permitiu extrair e comparar o executável. A auditoria estática em audit.json cobre o inventário, arquitetura, presença de tabela de certificado e comparação do aplicativo. Não comprova ausência de malware nem identifica a regra do antivírus.

Em dependencies.json constam as verificações dos 524 pacotes do Cargo e do PresentMon. Para 121 referências de arquivos e 19 de pacotes de SDK foi conferida a estrutura dos hashes. Os downloads externos são verificados quando usados, conforme a disponibilidade do digest. Consulte SECURITY.md para os limites.

Os testes locais tiveram 362 aprovações, quatro ignorados e nenhuma falha. A checagem de compilação cobriu Linux e Windows GNU x64. Antes de publicar, em uma máquina Windows de teste com conta comum, valide a instalação em %LOCALAPPDATA%\\RunnerAuto, o atalho, a atualização de uma instalação anterior, a preservação de dados e a desinstalação. Confira também a rejeição de um download alterado e o fluxo manual quando a política local bloquear o PowerShell. Estes testes em Windows ainda estão pendentes.

## Localização

A auditoria de interface e catálogo verificou 695 chaves de chamadas localizadas, 1.779 entradas por idioma (pt-BR, en-US e es-ES), 35 chaves do monitoramento e 55 chamadas de notificações. Nenhuma chave ausente, diferença entre catálogo modular e embutido ou incompatibilidade de tradução das chamadas diretas foi encontrada. Os relatórios estão em assets/i18n/ui-audit-report.json e no arquivo de auditoria incluído nesta entrega. Identificadores técnicos e mensagens de diagnóstico originais podem manter seus termos de origem.

## Amostra pública anterior

Para comparação, na versão pública 1.3.3, o aplicativo extraído do instalador também coincidiu com o portátil, sem assinatura. Os hashes dessa versão são

```text
a4dab571414a2f2a4a338002c8425f8ade5ca5c6643983942b273fa50f4e08de  RunnerAuto-setup-x64.exe
b4b85c667b9542d48e940b2539e837698fa17512fc9a4e5153b37732c37f438e  RunnerAuto-portable.exe
```

Não há confirmação de que essa seja a amostra exata do alerta. Guarde o nome da detecção, ID e hash do arquivo sinalizado para comparar com a análise do fornecedor.
