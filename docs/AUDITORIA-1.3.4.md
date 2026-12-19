# Validação da versão 1.3.4 em 19/12/2026

Base fornecida pelo usuário no arquivo RunnerAuto-1.3.3-Source.zip. Compilação cruzada em Linux com Rust 1.100.1 e MinGW-w64 para Windows x64. Executável portátil sem assinatura Authenticode. Compilação de distribuição com opt-level 2, LTO desligado e 16 unidades de geração de código. O perfil do Cargo.toml fornecido mantém as opções de compilação do projeto original.

| Verificação | Resultado |
| --- | --- |
| cargo build --locked --release --target x86_64-pc-windows-gnu | Concluído, aplicativo gráfico PE32+ x64 com versão 1.3.4 |
| cargo check --locked | Linux aprovado |
| cargo check --locked --target x86_64-pc-windows-gnu --all-targets | Windows aprovado |
| cargo test --locked no Linux | 1 teste da biblioteca e 355 do aplicativo aprovados, 0 falhas, 4 ignorados |
| Módulo monitor | 10 testes aprovados, incluindo CSV v1, PID, swap chain, limites, recuperação e controles em 3 idiomas |
| Traduções | Sincronização e validação estrita, instalação, textos solicitados, descrições de presets, perfis e Smart Game Mode aprovados |
| Coletor | Hash SHA-256 confirmado com o arquivo da release v2.3.1 da Intel e licença incluída |

Os quatro testes ignorados dependem de arquivos externos dos runtimes, Zer0, novos ports e RDNA. Os testes de armazenamento exercitam os 13 identificadores e três fabricantes, independentemente da compatibilidade de cada port com cada GPU. As entradas dos testes são isoladas e não integram o histórico real.

O ambiente não executou o aplicativo Windows nem os jogos. A coleta ETW, o contador PDH, a detecção do processo renderizador por projeto, o comportamento com várias GPUs e o custo em CPU, RAM e FPS precisam de validação no equipamento de destino. Consulte MONITOR-1.3.4.md antes de publicar resultados.
