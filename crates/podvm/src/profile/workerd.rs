//! The config of the profile `workerd-test` (TODO/cli.md T-1661).
//!
//! workerd has no OCI image of its party; its pin is
//! [`super::tools::WORKERD`]. podvm writes this config into the files
//! directory of the profile, and the run sees it at
//! `/opt/podvm-workerd/files/` beside the program at
//! `/opt/podvm-workerd/tool/` (TODO/deps.md T-2210).

/// The config: the worker `/workspace/worker.js`, and no outbound service,
/// so each `fetch` of the worker fails. The date leaves `process`
/// undefined. An embed is relative to the config, so the worker is
/// `../../../workspace/worker.js` from `/opt/podvm-workerd/files`.
pub const CONFIG: &str = r#"using Workerd = import "/workerd/workerd.capnp";
const config :Workerd.Config = (
  services = [
    (name = "main", worker = .worker),
    (name = "none", network = (allow = [])),
  ],
);
const worker :Workerd.Worker = (
  modules = [ (name = "worker.js", esModule = embed "../../../workspace/worker.js") ],
  compatibilityDate = "2025-09-15",
  globalOutbound = "none",
);
"#;

/// The command prefix: `workerd test` of the config.
pub fn prefix() -> Vec<String> {
    let t = &super::tools::WORKERD;
    vec![
        t.guest_program(),
        "test".into(),
        format!("{}/config.capnp", t.guest_files()),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_config_has_no_outbound_service() {
        assert!(CONFIG.contains("globalOutbound = \"none\""));
        assert!(CONFIG.contains("network = (allow = [])"));
        assert!(!CONFIG.contains("public"));
        assert_eq!(prefix()[1], "test");
        // The embed climbs from `/opt/podvm-workerd/files` to the root.
        let depth = super::super::tools::WORKERD
            .guest_files()
            .matches('/')
            .count();
        assert!(CONFIG.contains(&format!("{}workspace/worker.js\"", "../".repeat(depth))));
        assert_eq!(prefix()[2], "/opt/podvm-workerd/files/config.capnp");
    }
}
