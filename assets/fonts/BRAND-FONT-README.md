# Tipografia da marca RunnerAuto

- **Fonte atualmente empacotada no wordmark:** `Poppins-BoldItalic.ttf` (Poppins Bold Italic), com licença SIL Open Font License 1.1 em `../../LICENSES/poppins.txt`.
- **Direção tipográfica aprovada para a próxima atualização:** Exo 2 ExtraBold Italic, de Natanael Gama. Fonte oficial: https://github.com/googlefonts/Exo-2.0. Licença: SIL Open Font License 1.1.

O arquivo de origem recebido não continha Exo 2 e o binário não pôde ser obtido nesta sessão. Não substitua o arquivo de Poppins por um arquivo renomeado: para trocar de família corretamente, adicione o TTF oficial da Exo 2, copie seu `OFL.txt` para `LICENSES/exo2.txt`, registre a fonte em `src/style/typography.rs` e aponte `brand()` para a nova família.

## Fallbacks internacionais

Foram incorporadas versões subsetadas das famílias Noto Sans para caracteres CJK, árabe,
tailandês e devanágari. Elas são carregadas como fallback local do egui para evitar quadrados
quando o Windows não tem essas fontes instaladas. Os avisos de licença OFL estão em
`OFL-Noto.txt` e `OFL-Noto-CJK.txt`.

Nota técnica: a presença de glifos não equivale a suporte completo a escrita bidirecional e
composição contextual. O motor de texto atual é LTR; árabe/hindi podem exigir uma camada de
shaping dedicada para fidelidade tipográfica integral.
