# Licenças e atribuições de terceiros — RunnerAuto

Esta pasta centraliza os textos legais e os créditos de componentes de terceiros utilizados ou gerenciados pelo RunnerAuto.

## Escopo das licenças

- O arquivo `../LICENSE` é a licença MIT do código original do RunnerAuto. Ele permanece na raiz e não substitui licenças de terceiros.
- As fontes e o áudio incluídos no repositório possuem licenças próprias. Seus textos integrais originais estão copiados nesta pasta.
- As crates Rust são dependências de compilação/runtime declaradas em `../Cargo.toml` e travadas em `../Cargo.lock`. Seus textos legais devem ser obtidos dos pacotes-fonte efetivamente usados pelo build. O relatório `DEPENDENCIAS-NAO-LOCALIZADAS.md` registra os textos que não estavam disponíveis no cache local durante a auditoria.
- LarpCity, Larp AMD, LarpCity Neo, [Larp Zer0 AMD](https://github.com/Gatewayzero/larp-zer0-amd) (Gatewayzero, GPL-3.0-or-later), MiniXS, VODKA, [VODKA RDNA](https://git.gtahub.st/github/VGLALALA--vodka-rdna) (VGLALALA, GPL-3.0), Sherex AMD e JAXE são programas externos independentes. O RunnerAuto consulta seus repositórios e baixa seus pacotes sob demanda; não incorpora seus executáveis ou fontes ao binário do gerenciador. Os créditos correspondentes estão em `PORTS-AUTORES.md`, atualizado em conjunto com as notas upstream consultadas em 13/12/2026.

## Política de cópia

Os arquivos de licença nesta pasta devem conter o texto original integral, sem tradução, resumo ou alteração. Quando um pacote possui documentos legais adicionais (`NOTICE`, `COPYING`, `THIRD-PARTY-NOTICES` ou um `README` dedicado a licença/avisos), eles devem ser guardados em `LICENSES/<pacote>/` mantendo nomes e caminhos relativos originais.

Não crie licenças presumidas a partir apenas de um identificador SPDX. Se o pacote-fonte e seu texto legal não estiverem no checkout/cache local, registre o nome e a versão no relatório de ausências e obtenha a fonte oficial antes de publicar o instalador.

## Repetir a auditoria Cargo

1. Na raiz do projeto, execute `cargo fetch --locked` para preencher o cache de fontes do Cargo.
2. Execute `python tools/audit_licenses.py` (Python 3.11 ou mais recente).
3. Revise os arquivos copiados e o relatório `DEPENDENCIAS-NAO-LOCALIZADAS.md`.
4. Repita a análise para cada target suportado e para os instaladores efetivamente distribuídos. `Cargo.lock` pode conter resoluções específicas de outras plataformas e dependências transitivas de build; não assuma que uma única varredura genérica representa todo binário final.
5. Para publicar uma release binária do RunnerAuto, inclua `LICENSE`, `LICENSES/` e este aviso no pacote de código e no pacote de distribuição.

O script trabalha exclusivamente com o cache local: não acessa a internet e não cria textos legais fictícios. Ele também identifica `README` com seção de licença/avisos ou localizados em diretórios jurídicos (`LICENSES/`, `legal/`) e os copia com o nome original. Ele preserva `LICENSE` da raiz e os documentos mantidos manualmente nesta pasta.

## Conteúdo desta pasta

- `PORTS-AUTORES.md`: atribuições aos projetos externos, autores e bases upstream.
- `sherex-amd.txt` e `jaxe-gpl-3.0.txt`: texto integral da GNU GPL v3 (aplicável como GPL-3.0-or-later) para os projetos indicados; confirme também os avisos específicos incluídos em cada pacote.
- `DEPENDENCIAS-NAO-LOCALIZADAS.md`: inventário das dependências Cargo sem texto legal encontrado localmente.
- `doto.txt`, `poppins.txt`, `russo-one.txt`, `space-grotesk.txt`, `space-mono.txt`, `zilla-slab.txt`: licenças SIL Open Font License 1.1 das fontes incluídas. A assinatura atual do cabeçalho reutiliza `Poppins-BoldItalic.ttf`; Exo 2 ainda não está empacotada.

Este documento é uma referência de engenharia e distribuição, não aconselhamento jurídico. Antes de redistribuir um componente ou instalador, confirme os arquivos de licença, avisos e obrigações de código-fonte da versão exata que será distribuída.

Consulte também `../docs/DISTRIBUICAO-OPENSOURCE.md` para a lista de `Cargo.toml`, `Cargo.lock` e demais manifests dos projetos gerenciados. para o procedimento de publicação do código-fonte, instaladores e documentação legal que acompanha cada artefato.

- **Nanum Gothic** — fallback para coreano (Hangul), Copyright © 2010 NAVER Corporation; SIL Open Font License 1.1. Consulte `assets/fonts/OFL-NanumGothic.txt`.
- **Noto Sans Regular** — fallback de latim/cirílico; Copyright © 2010–2020 Google, sob SIL Open Font License 1.1. Consulte `assets/fonts/OFL-Noto.txt`.

## PengVIn 0.3.0

Créditos à equipe [PengVIn](https://radicle.network/nodes/iris.radicle.network/rad:z2K8fticzSEZb5PF9YDFk2GHY3V3b). O pacote de presets enviado identifica a licença [GPL-3.0-or-later](PengVIn.txt) e a revisão `bd66bedcb0c35edd55cee7e90a3a0a9e207dce47`. O [espelho indicado no pacote](https://git.gtahub.st/joshdude/PengVIn) documenta a procedência informada. A distribuição inclui tabelas reorganizadas em JSON, sem o executável, código do motor ou arquivos de jogo. A licença MIT do RunnerAuto não substitui a dos materiais de terceiros.
