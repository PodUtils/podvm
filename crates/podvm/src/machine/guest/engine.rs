//! `--podvm-engine`: the modules of a container engine in a guest of the
//! machine tier, TODO/machine.md T-1780 (PodUtils/podrunner#92).
//!
//! The pinned kernel (Alpine `linux-virt` 6.12) has the bridge, `veth`,
//! netfilter and overlayfs as modules of its modloop, which podvm pins by
//! its SHA-256. With the flag, podvm takes [`TOP`] and each module that
//! `modules.dep` of the modloop names for them, in the order of their
//! symbols, and the guest loads them before the command
//! (`podvm guest-net --load`). Each module out of the pinned modloop is
//! pinned with it. The list of the modules and the files stay in the
//! store, beside the kernel, after the first use.

use std::path::{Path, PathBuf};

/// The modules that a container engine needs: a network of bridges and
/// `veth` pairs, the netfilter of `iptables-nft` and of `iptables-legacy`
/// for its DNS and its port mapping, and the storage driver `overlay2`.
///
/// `crc32c_generic` comes first: `libcrc32c`, which the netfilter modules
/// need, has a soft dependency on the algorithm `crc32c` that
/// `modules.dep` does not name (`modules.softdep`), and its load fails with
/// ENOENT before it. The generic form needs no SSE4.2, which a CPU of TCG
/// may not have.
///
/// TODO/machine.md T-2269: each name has its config symbol (without
/// `CONFIG_`), so that a kernel of a variable with each of them `=y` serves
/// the engine with no module ([`super::drivers`]). `xt_tcpudp` is a part of
/// `x_tables`, so its symbol is `NETFILTER_XTABLES`.
pub const TOP: &[(&str, &str)] = &[
    ("crc32c_generic", "CRYPTO_CRC32C"),
    ("bridge", "BRIDGE"),
    ("br_netfilter", "BRIDGE_NETFILTER"),
    ("veth", "VETH"),
    ("overlay", "OVERLAY_FS"),
    ("nf_tables", "NF_TABLES"),
    ("nft_chain_nat", "NFT_NAT"),
    ("nft_masq", "NFT_MASQ"),
    ("nft_compat", "NFT_COMPAT"),
    ("nft_reject", "NFT_REJECT"),
    ("nf_reject_ipv4", "NF_REJECT_IPV4"),
    ("xt_MASQUERADE", "NETFILTER_XT_TARGET_MASQUERADE"),
    ("xt_addrtype", "NETFILTER_XT_MATCH_ADDRTYPE"),
    ("xt_conntrack", "NETFILTER_XT_MATCH_CONNTRACK"),
    ("xt_nat", "NETFILTER_XT_NAT"),
    ("xt_tcpudp", "NETFILTER_XTABLES"),
    ("xt_comment", "NETFILTER_XT_MATCH_COMMENT"),
    ("xt_mark", "NETFILTER_XT_MARK"),
    ("ip_tables", "IP_NF_IPTABLES"),
    ("iptable_nat", "IP_NF_NAT"),
    ("iptable_filter", "IP_NF_FILTER"),
    ("ip6_tables", "IP6_NF_IPTABLES"),
    ("ip6table_nat", "IP6_NF_NAT"),
    ("ip6table_filter", "IP6_NF_FILTER"),
];

/// The modules of `top` and of their dependencies, in an order where each
/// module comes after the modules that it needs
/// (`pod_guest::modloop::closure`, in the order of modprobe): `(name,
/// path)`, the path under `modules/KVER/`. A name that `modules.dep` does
/// not hold is an error: the kernel would have it built in, or not at all.
pub fn closure(dep: &str, top: &[&str]) -> Result<Vec<(String, String)>, String> {
    let wants: Vec<_> = top
        .iter()
        .map(|n| pod_guest::modloop::Want::need(n, "the pinned kernel"))
        .collect();
    let c = pod_guest::modloop::closure(dep, None, None, &wants).map_err(|f| f.to_string())?;
    if let Some(m) = c.missing.first() {
        return Err(format!("modules.dep names no module {}", m.name));
    }
    Ok(c.load.into_iter().map(|l| (l.name, l.path)).collect())
}

/// The list file of the module set `label` in `dir`, and the module files.
fn list_path(dir: &Path, label: &str) -> PathBuf {
    dir.join(format!(
        "{label}-{}.list",
        &super::kernel::modloop_sha256()[..16]
    ))
}

fn module_path(dir: &Path, name: &str) -> PathBuf {
    dir.join(format!(
        "{name}-{}.ko",
        &super::kernel::modloop_sha256()[..16]
    ))
}

/// The modules of the engine in `store_root/machine/`, in their order,
/// taken out of the pinned modloop where they are not there yet.
pub fn ensure(store_root: &Path) -> Result<Vec<(String, PathBuf)>, String> {
    set(
        store_root,
        "engine",
        &TOP.iter().map(|(n, _)| *n).collect::<Vec<_>>(),
        "--podvm-engine needs the modules of the pinned kernel, and PODVM_MACHINE_KERNEL \
         names another kernel (TODO/machine.md T-1780)",
    )
}

/// The modules of `top` and their closure in `store_root/machine/`, in
/// their order, under the list `label`; taken out of the pinned modloop
/// where they are not there yet. `refusal` is the error where
/// `PODVM_MACHINE_KERNEL` names another kernel than the pin.
pub fn set(
    store_root: &Path,
    label: &str,
    top: &[&str],
    refusal: &str,
) -> Result<Vec<(String, PathBuf)>, String> {
    if std::env::var_os("PODVM_MACHINE_KERNEL").is_some() {
        return Err(refusal.to_string());
    }
    let dir = store_root.join("machine");
    let listed = |dir: &Path| -> Option<Vec<(String, PathBuf)>> {
        let text = std::fs::read_to_string(list_path(dir, label)).ok()?;
        let v: Vec<_> = text
            .lines()
            .filter(|l| !l.is_empty())
            .map(|n| (n.to_string(), module_path(dir, n)))
            .collect();
        v.iter().all(|(_, p)| p.is_file()).then_some(v)
    };
    if let Some(v) = listed(&dir) {
        return Ok(v);
    }
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let modloop = super::kernel::fetch_modloop(&dir)?;
    let img = super::squashfs::Image::new(&modloop).map_err(|e| format!("the modloop: {e}"))?;
    let kver = super::kernel::modloop_kver(&img)?;
    let dep = img
        .read(&format!("modules/{kver}/modules.dep"))
        .map_err(|e| format!("the modloop: {e}"))?;
    let mods = closure(&String::from_utf8_lossy(&dep), top)?;
    for (n, path) in &mods {
        let bytes = img
            .read(&format!("modules/{kver}/{path}"))
            .map_err(|e| format!("the modloop: {e}"))?;
        let p = module_path(&dir, n);
        let tmp = p.with_extension("partial");
        std::fs::write(&tmp, &bytes)
            .and_then(|()| std::fs::rename(&tmp, &p))
            .map_err(|e| format!("{}: {e}", p.display()))?;
    }
    let names: Vec<&str> = mods.iter().map(|(n, _)| n.as_str()).collect();
    let list = list_path(&dir, label);
    std::fs::write(&list, names.join("\n") + "\n")
        .map_err(|e| format!("{}: {e}", list.display()))?;
    listed(&dir).ok_or_else(|| format!("{}: the modules did not stay", dir.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_closure_puts_each_dependency_first_once() {
        let dep = "kernel/net/bridge/bridge.ko: kernel/net/802/stp.ko kernel/net/llc/llc.ko\n\
                   kernel/net/802/stp.ko: kernel/net/llc/llc.ko\n\
                   kernel/net/llc/llc.ko:\n\
                   kernel/net/bridge/br_netfilter.ko: kernel/net/bridge/bridge.ko kernel/net/802/stp.ko kernel/net/llc/llc.ko\n\
                   kernel/drivers/net/veth.ko:\n";
        let got = closure(dep, &["br_netfilter", "veth", "bridge"]).unwrap();
        let names: Vec<_> = got.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["llc", "stp", "bridge", "br_netfilter", "veth"]);
        assert_eq!(got[2].1, "kernel/net/bridge/bridge.ko");
        assert!(closure(dep, &["overlay"]).unwrap_err().contains("overlay"));
    }
}
