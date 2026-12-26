//! Mesures de la machine, lues dans /proc (aucun droit particulier requis).

use std::fs;

#[derive(Default)]
pub struct Host {
    prev: Vec<(u64, u64)>,
    /// Occupation de chaque cœur, de 0 à 1.
    pub cores: Vec<f64>,
    /// (utilisé, total) en Kio.
    pub mem: (u64, u64),
    pub swap: (u64, u64),
    pub load: String,
    pub uptime: String,
    /// Historique de l'occupation moyenne du CPU et de la mémoire, de 0 à 1.
    pub cpu_history: Vec<f64>,
    pub mem_history: Vec<f64>,
}

/// Ajoute une mesure en ne gardant que les plus récentes.
pub fn push(history: &mut Vec<f64>, value: f64) {
    if history.len() >= 600 {
        history.remove(0);
    }
    history.push(value);
}

impl Host {
    pub fn cpu(&self) -> f64 {
        self.cores.iter().sum::<f64>() / self.cores.len().max(1) as f64
    }

    pub fn mem_ratio(&self) -> f64 {
        self.mem.0 as f64 / self.mem.1.max(1) as f64
    }

    pub fn refresh(&mut self) {
        let read = |file: &str| fs::read_to_string(format!("/proc/{file}")).unwrap_or_default();

        let now = parse_cores(&read("stat"));
        self.cores = now
            .iter()
            .enumerate()
            .map(|(i, (busy, total))| {
                let (old_busy, old_total) = self.prev.get(i).copied().unwrap_or_default();
                let elapsed = total.saturating_sub(old_total).max(1);
                busy.saturating_sub(old_busy) as f64 / elapsed as f64
            })
            .collect();
        self.prev = now;

        let meminfo = read("meminfo");
        let kib = |key: &str| -> u64 {
            let line = meminfo.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix(':'));
            line.and_then(|l| l.split_whitespace().next()?.parse().ok()).unwrap_or(0)
        };
        self.mem = (kib("MemTotal").saturating_sub(kib("MemAvailable")), kib("MemTotal"));
        self.swap = (kib("SwapTotal").saturating_sub(kib("SwapFree")), kib("SwapTotal"));

        self.load = read("loadavg").split_whitespace().take(3).collect::<Vec<_>>().join(" ");
        let secs = read("uptime").split('.').next().and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
        let days = if secs >= 86400 { t!("{} j, ", "{} d, ", secs / 86400) } else { String::new() };
        self.uptime = format!("{days}{:02}:{:02}:{:02}", secs / 3600 % 24, secs / 60 % 60, secs % 60);

        let (cpu, mem) = (self.cpu(), self.mem_ratio());
        push(&mut self.cpu_history, cpu);
        push(&mut self.mem_history, mem);
    }
}

/// (temps occupé, temps total) de chaque cœur.
fn parse_cores(stat: &str) -> Vec<(u64, u64)> {
    stat.lines()
        .filter(|l| l.starts_with("cpu") && !l.starts_with("cpu "))
        .map(|l| {
            let t: Vec<u64> = l.split_whitespace().skip(1).take(8).filter_map(|v| v.parse().ok()).collect();
            let total = t.iter().sum();
            let idle: u64 = t.iter().skip(3).take(2).sum();
            (total - idle, total)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn cores_exclude_idle_and_iowait() {
        let stat = "cpu  9 9 9 9 9 0 0 0 0 0\ncpu0 10 0 20 60 5 0 5 0 0 0\nintr 5\n";
        assert_eq!(super::parse_cores(stat), vec![(35, 100)]);
    }
}
