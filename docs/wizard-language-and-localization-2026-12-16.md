# Idioma inicial e localização — 2026-12-16

- A configuração padrão permanece Auto. No Windows, consulta GetUserPreferredUILanguages e, como alternativa, GetUserDefaultUILanguage + LCIDToLocaleName. Isso substitui o locale de formatação regional. No Linux, respeita LC_ALL, LC_MESSAGES e LANG. Preferência explícita salva continua prioritária. Idiomas não suportados usam inglês.
- O idioma é resolvido antes de desenhar a primeira tela. Nenhuma gravação foi acrescentada ao detector de idioma. Títulos da seleção de pasta e mensagens de falha do wizard receberam entradas em todos os 20 catálogos.
- Aviso legal integral para 12 idiomas adicionais; instalação, armazenamento, descrições selecionadas e editor de presets receberam correções. Descrições sem frase completa não são traduzidas palavra por palavra.
- A cobertura integral ainda não está concluída: consultar untranslated-description-inventory.md, notification-localization-backlog.md e translation-quality-report.json. Chaves completas não comprovam cobertura integral de UI.
- Verificação executada: scripts/i18n_validate.py --strict e scripts/audit_translation_quality.py. A verificação direta das chaves do wizard e do rollback também passou. Teste Rust de mapeamento dos 20 idiomas adicionado, ainda não executado. Windows/GUI não testados neste ambiente.
