//! TODO/cli.md T-2274: the `.podvm.toml` of a repository. One table pins
//! each refusal of the text, one each refusal of a path on the host.

use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use super::config::{cpus_word, mount, parse, Repo, MOST};
use super::config_paths::{find, load, place};

/// A new directory with a part that no other test and no other run
/// takes, in its canonical spelling.
fn scratch(name: &str) -> PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(0);
    let n = N.fetch_add(1, Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("podvm-t2274-{name}-{nanos:x}-{n}"));
    std::fs::create_dir(&d).unwrap();
    std::fs::canonicalize(&d).unwrap()
}

#[test]
fn the_text_of_a_podvm_toml_is_refused_by_one_rule_for_each_fault() {
    // (the text after `schema = 1`, a word of the refusal)
    let cases: &[(&str, &str)] = &[
        ("foo = 1", "unknown key `foo`: a .podvm.toml takes"),
        ("[box]\nmount = []", "unknown key `box.mount`"),
        ("[net]\ntailnet = true", "unknown key `net`"),
        // The `[setup]` and `extends` of this part.
        ("[setup]\nscript = \"s.sh\"", "`setup.script` is a key"),
        ("[setup]\nrun = 1", "must be a string or an array"),
        ("[setup]\nrun = [\" \"]", "a command of 1 to"),
        ("[setup]\nneeds = [\"-x\"]", "the name of a program"),
        ("[setup]\ntimeout = 0", "`setup.timeout` must be from 1"),
        ("[setup]\nfoo = 1", "unknown key `setup.foo`"),
        ("[setup]\ntimeout = 9", "holds no `run`"),
        ("extends = \"../x\"", "the name of a profile takes"),
        ("extends = 1", "must be a string"),
        ("[remote]\nssh_target = \"h\"", "`remote` is a key"),
        ("[box]\nttl = \"8h\"", "`box.ttl` is a key"),
        ("[box]\ntrust = \"none\"", "`box.trust` takes"),
        ("[box]\ntrust = 1", "`box.trust` must be a string"),
        // T-2312: the profile.
        (
            "[box]\nkernel_policy = \"mine\"",
            "`box.kernel_policy` takes",
        ),
        (
            "[box]\nkernel_policy = true",
            "`box.kernel_policy` must be a string",
        ),
        ("[box]\nallow_emulation = \"yes\"", "`box.allow_emulation`"),
        // T-2306: the data of the box.
        (
            "[box]\npersist = [\"/etc\"]",
            "`box.persist` entry \"/etc\"",
        ),
        ("[box]\npersist = [\"~/../x\"]", "`box.persist` entry"),
        (
            "[box]\npersist = [\"~\", \"~\"]",
            "a second path with the key home",
        ),
        ("[box]\npersist = \"~\"", "array of strings"),
        ("[box]\npersist_size = \"1m\"", "`box.persist_size`"),
        (
            "[box]\npersist_size = true",
            "`box.persist_size` must be a string",
        ),
        ("[os]\npodos = \"agent-box:dev\"", "`os.podos` is a key"),
        ("[box]\nmounts = [\"/etc\"]", "is absolute"),
        ("[box]\nmounts = [\"../x\"]", "holds `..`"),
        ("[box]\nmounts = [\"a/../../x\"]", "holds `..`"),
        ("[box]\nmounts = [\"a:b\"]", "a `:`"),
        ("[box]\nmounts = [\"\"]", "1 to 4096 bytes"),
        ("[box]\nmounts = \"a\"", "array of strings"),
        ("[box]\nsiblings = [\"../x\"]", "`box.siblings` takes names"),
        ("[box]\nsiblings = [\"..\"]", "`box.siblings` takes names"),
        ("[os]\nimage = \"--privileged\"", "`os.image` takes"),
        ("[os]\nimage = \"a b\"", "`os.image` takes"),
        ("name = \"-x\"", "`name` takes"),
        (
            "[env.set]\nLD_PRELOAD = \"/x.so\"",
            "`env.set.LD_PRELOAD` is refused",
        ),
        (
            "[env.set]\nBASH_ENV = \"x\"",
            "`env.set.BASH_ENV` is refused",
        ),
        (
            "[env.set]\nPODVM_MAPS = \"/:/\"",
            "`env.set.PODVM_MAPS` is refused",
        ),
        ("[env.set]\n1X = \"x\"", "not the name of a variable"),
        ("[env.set]\nX = 1", "`env.set.X` must be a string"),
        ("[env]\nset = [\"X=1\"]", "`set` must be a table"),
        ("[limits]\nmemory = \"1k\"", "`limits.memory`"),
        ("[limits]\nmemory = \"lots\"", "`limits.memory`"),
        ("[limits]\ncpus = 0", "`limits.cpus`"),
        ("[limits]\nfile_max = 1", "unknown key `limits.file_max`"),
        ("x = ", "no TOML"),
    ];
    for (rest, word) in cases {
        let text = format!("schema = 1\n{rest}\n");
        let e = parse(text.as_bytes()).unwrap_err();
        assert!(e.contains(word), "{rest:?}: {e}");
        assert!(!e.contains('\n'), "{rest:?}: one line: {e}");
    }
    // (the whole text, a word of the refusal)
    let big = format!("schema = 1\n#{}\n", "x".repeat(MOST as usize));
    let whole: &[(&[u8], &str)] = &[
        (b"", "no `schema = 1`"),
        (b"[os]\nimage = \"a\"\n", "no `schema = 1`"),
        (b"schema = 2\n", "reads only `schema = 1`"),
        (b"schema = \"1\"\n", "must be the integer 1"),
        (b"schema = 1\nname = \"\xff\"\n", "not UTF-8"),
        (big.as_bytes(), "more than 65536 bytes"),
    ];
    for (bytes, word) in whole {
        let e = parse(bytes).unwrap_err();
        assert!(
            e.contains(word),
            "{:?}: {e}",
            String::from_utf8_lossy(bytes)
        );
    }
}

#[test]
fn a_podvm_toml_gives_its_tables_and_caps_is_only_a_line() {
    let text = "schema = 1\nname = \"b1\"\nextends = \"dev\"\n[setup]\nrun = [\"make\"]\nneeds = [\"make\"]\ntimeout = 30\n[os]\nimage = \"alpine:3\"\n[box]\n\
                siblings = [\"podcrates\"]\nmounts = [\"./sub/\", \".\"]\n\
                trust = \"untrusted\"\nkernel_policy = \"own\"\nallow_emulation = true\n\
                persist = [\"~/.cargo\", \"target\"]\npersist_size = \"1g\"\n[env.set]\nX = \"hi\"\nA = \"\"\n[limits]\nmemory = \"1g\"\ncpus = 1.5\n\
                [caps]\nmax_cpus = 64\n";
    let r = parse(text.as_bytes()).unwrap();
    assert_eq!(
        r,
        Repo {
            name: Some("b1".into()),
            image: Some("alpine:3".into()),
            siblings: vec!["podcrates".into()],
            mounts: vec!["sub".into(), ".".into()],
            env: vec![("A".into(), String::new()), ("X".into(), "hi".into())],
            memory: Some(1 << 30),
            cpus: Some(1500),
            trust: Some(super::select::Trust::Untrusted),
            kernel: Some(super::profile::Kernel::Own),
            allow_emulation: Some(true),
            persist: Some(vec!["~/.cargo".into(), "target".into()]),
            persist_size: Some(1 << 30),
            extends: Some("dev".into()),
            setup: Some(super::setup::Setup {
                run: vec!["make".into()],
                needs: vec!["make".into()],
                timeout: 30,
            }),
            notes: vec![
                "`[caps]` is ignored: a file of a repository cannot set a ceiling of the host"
                    .into()
            ],
        }
    );
    assert_eq!(parse(b"schema = 1\n").unwrap(), Repo::default());
    assert_eq!(mount("a//b/./c").unwrap(), "a/b/c");
    // (thousandths, the word of `run --cpus`)
    for (m, w) in [(1000, "1"), (1500, "1.500"), (10, "0.010"), (64000, "64")] {
        assert_eq!(cpus_word(m), w);
    }
}

/// The tree of a test: `top/repo` with `.git`, `repo/sub`, `top/sib`,
/// and `out` beside `top`.
struct Tree {
    top: PathBuf,
    repo: PathBuf,
    out: PathBuf,
}

fn tree(name: &str) -> Tree {
    let top = scratch(name);
    let repo = top.join("repo");
    let out = scratch(&format!("{name}-out"));
    for d in [repo.join(".git"), repo.join("sub/deep"), top.join("sib")] {
        std::fs::create_dir_all(d).unwrap();
    }
    symlink(&out, repo.join("link")).unwrap();
    symlink(&out, top.join("sibl")).unwrap();
    symlink(repo.join("sub"), repo.join("inner")).unwrap();
    Tree { top, repo, out }
}

fn repo_of(mounts: &[&str], siblings: &[&str]) -> Repo {
    Repo {
        mounts: mounts.iter().map(|s| s.to_string()).collect(),
        siblings: siblings.iter().map(|s| s.to_string()).collect(),
        ..Repo::default()
    }
}

#[test]
fn no_path_of_a_podvm_toml_leaves_the_repository_or_the_parent_of_its_siblings() {
    let t = tree("place");
    // (the mounts, the siblings, a word of the refusal)
    let cases: &[(&[&str], &[&str], &str)] = &[
        (
            &["link"],
            &[],
            "\"link\" is refused: its path holds a symbolic link",
        ),
        (&["link/x"], &[], "holds a symbolic link"),
        (&["inner"], &[], "holds a symbolic link"),
        (&["absent"], &[], "is not there"),
        (
            &[],
            &["sibl"],
            "\"sibl\" is refused: its path holds a symbolic link",
        ),
    ];
    for (mounts, siblings, word) in cases {
        let e = place(&t.repo, &repo_of(mounts, siblings)).unwrap_err();
        assert!(e.contains(word), "{mounts:?} {siblings:?}: {e}");
    }
    // A repository at / has no parent for its siblings, and its mounts
    // would cover the image.
    let e = place(Path::new("/"), &repo_of(&[], &["etc"])).unwrap_err();
    assert!(e.contains("no parent"), "{e}");
    let e = place(Path::new("/"), &repo_of(&["home"], &[])).unwrap_err();
    assert!(e.contains("system directory /"), "{e}");
    // What stays: a mount, a sibling, an absent sibling left out; the
    // base of the binds is the parent where a sibling is there.
    let (m, base) = place(&t.repo, &repo_of(&["sub/deep", "."], &["sib", "gone"])).unwrap();
    let s = |p: &Path| p.to_str().unwrap().to_string();
    assert_eq!(
        m,
        vec![
            s(&t.repo),
            s(&t.repo.join("sub/deep")),
            s(&t.top.join("sib"))
        ]
    );
    assert_eq!(base, Some(s(&t.top)));
    let (m, base) = place(&t.repo, &repo_of(&["sub"], &[])).unwrap();
    assert_eq!((m, base), (vec![s(&t.repo.join("sub"))], Some(s(&t.repo))));
    assert_eq!(place(&t.repo, &Repo::default()).unwrap(), (vec![], None));
    for d in [&t.top, &t.out] {
        std::fs::remove_dir_all(d).unwrap();
    }
}

#[test]
fn the_file_is_found_up_to_the_root_of_the_repository_and_never_through_a_link() {
    let t = tree("find");
    let deep = t.repo.join("sub/deep");
    // No file: none.
    assert_eq!(find(&deep), None);
    // A file above the root of the repository is not its file.
    std::fs::write(t.top.join(".podvm.toml"), "schema = 1\n").unwrap();
    assert_eq!(find(&deep), None);
    // Where no parent holds .git, only the directory itself counts.
    assert_eq!(find(&t.top.join("sib")), None);
    assert_eq!(find(&t.top), Some(t.top.join(".podvm.toml")));
    // The file at the root, then a nearer one.
    std::fs::write(t.repo.join(".podvm.toml"), "schema = 1\n").unwrap();
    assert_eq!(find(&deep), Some(t.repo.join(".podvm.toml")));
    std::fs::write(
        deep.join(".podvm.toml"),
        "schema = 1\n[box]\nmounts = [\"..\"]\n",
    )
    .unwrap();
    assert_eq!(find(&deep), Some(deep.join(".podvm.toml")));
    let e = load(&deep, None).unwrap_err();
    assert!(
        e.starts_with(&format!("{}: ", deep.join(".podvm.toml").display())),
        "{e}"
    );
    std::fs::remove_file(deep.join(".podvm.toml")).unwrap();
    // (what the file is, a word of the refusal)
    let file = t.repo.join(".podvm.toml");
    let secret = t.out.join("secret");
    std::fs::write(&secret, "schema = 1\n").unwrap();
    std::fs::remove_file(&file).unwrap();
    symlink(&secret, &file).unwrap();
    let e = load(&deep, None).unwrap_err();
    assert!(e.contains("is a symbolic link"), "{e}");
    std::fs::remove_file(&file).unwrap();
    std::fs::create_dir(&file).unwrap();
    let e = load(&deep, None).unwrap_err();
    assert!(e.contains("not a regular file"), "{e}");
    std::fs::remove_dir(&file).unwrap();
    std::fs::write(&file, "schema = 1\n[os]\nimage = \"alpine:3\"\n").unwrap();
    let l = load(&deep, None).unwrap().unwrap();
    assert_eq!(l.repo.image.as_deref(), Some("alpine:3"));
    assert_eq!(l.file, file.display().to_string());
    for d in [&t.top, &t.out] {
        std::fs::remove_dir_all(d).unwrap();
    }
}
