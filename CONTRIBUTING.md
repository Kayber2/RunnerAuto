# Contribuindo com o RunnerAuto

Repositório oficial: https://github.com/Kayber2/RunnerAuto


Obrigado por considerar contribuir com o RunnerAuto. O projeto original foi criado por **Kayber** e é distribuído sob MIT.

## Preparar o ambiente

1. Instale Rust estável e Cargo: <https://www.rust-lang.org/tools/install>.
2. No Windows, instale também o Visual Studio Build Tools com a toolchain C++/MSVC.
3. Clone ou faça fork do repositório.
4. Na raiz do projeto, execute:

```bash
cargo check --locked
cargo test --locked
cargo fmt --check
```

No Windows, `cargo check-SHA-256.bat` executa uma verificação focada de compilação, integridade e persistência da preferência SHA-256.

## Enviar alterações

- Faça mudanças pequenas e específicas; explique o motivo e o comportamento esperado.
- Não introduza URLs, checksums, nomes de opções de CLI ou requisitos de hardware sem confirmação na documentação/release do projeto upstream.
- Não inclua executáveis de jogo nem binários de projetos de terceiros no código-fonte do RunnerAuto.
- Preserve os diretórios `LICENSES/`, `assets/` e os avisos de copyright/licença das dependências.
- Não remova o `LICENSE` principal, notices upstream ou a atribuição ao autor original.
- Atualize README e os documentos de `docs/` quando alterar comportamento visível ao usuário.
- Antes de abrir uma contribuição, execute `cargo fmt --check`, `cargo check --locked` e `cargo test --locked`.

## Créditos em forks e modificações

Forks e versões modificadas devem manter a atribuição **“RunnerAuto — criado originalmente por Kayber”** em local visível, preservar o arquivo `LICENSE` e distinguir claramente as alterações realizadas e os autores posteriores. Não apresente um fork como se fosse o projeto original. Essa orientação complementa a obrigação da licença MIT de manter o aviso de copyright e o texto de permissão nas cópias ou partes substanciais do software.

## Componentes de terceiros

Os projetos integrados são projetos independentes. Não altere nem substitua suas licenças, arquivos `NOTICE`, `THIRD-PARTY-NOTICES.md`, checksums ou créditos. Consulte `LICENSES/PORTS-AUTORES.md` antes de alterar uma integração.
