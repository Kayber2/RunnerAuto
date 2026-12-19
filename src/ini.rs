//! Edição de `settings.ini` preservando tudo que não muda: comentários, linhas em branco, ordem e
//! chaves desconhecidas. Segue as mesmas regras do jogo (`key = value`, comentários `;` e `#`,
//! seções `[nome]`, a última ocorrência de uma chave vale).

#[derive(Debug, Clone)]
pub struct IniFile {
    lines: Vec<String>,
    crlf: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IniEntry {
    pub section: String,
    pub key: String,
    pub value: String,
}

/// Chave e valor de uma linha `key = value`, sem comentário embutido.
fn entry(line: &str) -> Option<(&str, &str)> {
    let t = line.trim();
    let t = t.strip_prefix("; RunnerAuto: ").filter(|s|s.starts_with("rc_")).unwrap_or(t);
    if t.is_empty() || t.starts_with([';', '#', '[']) {
        return None;
    }
    let (key, value) = t.split_once('=')?;
    let value = value.split([';', '#']).next().unwrap_or("");
    Some((key.trim(), value.trim()))
}

impl IniFile {
    pub fn parse(text: &str) -> Self {
        let crlf = text.contains("\r\n");
        Self { lines: text.trim_start_matches('\u{FEFF}').lines().map(str::to_owned).collect(), crlf }
    }

    /// Todas as entradas, com a seção em minúsculas (vazia antes da primeira seção).
    pub fn entries(&self) -> Vec<IniEntry> {
        let mut section = String::new();
        let mut out = Vec::new();
        for line in &self.lines {
            let t = line.trim();
            if t.starts_with('[') && t.ends_with(']') {
                section = t[1..t.len() - 1].trim().to_ascii_lowercase();
            } else if let Some((key, value)) = entry(line) {
                out.push(IniEntry { section: section.clone(), key: key.to_string(), value: value.to_string() });
            }
        }
        out
    }

    /// Valor da última linha com essa chave, independentemente da seção (compatibilidade).
    pub fn get(&self, key: &str) -> Option<String> {
        self.lines.iter().rev().find_map(|l| entry(l).filter(|(k, _)| *k == key).map(|(_, v)| v.to_string()))
    }

    /// Valor da última ocorrência da chave dentro da seção indicada.
    pub fn get_in_section(&self, key: &str, section: &str) -> Option<String> {
        let wanted = section.trim().to_ascii_lowercase();
        let mut current = String::new();
        let mut found = None;
        for line in &self.lines {
            let t = line.trim();
            if t.starts_with('[') && t.ends_with(']') {
                current = t[1..t.len() - 1].trim().to_ascii_lowercase();
            } else if current == wanted {
                if let Some((k, value)) = entry(line) {
                    if k.eq_ignore_ascii_case(key) {
                        found = Some(value.to_string());
                    }
                }
            }
        }
        found
    }

    /// Troca a última ocorrência na seção correta (mantém comentários); se não existir, insere-a
    /// na seção indicada. A mesma chave em outra seção nunca é alterada.
    pub fn set(&mut self, key: &str, value: &str, section: &str) {
        let wanted = section.trim().to_ascii_lowercase();
        let mut current = String::new();
        let mut target = None;
        for (index, line) in self.lines.iter().enumerate() {
            let t = line.trim();
            if t.starts_with('[') && t.ends_with(']') {
                current = t[1..t.len() - 1].trim().to_ascii_lowercase();
            } else if current == wanted && entry(line).is_some_and(|(k, _)| k.eq_ignore_ascii_case(key)) {
                target = Some(index);
            }
        }
        if let Some(i) = target {
            let old = &self.lines[i];
            let tail = old.split_once('=').and_then(|(_, v)| v.find([';', '#']).map(|p| v[p..].to_string()));
            self.lines[i] = match tail {
                Some(comment) => format!("{key} = {value}  {comment}"),
                None => format!("{key} = {value}"),
            };
            return;
        }
        let line = format!("{key} = {value}");
        if wanted.is_empty() {
            let end = self.lines.iter().position(|l| l.trim().starts_with('[')).unwrap_or(self.lines.len());
            self.lines.insert(end, line);
            return;
        }
        let header = format!("[{section}]");
        match self.lines.iter().position(|l| l.trim().eq_ignore_ascii_case(&header)) {
            Some(start) => {
                let end = self.lines[start + 1..]
                    .iter()
                    .position(|l| l.trim().starts_with('['))
                    .map_or(self.lines.len(), |n| start + 1 + n);
                let after = (start + 1..end).rev().find(|&i| entry(&self.lines[i]).is_some()).unwrap_or(start);
                self.lines.insert(after + 1, line);
            }
            None => {
                if self.lines.last().is_some_and(|l| !l.trim().is_empty()) {
                    self.lines.push(String::new());
                }
                self.lines.push(header);
                self.lines.push(line);
            }
        }
    }

    /// Remove a chave apenas da seção indicada.
    pub fn remove_in_section(&mut self, key: &str, section: &str) {
        let wanted = section.trim().to_ascii_lowercase();
        let mut current = String::new();
        self.lines.retain(|line| {
            let t = line.trim();
            if t.starts_with('[') && t.ends_with(']') {
                current = t[1..t.len() - 1].trim().to_ascii_lowercase();
                return true;
            }
            !(current == wanted && entry(line).is_some_and(|(k, _)| k.eq_ignore_ascii_case(key)))
        });
    }

    /// Remove todas as linhas da chave, independentemente da seção.
    pub fn remove(&mut self, key: &str) {
        self.lines.retain(|l| !entry(l).is_some_and(|(k, _)| k == key));
    }

    pub fn to_text(&self) -> String {
        let nl = if self.crlf { "\r\n" } else { "\n" };
        // Keep launcher-only options out of the native settings parser.
        let mut reserved=false;
        let mut text=String::new();
        for (i,line) in self.lines.iter().enumerate(){
            if i!=0 {text.push_str(nl);}
            let t=line.trim();
            if t.starts_with('[') && t.ends_with(']'){reserved=t.eq_ignore_ascii_case("[runnerauto]");}
            if reserved && t.starts_with("rc_") && entry(t).is_some(){text.push_str("; RunnerAuto: ");text.push_str(t);}
            else{text.push_str(line);}
        }
        text.push_str(nl);
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "; comentário\n[picture]\nresolution = 3840x2160 ; nativa\nframe_rate = 60\n\n[untested]\nfoo = 1\n";

    #[test]
    fn reads_entries_and_sections() {
        let ini = IniFile::parse(SAMPLE);
        let e = ini.entries();
        assert_eq!(e.len(), 3);
        assert_eq!(e[0], IniEntry { section: "picture".into(), key: "resolution".into(), value: "3840x2160".into() });
        assert_eq!(ini.get("foo").as_deref(), Some("1"));
    }

    #[test]
    fn set_keeps_comments_and_inline_comment() {
        let mut ini = IniFile::parse(SAMPLE);
        ini.set("resolution", "1920x1080", "picture");
        let text = ini.to_text();
        assert!(text.contains("; comentário"));
        assert!(text.contains("resolution = 1920x1080  ; nativa"));
        assert!(text.contains("frame_rate = 60"));
    }

    #[test]
    fn set_inserts_into_section_and_creates_missing_one() {
        let mut ini = IniFile::parse(SAMPLE);
        ini.set("exposure", "0.5", "picture");
        ini.set("keep_graphics_pipelines", "on", "layer");
        let text = ini.to_text();
        let pic = text.find("[picture]").unwrap();
        let unt = text.find("[untested]").unwrap();
        let exp = text.find("exposure = 0.5").unwrap();
        assert!(pic < exp && exp < unt);
        assert!(text.trim_end().ends_with("[layer]\nkeep_graphics_pipelines = on"));
    }

    #[test]
    fn remove_and_crlf_roundtrip() {
        let mut ini = IniFile::parse("[a]\r\nx = 1\r\ny = 2\r\n");
        ini.remove("x");
        assert_eq!(ini.to_text(), "[a]\r\ny = 2\r\n");
    }

    #[test]
    fn same_key_in_two_sections_is_updated_only_in_target_section() {
        let mut ini = IniFile::parse("[picture]\nquality = high\n[untested]\nquality = low\n");
        assert_eq!(ini.get_in_section("quality", "picture").as_deref(), Some("high"));
        ini.set("quality", "medium", "picture");
        ini.remove_in_section("quality", "untested");
        let text = ini.to_text();
        assert!(text.contains("[picture]\nquality = medium"));
        assert!(text.contains("[untested]\n"));
        assert!(!text.contains("quality = low"));
    }

    #[test]
    fn bom_is_dropped() {
        let ini = IniFile::parse("\u{FEFF}[a]\nx = 1\n");
        assert_eq!(ini.get("x").as_deref(), Some("1"));
    }
}
