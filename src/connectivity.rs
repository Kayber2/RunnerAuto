//! Monitor de conectividade do RunnerAuto.
//!
//! O app é local primeiro: a Biblioteca Local, a configuração dos projetos e o Jogar funcionam
//! sem internet. Consultas do catálogo de releases só são iniciadas na abertura ou por ação manual;
//! uma falha de rede é um aviso discreto — nunca uma tela de bloqueio ou carregamento infinito.
//! Offline não é um "modo limitado" que o usuário precisa autorizar: é apenas a ausência de
//! serviços remotos. A reconexão atualiza somente o estado de rede; não dispara consultas de
//! versões/releases. O catálogo só é consultado na abertura ou por solicitação explícita.

use reqwest::blocking::Client;
use std::time::{Duration, Instant};

/// Endpoint neutro de conectividade. Não consulta releases nem informações de versão.
pub const PROBE_URL: &str = "https://api.github.com/zen";

/// Sondagem curta: sem rede, responde em segundos em vez de esperar o timeout do catálogo.
const PROBE_TIMEOUT: Duration = Duration::from_secs(4);
/// Sem conexão, revalida apenas o estado de conectividade a cada 90 s.
const RETRY_OFFLINE_AFTER: Duration = Duration::from_secs(90);
/// Com conexão, a checagem neutra de conectividade roda a cada 10 min; não consulta releases.
const RECHECK_ONLINE_AFTER: Duration = Duration::from_secs(10 * 60);
/// Janela em que "a conexão voltou" conta como recenticidade (somente para atualizar o status).
const RECENT_RECOVERY: Duration = Duration::from_secs(15);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NetState {
    /// Ainda não sondado: as operações remotas podem ser tentadas uma vez.
    Unknown,
    Online,
    Offline,
}

#[derive(Clone, Copy)]
pub struct ConnectionMonitor {
    state: NetState,
    last_probe: Option<Instant>,
    recovered_at: Option<Instant>,
    /// Sondagem em andamento no thread de trabalho.
    probing: bool,
}

impl Default for ConnectionMonitor {
    fn default() -> Self {
        Self::new()
    }
}

impl ConnectionMonitor {
    pub fn new() -> Self {
        Self { state: NetState::Unknown, last_probe: None, recovered_at: None, probing: false }
    }

    pub fn state(&self) -> NetState {
        self.state
    }

    /// True quando a conexão voltou há menos de `RECENT_RECOVERY` (uma vez por retomada).
    pub fn just_recovered(&self) -> bool {
        matches!(self.recovered_at, Some(at) if at.elapsed() < RECENT_RECOVERY)
    }

    pub fn is_probing(&self) -> bool {
        self.probing
    }

    pub fn begin_probe(&mut self) {
        self.probing = true;
    }

    /// Registra o resultado da sondagem. Devolve `true` quando o estado mudou.
    pub fn apply_probe(&mut self, reachable: bool, now: Instant) -> bool {
        let previous = self.state;
        self.state = if reachable { NetState::Online } else { NetState::Offline };
        self.last_probe = Some(now);
        self.probing = false;
        if reachable && previous == NetState::Offline {
            self.recovered_at = Some(now);
        }
        self.state != previous
    }

    /// Marca uma falha de uma operação remota já tentada, sem sondar de novo.
    pub fn note_remote_failure(&mut self, now: Instant) -> bool {
        if self.state == NetState::Offline {
            return false;
        }
        self.state = NetState::Offline;
        self.last_probe = Some(now);
        self.probing = false;
        true
    }

    pub fn needs_probe(&self) -> bool {
        if self.probing {
            return false;
        }
        match self.last_probe {
            None => true,
            Some(at) => match self.state {
                NetState::Offline => at.elapsed() >= RETRY_OFFLINE_AFTER,
                _ => at.elapsed() >= RECHECK_ONLINE_AFTER,
            },
        }
    }
}

/// Sondagem de conectividade neutra: `false` em qualquer falha; não acessa o endpoint de releases.
pub fn probe(user_agent: &str) -> bool {
    let Ok(client) = Client::builder().timeout(PROBE_TIMEOUT).user_agent(user_agent).build() else {
        return false;
    };
    client.get(PROBE_URL).send().map(|response| response.status().is_success()).unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::PROBE_URL;

    #[test]
    fn connectivity_probe_does_not_query_releases() {
        assert!(!PROBE_URL.contains("/releases"));
        assert!(PROBE_URL.ends_with("/zen"));
    }
}
