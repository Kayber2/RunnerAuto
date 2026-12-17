//! Capacidades gráficas por GPU, usadas apenas para escolher os padrões dos perfis de desempenho.
//!
//! Regras (documentadas em `docs/DLSS-E-FRAME-GENERATION.md`):
//! - DLSS (upscaling): NVIDIA RTX;
//! A GPU só define os PADRÕES sugeridos (upscaler e gerador de quadros dos perfis de desempenho).
//! Nenhuma opção é escondida ou bloqueada por marca ou geração: o port decide o que executa.

use crate::GpuVendor;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NvidiaClass {
    /// GTX, GT, MX e Quadro sem RTX: sem DLSS.
    NoRtx,
    /// Nome não reconhecido (ex.: `lspci` sem o modelo): só o que era oferecido antes.
    Unknown,
    /// RTX 20 e 30: DLSS sem Frame Generation.
    Rtx20Or30,
    Rtx40,
    Rtx50OrNewer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GpuCaps {
    pub vendor: GpuVendor,
    pub nvidia: Option<NvidiaClass>,
}

impl GpuCaps {
    /// `names` são os nomes reportados pelo sistema; havendo mais de uma NVIDIA, vale a melhor.
    pub fn detect(vendor: GpuVendor, names: &[String]) -> Self {
        let nvidia = (vendor == GpuVendor::Nvidia).then(|| {
            names
                .iter()
                .filter(|name| {
                    let lower = name.to_ascii_lowercase();
                    !["intel", "amd", "radeon", "microsoft"].iter().any(|other| lower.contains(other))
                })
                .map(|name| classify_nvidia(name))
                .max()
                .unwrap_or(NvidiaClass::Unknown)
        });
        Self { vendor, nvidia }
    }

    pub fn dlss_upscaling(&self) -> bool {
        self.nvidia.is_some_and(|class| class != NvidiaClass::NoRtx)
    }

    pub fn dlss_frame_generation(&self) -> bool {
        self.nvidia.is_some_and(|class| class >= NvidiaClass::Rtx40)
    }

    /// Multiplicadores de Frame Generation oferecidos. Não dependem da GPU: o app não limita nada,
    /// quem aceita ou recusa o valor é o port (os mesmos valores do `settings.ini` do jogo).
    pub fn frame_multipliers(&self) -> &'static [u8] {
        &[2, 3, 4, 5, 6, 8]
    }

    pub fn preferred_upscaler(&self) -> &'static str {
        if self.dlss_upscaling() { "dlss" } else { "fsr" }
    }

    /// Gerador a gravar para um multiplicador. Respeita a escolha atual quando a GPU a suporta.
    pub fn frame_generator(&self, multiplier: u8, current: &str) -> String {
        let current = current.trim().to_ascii_lowercase();
        match current.as_str() {
            // Acima de 2x, só o DLSS Multi Frame Generation.
            _ if multiplier > 2 => "dlss".into(),
            "fsr" | "mvfg" | "ditto" => current,
            _ if self.dlss_frame_generation() => "dlss".into(),
            _ => "fsr".into(),
        }
    }
}

fn classify_nvidia(name: &str) -> NvidiaClass {
    let upper = name.to_ascii_uppercase();
    let words: Vec<&str> = upper.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let has = |word: &str| words.contains(&word);

    // Linhas profissionais usam numeração própria ("RTX 4000" pode ser Turing ou Ada).
    if has("BLACKWELL") {
        return NvidiaClass::Rtx50OrNewer;
    }
    if has("ADA") {
        return NvidiaClass::Rtx40;
    }
    if has("QUADRO") {
        return if has("RTX") { NvidiaClass::Rtx20Or30 } else { NvidiaClass::NoRtx };
    }
    // GeForce: "RTX 4070", "RTX4070" ou "RTX 4070Ti".
    let model = words.iter().enumerate().find_map(|(i, word)| {
        let rest = word.strip_prefix("RTX")?;
        let digits = if rest.is_empty() { words.get(i + 1)? } else { rest };
        let number: String = digits.chars().take_while(char::is_ascii_digit).collect();
        (number.len() == 4).then(|| number.parse::<u32>().ok()).flatten()
    });
    match model {
        Some(n) if n >= 5000 && n % 100 != 0 => NvidiaClass::Rtx50OrNewer,
        Some(n) if (4000..5000).contains(&n) && n % 100 != 0 => NvidiaClass::Rtx40,
        Some(n) if (2000..4000).contains(&n) && n % 100 != 0 => NvidiaClass::Rtx20Or30,
        // "RTX 2000/4000/5000" sem sufixo de geração: ambíguo, fica no conservador.
        _ if words.iter().any(|w| w.starts_with("RTX")) => NvidiaClass::Rtx20Or30,
        _ if ["GTX", "GT", "MX"].iter().any(|w| has(w)) => NvidiaClass::NoRtx,
        _ => NvidiaClass::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nvidia(name: &str) -> GpuCaps {
        GpuCaps::detect(GpuVendor::Nvidia, &[name.to_string()])
    }

    #[test]
    fn multipliers_do_not_depend_on_the_gpu() {
        for name in ["NVIDIA GeForce RTX 5090", "NVIDIA GeForce RTX 4060", "NVIDIA GeForce GTX 1660 Ti"] {
            assert_eq!(nvidia(name).frame_multipliers(), &[2, 3, 4, 5, 6, 8], "{name}");
        }
        for name in ["NVIDIA GeForce RTX 4060", "NVIDIA RTX 4000 Ada Generation", "NVIDIA Corporation AD104 [GeForce RTX 4070] [10de:2786]"] {
            assert_eq!(nvidia(name).nvidia, Some(NvidiaClass::Rtx40), "{name}");
        }
        for name in ["NVIDIA GeForce RTX 3080", "NVIDIA GeForce RTX 2060 SUPER", "Quadro RTX 4000", "NVIDIA RTX A4000"] {
            assert_eq!(nvidia(name).nvidia, Some(NvidiaClass::Rtx20Or30), "{name}");
        }
    }

    #[test]
    fn gtx_amd_and_unknown_never_receive_dlss_frame_generation() {
        assert!(!nvidia("NVIDIA GeForce GTX 1660 Ti").dlss_upscaling());
        assert!(!nvidia("NVIDIA Corporation Device 2c02").dlss_frame_generation());
        let amd = GpuCaps::detect(GpuVendor::Amd, &["AMD Radeon RX 9070 XT".to_string()]);
        assert!(!amd.dlss_upscaling());
        assert_eq!(amd.frame_generator(2, "dlss"), "fsr");
    }

    #[test]
    fn integrated_adapters_do_not_change_the_nvidia_class() {
        let names = ["NVIDIA GeForce GTX 1650".to_string(), "Intel UHD Graphics".to_string()];
        assert_eq!(GpuCaps::detect(GpuVendor::Nvidia, &names).nvidia, Some(NvidiaClass::NoRtx));
    }
}
