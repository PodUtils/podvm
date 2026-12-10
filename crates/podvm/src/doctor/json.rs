//! The document of `podvm doctor --json` (TODO/cli.md T-2273).

use super::{rungs, Doctor};

/// The version of the document of `--json` (T-2273).
pub const JSON_SCHEMA: u32 = 1;

impl Doctor {
    /// The JSON document of `--json` (T-2273), from the same fields as
    /// [`Doctor::render`], so the two cannot disagree. `schema` changes
    /// only where a key goes or changes its type.
    pub fn json(&self, profile: &str, strict: bool) -> serde_json::Value {
        use serde_json::{json, Map, Value};
        let row = |kind: &str, r: &rungs::Row| {
            let mut ev = Map::new();
            for (k, v) in &r.evidence {
                ev.insert((*k).to_string(), Value::from(v.as_str()));
            }
            let mut o = Map::new();
            o.insert(kind.to_string(), Value::from(r.name));
            o.insert("available".into(), r.available.json());
            o.insert(
                "reason".into(),
                r.reason.as_deref().map_or(Value::Null, Value::from),
            );
            o.insert(
                "fix".into(),
                r.fix.as_deref().map_or(Value::Null, Value::from),
            );
            o.insert("evidence".into(), Value::Object(ev));
            Value::Object(o)
        };
        json!({
            "schema": JSON_SCHEMA,
            "selected": self.selected.as_ref().map(|s| json!({"rung": s.rung, "why": s.why})),
            // T-2307: the rung of a box for each trust, from `box::select`.
            "box": self.boxes.iter().map(|a| a.json()).collect::<Vec<_>>(),
            // T-2274: the configuration of a box, the source of each value.
            "config": self.config.as_ref().map(|(doc, _)| doc.clone()),
            "rungs": self.rungs.iter().map(|r| row("rung", r)).collect::<Vec<_>>(),
            "assets": self.assets.iter().map(|r| row("asset", r)).collect::<Vec<_>>(),
            "checks": self.checks.iter().map(|c| json!({
                "name": c.name, "status": c.status.word(), "detail": c.detail,
            })).collect::<Vec<_>>(),
            "fixes": self.fixes,
            "unmeasured": self.unrunnable,
            "machine_profile": profile,
            "machine_state": self.machine.as_ref().map(|m| m.word()),
            "exit": self.exit_code(strict),
        })
    }
}
