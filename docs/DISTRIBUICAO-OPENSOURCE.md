# Distribuição open source e conformidade de terceiros — RunnerAuto

**Versão de referência:** RunnerAuto 0.2.36  
**Última revisão dos créditos upstream:** 11 de dezembro de 2026

Este documento define como publicar o código-fonte e os instaladores do RunnerAuto sem misturar a licença do gerenciador com as licenças dos programas externos que ele instala. É uma política operacional do projeto, não aconselhamento jurídico.

## 1. Licença do RunnerAuto

- Preserve o arquivo `LICENSE` na raiz. Atualmente ele contém a licença MIT do código original do RunnerAuto.
- Não substitua o `LICENSE` principal pela licença de um port externo.
- Mantenha `Cargo.toml`, `Cargo.lock`, `README.md`, `CHANGELOG.md`, `LICENSES/`, `docs/`, `assets/` e os scripts de build no repositório público do código-fonte.
- O número de versão deve ser sincronizado em `Cargo.toml`, no bloco `runnerauto` do `Cargo.lock`, em `packager.json`, no cabeçalho do README e no User-Agent da aplicação.

## 2. Estrutura legal padrão

```text
RunnerAuto/
├── LICENSE                         # MIT do RunnerAuto; preservado na raiz
├── LICENSES/
│   ├── README.md                   # Política e instruções de auditoria
│   ├── PORTS-AUTORES.md            # Autores, projetos-base, forks e recomps
│   ├── DEPENDENCIAS-NAO-LOCALIZADAS.md
│   ├── <dependencia>.txt           # Texto de licença original, quando localizado
│   └── <dependencia>/              # NOTICE/COPYING/README legal extra, se existir
├── docs/
│   └── DISTRIBUICAO-OPENSOURCE.md
├── Cargo.toml
└── Cargo.lock
```

Para crates Rust, `tools/audit_licenses.py` percorre o grafo alcançado pelas dependências de produção e copia os documentos legais a partir do cache local do Cargo. O script não consulta a internet nem inventa termos. Quando há versões com licenças diferentes, mantenha os textos separados por versão dentro de `LICENSES/<crate>/<versão>/` e use o arquivo de índice gerado para apontar a localização. Dependências sem texto local devem permanecer listadas em `LICENSES/DEPENDENCIAS-NAO-LOCALIZADAS.md` até a revisão ser concluída.

As fontes e o áudio que já acompanham o repositório têm suas licenças originais em `LICENSES/*.txt`; avisos adicionais permanecem em subpastas com seus nomes originais. Não traduza, resuma ou reescreva textos legais.

## 3. Manifests, lockfiles e escopo das dependências

O RunnerAuto é um aplicativo Rust. Os manifestos que controlam seu executável são `Cargo.toml` e `Cargo.lock`; `packager.json` controla o empacotamento NSIS/WiX. Não existem `package.json`, `pyproject.toml`, `requirements.txt` ou `go.mod` na raiz deste projeto. `winresource` está em `[build-dependencies]`, portanto é ferramenta de compilação, não dependência de produção/runtime. `cargo-packager` é uma ferramenta externa de empacotamento instalada no ambiente de release, não uma biblioteca carregada pelo RunnerAuto em execução.

Os ports gerenciados têm cadeias de dependências próprias e não são transitivos do `Cargo.lock` do RunnerAuto. Para cada release distribuída/instalada, audite os manifests no commit/tag efetivamente usado:

| Projeto/port | Manifestos e arquivos para revisão | Observações |
|---|---|---|
| RunnerAuto | [`Cargo.toml`](../Cargo.toml), [`Cargo.lock`](../Cargo.lock), [`packager.json`](../packager.json) | `Cargo.toml` separa `[dependencies]` de `[build-dependencies]`; o inventário Cargo da pasta `LICENSES/` considera o grafo de produção. |
| LarpCity | [`Cargo.toml` upstream](https://github.com/larpcity/larp/blob/main/Cargo.toml), [`Cargo.lock`](https://github.com/larpcity/larp/blob/main/Cargo.lock), [`LICENSE`](https://github.com/larpcity/larp/blob/main/LICENSE) | Projeto Rust/workspace GPL-3.0-or-later; revisar crates e features no tag exato. |
| Larp AMD | [`repositório upstream`](https://github.com/iceboerg00/larp-amd), [`Cargo.toml`](https://github.com/iceboerg00/larp-amd/blob/main/Cargo.toml), [`Cargo.lock`](https://github.com/iceboerg00/larp-amd/blob/main/Cargo.lock), [`LICENSE`](https://github.com/iceboerg00/larp-amd/blob/main/LICENSE) | Fork do LarpCity com suas próprias alterações e conjunto de dependências. |
| MiniXS | [`Cargo.toml`](https://github.com/Androtim/MiniXS/blob/main/Cargo.toml), [`Cargo.lock`](https://github.com/Androtim/MiniXS/blob/main/Cargo.lock), [`LICENSE`](https://github.com/Androtim/MiniXS/blob/main/LICENSE), [`NOTICE`](https://github.com/Androtim/MiniXS/blob/main/NOTICE) | Projeto Rust; preserve o NOTICE do tag usado, inclusive atribuições por PR/commit. |
| VODKA | [`Cargo.toml`](https://git.gtahub.st/skuza/vodka/blob/main/Cargo.toml), [`Cargo.lock`](https://git.gtahub.st/skuza/vodka/blob/main/Cargo.lock), [`launcher/`](https://git.gtahub.st/skuza/vodka/tree/main/launcher), [`scripts/`](https://git.gtahub.st/skuza/vodka/tree/main/scripts), [`third-party/`](https://git.gtahub.st/skuza/vodka/tree/main/third-party), [`LICENSE`](https://git.gtahub.st/skuza/vodka/blob/main/LICENSE) | Projeto misto (Rust, HLSL e componentes do launcher/scripts); verificar manifests de cada subprojeto e avisos de runtimes baixados. |
| LarpCity Neo | [`repositório upstream`](https://github.com/larpcity/larpcity-neo), [`README e licença`](https://github.com/larpcity/larpcity-neo#licence-and-credits), [`THIRD-PARTY-NOTICES.md`](https://github.com/larpcity/larpcity-neo/blob/main/THIRD-PARTY-NOTICES.md) | Rewrite experimental em C++23; conferir o sistema de build e notices do commit/tag efetivamente usado. |

O RunnerAuto não clona o código-fonte desses ports no seu checkout, não compila seus binários e não incorpora suas crates ao seu próprio lockfile. Os links acima apontam para os manifests/lockfiles upstream consultados; um link para `main` é apenas um ponto de partida e não substitui o commit fixado na release. A auditoria local em `tools/audit_licenses.py` cobre exclusivamente o grafo Cargo de produção do RunnerAuto. A auditoria de cada port precisa ser repetida no clone do upstream correspondente, com seus caches e ferramentas próprios.

## 4. Ports e recomps externos

LarpCity, Larp AMD, LarpCity Neo, MiniXS e VODKA são projetos independentes. O RunnerAuto os consulta/instala sob demanda e não inclui seus executáveis dentro do binário principal ou do instalador do RunnerAuto. Os créditos públicos e a linhagem técnica estão em `LICENSES/PORTS-AUTORES.md`.

Compatibilidade gerenciada nesta versão:

| Port | Compatibilidade | Pasta
|---|---|---|
| MiniXS | Windows x64 · AMD e NVIDIA | `ports/AMD/MiniXS/` ou `ports/NVIDIA/MiniXS/` |
| VODKA | Windows x64 · NVIDIA ou AMD RDNA2+ experimental · AVX2 | `ports/NVIDIA/VODKA/` ou `ports/AMD/VODKA/` |
| Larp AMD | Conforme pacote AMD publicado pelo upstream | `ports/AMD/` |
| LarpCity / LarpCity Neo | Conforme release e GPU | `ports/AMD/` ou `ports/NVIDIA/` |

Não copie licenças de um port para outro nem trate o MIT do RunnerAuto como licença deles. Preserve qualquer `LICENSE`, `NOTICE`, `THIRD-PARTY-NOTICES.md`, checksum, texto de runtime ou crédito que venha no pacote upstream. O inventário de `LICENSES/PORTS-AUTORES.md` registra créditos encontrados nos READMEs; não substitui o `NOTICE` específico do commit/release distribuído.

### Ao distribuir um port externo junto com o RunnerAuto

Esta versão não empacota MiniXS/VODKA/Larp dentro do instalador principal. Caso uma release futura passe a incluir ou redistribuir qualquer um desses binários, a publicação deve ser bloqueada até que a equipe: (1) identifique o tag/commit exato usado; (2) inclua os textos de licença e avisos daquele artefato; (3) forneça acesso ao código-fonte correspondente, incluindo patches, scripts de build e shaders quando exigido pela licença; (4) preserve os avisos e créditos dos componentes integrados; e (5) valide os direitos dos runtimes/DLLs obtidos separadamente. O README atual do VODKA exige acesso equivalente ao código-fonte completo do build exato para cada release binária; não trate a GPL do executável como autorização para omitir esse material.

## 5. Conteúdo dos instaladores e da versão portátil

`packager.json` inclui como recursos do pacote `LICENSE`, `LICENSES/`, `README.md`, `CHANGELOG.md` e `docs/`. O cargo-packager coloca esses recursos ao lado do executável nos formatos NSIS e WiX utilizados pelo RunnerAuto. Os scripts `build_windows.bat` e `build_installers_windows.bat` também copiam os documentos para `dist/` e `release/`, para que a versão portátil não fique sem os avisos.

Depois de compilar, confira manualmente que cada artefato contém pelo menos:

- `RunnerAuto.exe` (ou o instalador);
- `LICENSE`;
- `LICENSES/README.md`;
- `LICENSES/PORTS-AUTORES.md`;
- `LICENSES/DEPENDENCIAS-NAO-LOCALIZADAS.md`;
- os arquivos `.txt` e avisos extras existentes em `LICENSES/`;
- `README.md`, `CHANGELOG.md` e `docs/`.

A configuração `resources` do cargo-packager coloca diretórios e arquivos de recursos na raiz do pacote NSIS/WiX. Verifique a estrutura do artefato final a cada atualização do cargo-packager.

## 6. Auditoria antes de publicar

1. Execute `cargo fetch --locked` na mesma máquina/ambiente usado para preparar a release.
2. Execute `python tools/audit_licenses.py`.
3. Revise `LICENSES/DEPENDENCIAS-NAO-LOCALIZADAS.md`; não publique alegando auditoria concluída se houver pacotes sem licença sem uma decisão documentada.
4. Revise as bibliotecas de sistema, dependências de build, fontes, áudio, ferramentas empacotadoras e runtimes que não estejam representados pelo grafo normal do Cargo.
5. Confira os avisos e os créditos das versões exatas dos ports obtidos. Atualize `LICENSES/PORTS-AUTORES.md` quando os upstreams alterarem seus READMEs/NOTICE.
6. Compile e teste com `cargo build --release --locked`, `cargo test --locked` e o script de empacotamento Windows.
7. Abra cada instalador/artefato gerado e confirme a presença dos documentos indicados na seção anterior.
8. Publique o código-fonte correspondente ao mesmo tag de versão do RunnerAuto e mantenha os instaladores associados a esse tag.

## 7. Limites conhecidos da auditoria atual

No ambiente em que o RunnerAuto 0.2.36 foi preparado, o cache local do Cargo não continha os fontes das 487 entradas do grafo analisado. Por isso nenhum texto de licença de crate foi copiado a partir desses pacotes; a lista é mantida em `LICENSES/DEPENDENCIAS-NAO-LOCALIZADAS.md`. Os textos de fontes e áudio presentes no repositório foram preservados. Antes de uma publicação pública, execute novamente o script em um ambiente com o cache Cargo preenchido e revise também as dependências específicas do target Windows.
