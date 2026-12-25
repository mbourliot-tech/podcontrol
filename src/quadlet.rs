//! Lecture et modification d'un fichier Quadlet sans toucher au reste du fichier
//! (commentaires, ordre et clés inconnues sont conservés).

pub struct Unit {
    lines: Vec<String>,
}

struct Entry {
    section: String,
    key: String,
    value: String,
    start: usize,
    end: usize,
}

impl Unit {
    pub fn parse(text: &str) -> Self {
        Unit { lines: text.lines().map(str::to_string).collect() }
    }

    pub fn text(&self) -> String {
        self.lines.join("\n") + "\n"
    }

    /// En-têtes de section (nom, ligne) et entrées, continuations "\" comprises.
    fn scan(&self) -> (Vec<(String, usize)>, Vec<Entry>) {
        let (mut headers, mut entries) = (Vec::new(), Vec::new());
        let mut section = String::new();
        let mut i = 0;
        while i < self.lines.len() {
            let start = i;
            let line = self.lines[i].trim();
            i += 1;
            if line.is_empty() || line.starts_with(['#', ';']) {
                continue;
            }
            if line.starts_with('[') && line.ends_with(']') {
                section = line[1..line.len() - 1].to_string();
                headers.push((section.clone(), start));
                continue;
            }
            let mut logical = line.to_string();
            while logical.ends_with('\\') && i < self.lines.len() {
                logical.pop();
                logical = format!("{} {}", logical.trim_end(), self.lines[i].trim());
                i += 1;
            }
            if let Some((key, value)) = logical.split_once('=') {
                entries.push(Entry {
                    section: section.clone(),
                    key: key.trim().to_string(),
                    value: value.trim().to_string(),
                    start,
                    end: i,
                });
            }
        }
        (headers, entries)
    }

    /// Valeurs non vides d'une clé, dans l'ordre du fichier.
    pub fn get(&self, section: &str, key: &str) -> Vec<String> {
        self.scan()
            .1
            .into_iter()
            .filter(|e| e.section == section && e.key == key && !e.value.is_empty())
            .map(|e| e.value)
            .collect()
    }

    /// Remplace toutes les valeurs d'une clé. Sans changement, le fichier reste intact.
    pub fn set(&mut self, section: &str, key: &str, values: &[String]) {
        if self.get(section, key) == values {
            return;
        }
        let (headers, entries) = self.scan();
        let old: Vec<_> = entries.iter().filter(|e| e.section == section && e.key == key).collect();
        let pos = if let Some(first) = old.first() {
            first.start
        } else if let Some(h) = headers.iter().rposition(|(name, _)| name == section) {
            let mut end = headers.get(h + 1).map_or(self.lines.len(), |(_, line)| *line);
            while self.lines[end - 1].trim().is_empty() {
                end -= 1;
            }
            end
        } else {
            if !self.lines.is_empty() {
                self.lines.push(String::new());
            }
            self.lines.push(format!("[{section}]"));
            self.lines.len()
        };
        for e in old.iter().rev() {
            self.lines.drain(e.start..e.end);
        }
        let new = values.iter().map(|v| format!("{key}={v}"));
        self.lines.splice(pos..pos, new);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "# mon commentaire\n[Container]\nImage=nginx\nPublishPort=80:80\n# note\nPublishPort=81:81\nExec=a \\\n  b\nPidsLimit=5\n\n[Service]\nRestart=always\n";

    fn v(values: &[&str]) -> Vec<String> {
        values.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn reads_lists_and_continuations() {
        let u = Unit::parse(SAMPLE);
        assert_eq!(u.get("Container", "PublishPort"), v(&["80:80", "81:81"]));
        assert_eq!(u.get("Container", "Exec"), v(&["a b"]));
        assert!(u.get("Service", "Image").is_empty());
    }

    #[test]
    fn unchanged_values_keep_file_identical() {
        let mut u = Unit::parse(SAMPLE);
        u.set("Container", "Exec", &v(&["a b"]));
        u.set("Container", "PublishPort", &v(&["80:80", "81:81"]));
        assert_eq!(u.text(), SAMPLE);
    }

    #[test]
    fn edit_keeps_comments_and_unknown_keys() {
        let mut u = Unit::parse(SAMPLE);
        u.set("Container", "PublishPort", &v(&["90:90"]));
        u.set("Container", "Exec", &[]);
        u.set("Container", "Volume", &v(&["d:/d"]));
        assert_eq!(
            u.text(),
            "# mon commentaire\n[Container]\nImage=nginx\nPublishPort=90:90\n# note\nPidsLimit=5\nVolume=d:/d\n\n[Service]\nRestart=always\n"
        );
    }

    #[test]
    fn creates_missing_sections() {
        let mut u = Unit::parse("");
        u.set("Container", "Image", &v(&["x"]));
        u.set("Install", "WantedBy", &v(&["default.target"]));
        assert_eq!(u.text(), "[Container]\nImage=x\n\n[Install]\nWantedBy=default.target\n");
    }
}
