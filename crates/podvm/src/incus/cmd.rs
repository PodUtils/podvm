//! The command file of an instance that stays (`/.podvm/cmd`).

/// The command of an instance that stays (TODO/machine.md T-1722), as
/// `run -d` and `create` push it to [`CMD`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cmd {
    pub argv: Vec<String>,
    pub env: Vec<String>,
    pub cwd: String,
    /// TODO/enter.md T-2295: the `--user` of the command (`-u`, else the
    /// `USER` of the image where its init is PID 1), resolved in the
    /// instance against its own files at the start; `None` is root.
    pub user: Option<String>,
    /// TODO/enter.md T-2302: true where the image's `Env` or `-e` of the
    /// run gave `HOME`. The host adds a default `HOME=/root` to `env`
    /// (`podvm_enter::env_for`), so the variable in `env` does not say
    /// where it came from. With false, `guest-hold` and `exec` give the
    /// home of the user in the files of the instance. A file with no key
    /// (an older podvm) reads as true: its `HOME` stays as it is.
    pub home_given: bool,
}

impl Cmd {
    /// The JSON of the file; a command of root has no `user`.
    pub fn to_json(&self) -> Vec<u8> {
        let mut v = serde_json::json!({"argv": self.argv, "env": self.env, "cwd": self.cwd});
        v["home_given"] = serde_json::Value::from(self.home_given);
        if let Some(u) = &self.user {
            v["user"] = serde_json::Value::from(u.as_str());
        }
        v.to_string().into_bytes()
    }

    /// The command of the JSON of the file.
    pub fn parse(b: &[u8]) -> Result<Cmd, String> {
        let v: serde_json::Value = serde_json::from_slice(b).map_err(|e| e.to_string())?;
        let list = |k: &str| -> Vec<String> {
            v.get(k)
                .and_then(serde_json::Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(|x| x.as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default()
        };
        Ok(Cmd {
            argv: list("argv"),
            env: list("env"),
            cwd: v
                .get("cwd")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("/")
                .to_string(),
            user: (v.get("user"))
                .and_then(serde_json::Value::as_str)
                .map(str::to_string),
            home_given: v
                .get("home_given")
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(true),
        })
    }

    /// TODO/enter.md T-2295: the ids of [`Cmd::user`] in the files of the
    /// tree `root` (`/` for podvm in the instance), as each tier with the
    /// init of the image takes them ([`crate::lifecycle::ids_of`]); `None`
    /// for root.
    pub fn ids(&self, root: &str) -> Result<Option<crate::lifecycle::Ids>, String> {
        let Some(spec) = self.user.as_deref() else {
            return Ok(None);
        };
        crate::lifecycle::ids_of(Some(spec), root).map(|ids| (!ids.root()).then_some(ids))
    }
}
