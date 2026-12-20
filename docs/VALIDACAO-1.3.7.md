# RunnerAuto 1.3.7 • Validação local

## Perfis experimentais

Quantidade de parâmetros mapeados entre 68 possíveis em uma configuração de teste AMD, com resolução de 3840 × 2160. A contagem inclui parâmetros experimentais da seção untested. Ela mede a compatibilidade com o catálogo, sem validar a qualidade visual ou o reconhecimento pelo motor.

| Projeto | Series S | Series X | PS5 | PS5 Pro |
|---|---:|---:|---:|---:|
| LarpCity | 50 | 51 | 51 | 51 |
| LarpNeo | 50 | 51 | 51 | 51 |
| LarpAmd | 50 | 51 | 51 | 51 |
| LarpZero | 50 | 51 | 51 | 51 |
| MiniXs | 50 | 51 | 51 | 51 |
| Vodka | 51 | 52 | 52 | 52 |
| VodkaRdna | 51 | 52 | 52 | 52 |
| SherexAmd | 51 | 52 | 52 | 52 |
| Jaxe | 50 | 51 | 51 | 51 |
| ProjectKovak | 51 | 52 | 52 | 52 |
| Shadder | 51 | 52 | 52 | 52 |
| RadeonCity | 51 | 52 | 52 | 52 |
| Clancy | 48 | 49 | 49 | 49 |

## Resultados

- Linux, cargo test --locked com 401 aprovações, nenhuma falha e quatro testes ignorados por dependerem de pacotes oficiais externos.
- Verificação cruzada do Windows GNU com cargo check --locked --target x86_64-pc-windows-gnu --all-targets. Houve avisos de compilação e falta do compilador de recursos para o ícone. O ambiente Linux não executou o aplicativo Windows.
- Nove verificações de localização aprovadas. O teste do editor simula o ponteiro sobre o 13º cartão após a rolagem em ambos os temas. Um teste de geometria confere as extremidades da faixa e os marcadores em larguras de 960, 1242 e 1920 pontos. A renderização pelo driver da GPU ainda precisa ser conferida.
- Reprodução sintética de 3.600 segundos a 60 quadros por segundo e 60 linhas adicionais por segundo de outro processo. Mediana de 390 ms de tempo de CPU em três execuções do leitor em modo de testes no Linux. O ensaio exclui a interface, PresentMon, ETW, coleta de memória e jogo. Não representa a porcentagem de CPU do aplicativo em uso.

## Validação no Windows

Com Rust MSVC x64, Visual Studio Build Tools, SDK do Windows e Python 3 disponíveis, abra o PowerShell na raiz do projeto e execute

```powershell
.\scripts\validate-1.3.7.ps1
```

O script valida os idiomas, verifica o código, executa testes e compila localmente. Não publica no GitHub.

Para comparar o uso de CPU, inicie um jogo pelo RunnerAuto e mantenha a mesma cena e visibilidade da janela. Use o PID do RunnerAuto no lugar de 1234.

```powershell
.\scripts\validate-1.3.7.ps1 -Benchmark -LauncherPid 1234
```

Siga os dois avisos para alternar o monitor. Cada fase mede 60 segundos após 10 segundos de estabilização. Consulte os CSVs na pasta RunnerAuto-Benchmark do seu perfil. CPUPercent do resumo inclui auxiliares reconhecidos, entre eles o PresentMon. O arquivo processes separa os processos. Repita com o aplicativo na bandeja.

Confira a diferença entre a configuração registrada e as DLLs carregadas. A versão exibida é a do arquivo detectado no processo. Uma DLL carregada pode estar ociosa. Bibliotecas estáticas, renomeadas ou sem acesso podem não aparecer. Não há reconstrução de versões de sessões antigas.
