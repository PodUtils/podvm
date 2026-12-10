//! TODO/cli.md T-2274: the user's `config.toml`, the layers and `extends`.
//! One table pins each refusal of the user's file, one the order of the
//! layers, and one the bounds of the `extends` chain.

use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};

use super::config::{self, TOP};
use super::layers::resolve;
use super::user::{self, read_at, User, MAX_DEPTH};

/// A new directory that no other test and no other run takes.
fn scratch(name: &str) -> PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(0);
    let n = N.fetch_add(1, Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("podvm-t2274u-{name}-{nanos:x}-{n}"));
    std::fs::create_dir(&d).unwrap();
    std::fs::canonicalize(&d).unwrap()
}

fn user_of(text: &str) -> User {
    user::parse(format!("schema = 1\n{text}\n").as_bytes(), "/u/config.toml").unwrap()
}

#[test]
fn the_users_config_toml_is_refused_by_one_rule_for_each_fault() {
    // (the text after `schema = 1`, a word of the refusal)
    let cases: &[(&str, &str)] = &[
        ("foo = 1", "unknown key `foo`: the user's config.toml takes"),
        ("name = \"b\"", "unknown key `name`"),
        ("extends = \"dev\"", "unknown key `extends`"),
        ("[caps]\nmax_cpus = 0", "`caps.max_cpus`"),
        ("[caps]\nmax_cpus = true", "`caps.max_cpus` must be"),
        ("[caps]\nmax_memory = \"lots\"", "`caps.max_memory`"),
        ("[caps]\nmax_memory = \"1k\"", "`caps.max_memory`"),
        ("[caps]\nmax_disk = 1", "unknown key `caps.max_disk`"),
        ("caps = 1", "`caps` must be a table"),
        (
            "[setup]\ntrusted_repos = [\"rel\"]",
            "an absolute directory",
        ),
        ("[setup]\ntrusted_repos = \"/a\"", "array of strings"),
        ("[setup]\nrun = \"x\"", "unknown key `setup.run`"),
        ("[box]\nttl = \"8h\"", "`box.ttl` is a key"),
        ("[box]\ntrust = \"no\"", "`box.trust` takes"),
        ("[env.set]\nLD_PRELOAD = \"x\"", "is refused"),
        ("[limits]\ncpus = 0", "`limits.cpus`"),
        ("[os]\nimage = \"-x\"", "`os.image` takes"),
        (
            "[profile.dev]\nname = \"x\"",
            "[profile.dev]: unknown key `name`",
        ),
        (
            "[profile.dev.setup]\nrun = \"x\"",
            "[profile.dev]: unknown key `setup`",
        ),
        (
            "[profile.dev.box]\nfoo = 1",
            "[profile.dev]: unknown key `box.foo`",
        ),
        (
            "[profile.dev]\nextends = 1",
            "[profile.dev]: `.extends` must be a string",
        ),
        ("[profile.dev]\nextends = \"../x\"", "the name of a profile"),
        ("[profile]\ndev = 1", "`profile.dev` must be a table"),
        ("[profile.\"-x\"]", "the name of a profile"),
        ("x = ", "no TOML"),
    ];
    for (rest, word) in cases {
        let text = format!("schema = 1\n{rest}\n");
        let e = user::parse(text.as_bytes(), "/u/config.toml").unwrap_err();
        assert!(e.contains(word), "{rest:?}: {e}");
        assert!(!e.contains('\n'), "{rest:?}: one line: {e}");
    }
    for (bytes, word) in [
        (&b""[..], "no `schema = 1`"),
        (b"schema = 2\n", "reads only `schema = 1`"),
        (b"schema = 1\n#\xff\n", "not UTF-8"),
    ] {
        let e = user::parse(bytes, "/u/config.toml").unwrap_err();
        assert!(e.contains(word), "{e}");
    }
    let u = user_of(
        "[caps]\nmax_cpus = 1.5\nmax_memory = \"256m\"\n[setup]\ntrusted_repos = [\"/r\"]\n\
         [os]\nimage = \"a:1\"\n[profile.dev.box]\ntrust = \"untrusted\"",
    );
    assert_eq!(
        (u.caps.cpus, u.caps.memory, u.trusted.clone()),
        (Some(1500), Some(256 << 20), vec!["/r".to_string()])
    );
    assert!(u.trusts(Path::new("/r")) && !u.trusts(Path::new("/q")));
    assert_eq!(u.defaults.keys().collect::<Vec<_>>(), ["os"]);
    // The file on the disk: what it is, and a word of the refusal.
    let d = scratch("file");
    let f = d.join("config.toml");
    assert_eq!(read_at(&f), Ok(None));
    let good = "schema = 1\n[caps]\nmax_cpus = 1\n";
    let big = format!("{good}#{}\n", "x".repeat(config::MOST as usize));
    let other = d.join("other.toml");
    std::fs::write(&other, good).unwrap();
    type Make<'a> = Box<dyn Fn(&Path) + 'a>;
    let faults: Vec<(&str, Make, &str)> = vec![
        (
            "a link",
            Box::new(|f| symlink(&other, f).unwrap()),
            "is a symbolic link",
        ),
        (
            "a directory",
            Box::new(|f| std::fs::create_dir(f).unwrap()),
            "not a regular file",
        ),
        (
            "too large",
            Box::new(|f| std::fs::write(f, &big).unwrap()),
            "more than 65536 bytes",
        ),
        (
            "others can change it",
            Box::new(|f| {
                std::fs::write(f, good).unwrap();
                std::fs::set_permissions(f, std::fs::Permissions::from_mode(0o666)).unwrap();
            }),
            "chmod go-w",
        ),
        (
            "an unknown key",
            Box::new(|f| std::fs::write(f, "schema = 1\nfoo = 1\n").unwrap()),
            "unknown key `foo`",
        ),
    ];
    for (what, make, word) in faults {
        make(&f);
        let e = read_at(&f).unwrap_err();
        assert!(e.contains(word), "{what}: {e}");
        assert!(e.contains(&f.display().to_string()), "{what}: {e}");
        let _ = std::fs::remove_dir(&f).or_else(|_| std::fs::remove_file(&f));
    }
    std::fs::write(&f, good).unwrap();
    std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o644)).unwrap();
    assert_eq!(read_at(&f).unwrap().unwrap().caps.cpus, Some(1000));
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn the_layers_go_flag_then_project_then_profile_then_user() {
    let user = user_of(
        "[os]\nimage = \"user:1\"\n[env.set]\nU = \"u\"\nX = \"user\"\n[box]\npersist = [\"~\"]\n\
         [limits]\nmemory = \"1g\"\n\
         [profile.base.env.set]\nX = \"base\"\nB = \"b\"\n\
         [profile.dev]\nextends = \"base\"\n[profile.dev.os]\nimage = \"dev:1\"\n\
         [profile.dev.box]\npersist = [\"~/.cargo\"]",
    );
    let project = |text: &str| -> toml::Table {
        config::table(format!("schema = 1\n{text}\n").as_bytes()).unwrap()
    };
    let (uf, base, dev, pf) = (
        "/u/config.toml",
        "/u/config.toml [profile.base]",
        "/u/config.toml [profile.dev]",
        "/p/.podvm.toml",
    );
    // (the case, the user, the project, each key with its value and its
    // source)
    type Want<'a> = &'a [(&'a str, &'a str, &'a str)];
    let cases: &[(&str, Option<&User>, Option<&str>, Want)] = &[
        (
            "the user alone",
            Some(&user),
            None,
            &[
                ("os.image", "\"user:1\"", uf),
                ("limits.memory", "\"1g\"", uf),
            ],
        ),
        (
            "a project over the user",
            Some(&user),
            Some("[os]\nimage = \"p:1\""),
            &[("os.image", "\"p:1\"", pf), ("env.set.X", "\"user\"", uf)],
        ),
        (
            "the chain between",
            Some(&user),
            Some("extends = \"dev\"\n[env.set]\nP = \"p\""),
            &[
                ("os.image", "\"dev:1\"", dev),
                ("env.set.X", "\"base\"", base),
                ("env.set.B", "\"b\"", base),
                ("env.set.U", "\"u\"", uf),
                ("env.set.P", "\"p\"", pf),
                ("box.persist", "[\"~/.cargo\"]", dev),
                ("limits.memory", "\"1g\"", uf),
            ],
        ),
        (
            "a list replaces",
            Some(&user),
            Some("extends = \"dev\"\n[box]\npersist = []"),
            &[("box.persist", "[]", pf)],
        ),
        (
            "no user",
            None,
            Some("[os]\nimage = \"p:1\""),
            &[("os.image", "\"p:1\"", pf)],
        ),
    ];
    for (name, u, p, want) in cases {
        let t = p.map(project);
        let r = resolve(*u, t.as_ref().map(|t| (pf, t))).unwrap();
        for (key, value, source) in *want {
            let got = r.sources.iter().find(|(k, _)| k == key);
            assert_eq!(got.map(|(_, s)| s.as_str()), Some(*source), "{name}: {key}");
            let mut v = Some(&toml::Value::Table(r.merged.clone()));
            for part in key.split('.') {
                v = v.and_then(|v| v.as_table()).and_then(|t| t.get(part));
            }
            assert_eq!(
                v.map(|v| v.to_string()).as_deref(),
                Some(*value),
                "{name}: {key}"
            );
        }
    }
    // The merged values are the values of the box; a flag goes over each.
    let t = project("extends = \"dev\"\n[setup]\nrun = \"make\"");
    let r = resolve(Some(&user), Some((pf, &t))).unwrap();
    assert_eq!(r.repo.image.as_deref(), Some("dev:1"));
    assert_eq!(r.repo.memory, Some(1 << 30));
    assert_eq!(r.chain, ["dev", "base"]);
    assert!(r.repo.setup.is_some());
    let loaded = super::config_paths::Loaded {
        file: pf.into(),
        project: Some(pf.into()),
        repo: r.repo,
        sources: r.sources,
        chain: r.chain,
        merged: r.merged,
        trusted: false,
        mounts: Vec::new(),
        base: None,
    };
    let flags = super::Args {
        image: Some("flag:1".into()),
        ..super::Args::default()
    };
    let spec = super::spec_of(&flags, Some(&loaded));
    assert_eq!(
        (spec.image.as_str(), spec.memory),
        ("flag:1", Some(1 << 30))
    );
    assert_eq!(spec.setup, None, "no opt-in, no [setup]");
    let asked = super::Args {
        trust_repo: true,
        ..flags
    };
    assert!(super::spec_of(&asked, Some(&loaded)).setup.is_some());
    // A refusal names its layer.
    let bad = user_of("[profile.dev.os]\nimage = \"d:1\"");
    let t = project("extends = \"nope\"");
    let e = resolve(Some(&bad), Some((pf, &t))).unwrap_err();
    assert!(
        e.starts_with(pf) && e.contains("has no [profile.nope]"),
        "{e}"
    );
    let e = resolve(None, Some((pf, &project("extends = \"dev\"")))).unwrap_err();
    assert!(
        e.contains("names a profile of the user's config.toml"),
        "{e}"
    );
    assert!(TOP.contains(&"extends") && TOP.contains(&"setup"));
}

#[test]
fn the_extends_chain_is_bounded_and_has_no_cycle() {
    // A chain p0 -> p1 -> ... of `n` profiles, and a last `extends`.
    let chain = |n: usize, last: Option<&str>| -> User {
        let mut text = String::new();
        for i in 0..n {
            text.push_str(&format!("[profile.p{i}]\n"));
            match (i + 1 < n, last) {
                (true, _) => text.push_str(&format!("extends = \"p{}\"\n", i + 1)),
                (false, Some(l)) => text.push_str(&format!("extends = \"{l}\"\n")),
                (false, None) => {}
            }
        }
        user_of(&text)
    };
    // (the case, the user, the length of the chain or a word of the refusal)
    let cases: Vec<(&str, User, Result<usize, &str>)> = vec![
        ("one", chain(1, None), Ok(1)),
        ("the deepest", chain(MAX_DEPTH, None), Ok(MAX_DEPTH)),
        (
            "one too deep",
            chain(MAX_DEPTH + 1, None),
            Err("deeper than 8"),
        ),
        (
            "a cycle to itself",
            chain(1, Some("p0")),
            Err("a cycle: p0 -> p0"),
        ),
        (
            "a cycle of three",
            chain(3, Some("p1")),
            Err("a cycle: p0 -> p1 -> p2 -> p1"),
        ),
        (
            "a missing parent",
            chain(2, Some("gone")),
            Err("has no [profile.gone]"),
        ),
        (
            "a missing first",
            chain(0, None),
            Err("has no [profile.p0]"),
        ),
    ];
    for (name, u, want) in cases {
        match (u.chain("p0"), want) {
            (Ok(c), Ok(n)) => assert_eq!(c.len(), n, "{name}"),
            (Err(e), Err(w)) => assert!(e.contains(w), "{name}: {e}"),
            (got, want) => panic!("{name}: {:?}, not {want:?}", got.map(|c| c.len())),
        }
    }
}
