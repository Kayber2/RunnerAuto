//! Linux DRM and PCI information. Never infer a SKU from a shared PCI id alone.
use super::*;

fn read(p: &Path, key: &str) -> Option<String> {
    fs::read_to_string(p.join(key))
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
}

fn cards() -> Vec<PathBuf> {
    let mut devices: Vec<_> = fs::read_dir("/sys/class/drm")
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| {
            e.file_name()
                .to_string_lossy()
                .strip_prefix("card")
                .is_some_and(|i| i.parse::<u32>().is_ok())
        })
        .map(|e| e.path().join("device"))
        .filter(|p| p.join("vendor").exists())
        .collect();
    devices.sort_by_key(|p| {
        (
            read(p, "vendor").as_deref() == Some("0x8086"),
            std::cmp::Reverse(
                read(p, "mem_info_vram_total")
                    .and_then(|s| s.parse::<u64>().ok())
                    .unwrap_or(0),
            ),
        )
    });
    devices
}

fn marketing(ids: &str, device: &str, revision: &str) -> Option<String> {
    ids.lines().find_map(|line| {
        let mut fields = line.splitn(3, ',').map(str::trim);
        if fields
            .next()?
            .eq_ignore_ascii_case(device.trim_start_matches("0x"))
            && fields
                .next()?
                .eq_ignore_ascii_case(revision.trim_start_matches("0x"))
        {
            return fields.next().filter(|v| !v.is_empty()).map(str::to_owned);
        }
        None
    })
}

fn pci_name(line: &str) -> Option<String> {
    let (_, desc) = line.split_once(": ")?;
    let model = desc
        .split(" (rev ")
        .next()?
        .rsplit_once(" [")
        .map_or(
            desc,
            |(left, tail)| if tail.contains(':') { left } else { desc },
        );
    let model = model.split(" (rev ").next()?.trim();
    let name = model
        .rsplit_once('[')
        .and_then(|(_, n)| n.strip_suffix(']'))
        .filter(|n| !n.contains("AMD/ATI"))
        .unwrap_or(model)
        .trim();
    let name = name
        .trim_start_matches("Advanced Micro Devices, Inc. [AMD/ATI] ")
        .trim_start_matches("NVIDIA Corporation ");
    let vendor = if desc.contains("AMD/ATI") || desc.contains("[1002:") {
        "AMD"
    } else if desc.contains("NVIDIA") {
        "NVIDIA"
    } else if desc.contains("Intel") {
        "Intel"
    } else {
        ""
    };
    Some(if name.contains(vendor) {
        name.to_owned()
    } else {
        format!("{vendor} {name}")
    })
}

pub(super) fn names() -> Vec<String> {
    let pci = Command::new("lspci")
        .args(["-Dnn"])
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    let ids = fs::read_to_string("/usr/share/libdrm/amdgpu.ids").unwrap_or_default();
    let mut names = vec![];
    for p in cards() {
        let addr = p
            .canonicalize()
            .ok()
            .and_then(|f| f.file_name().map(|n| n.to_string_lossy().into_owned()));
        let vendor = read(&p, "vendor").unwrap_or_default();
        let amd = vendor == "0x1002";
        let name = read(&p, "product_name")
            .filter(|n| n.contains("Radeon") || n.contains("GeForce") || n.contains("Intel"))
            .or_else(|| {
                if amd {
                    marketing(&ids, &read(&p, "device")?, &read(&p, "revision")?)
                } else {
                    None
                }
            })
            .or_else(|| {
                pci.lines()
                    .find(|l| l.split_whitespace().next() == addr.as_deref())
                    .and_then(pci_name)
            })
            .unwrap_or_else(|| {
                match vendor.as_str() {
                    "0x1002" => "AMD Radeon",
                    "0x10de" => "NVIDIA",
                    "0x8086" => "Intel",
                    _ => "GPU",
                }
                .into()
            });
        names.push(name);
    }
    if names.is_empty() {
        names.extend(
            pci.lines()
                .filter(|l| ["[0300]", "[0302]", "[0380]"].iter().any(|k| l.contains(k)))
                .filter_map(pci_name),
        );
    }
    // On a single GPU Mesa can disambiguate a shared PCI label via its renderer string.
    if names.len() == 1 && names[0].contains(" / ") && names[0].contains("Radeon") {
        if let Ok(output) = Command::new("timeout")
            .args(["2s", "glxinfo", "-B"])
            .output()
        {
            if let Some(renderer) = String::from_utf8_lossy(&output.stdout)
                .lines()
                .find_map(|l| l.trim().strip_prefix("OpenGL renderer string: "))
                .and_then(|v| v.split(" (").next())
                .filter(|v| v.starts_with("AMD Radeon RX ") && !v.contains(" / "))
            {
                names[0] = renderer.to_owned();
            }
        }
    }
    names
}

pub(crate) fn snapshot() -> Vec<(&'static str, String)> {
    let mut rows = vec![];
    for p in cards() {
        if let Some(n) = read(&p, "mem_info_vram_total")
            .and_then(|s| s.parse::<u64>().ok())
            .filter(|n| *n > 0)
        {
            rows.push(("VRAM", format!("{:.1} GiB", n as f64 / 1073741824.)));
        }
        if let Some(driver) = p
            .join("driver")
            .canonicalize()
            .ok()
            .and_then(|d| d.file_name().map(|s| s.to_string_lossy().into_owned()))
        {
            rows.push(("Driver", driver));
        }
    }
    if let Some(cpu) = read(Path::new("/proc"), "cpuinfo").and_then(|s| {
        s.lines()
            .find(|l| l.starts_with("model name"))
            .and_then(|l| l.split_once(':'))
            .map(|(_, s)| s.trim().replace("(R)", "").replace("(TM)", ""))
    }) {
        rows.push(("CPU", cpu));
    }
    if let Some(n) = read(Path::new("/proc"), "meminfo").and_then(|s| {
        s.lines()
            .find(|l| l.starts_with("MemTotal:"))
            .and_then(|l| l.split_whitespace().nth(1))?
            .parse::<u64>()
            .ok()
    }) {
        rows.push(("RAM", format!("{:.1} GiB", n as f64 / 1048576.)));
    }
    rows.push(("Linux", std::env::consts::ARCH.into()));
    rows
}
type Rows = Vec<(&'static str, String)>;
pub(super) fn refresh(ui: &egui::Ui) {
    ui.data_mut(|d| d.remove::<Rows>(egui::Id::new("linux-hardware")));
}
pub(super) fn details(ui: &mut egui::Ui, pal: &Palette, locale: UiLocale) {
    let rows = ui.data_mut(|d| {
        d.get_temp_mut_or_insert_with::<Rows>(egui::Id::new("linux-hardware"), snapshot)
            .clone()
    });
    for (k, v) in rows {
        let label = if k == "Driver" {
            i18n::tr(locale, "Driver", "Driver", "Controlador")
        } else {
            k
        };
        style::stat_row(ui, pal, label, &v, pal.text_primary);
    }
    style::stat_row(
        ui,
        pal,
        "AVX2",
        if cpu_supports_avx2() {
            i18n::tr(locale, "Sim", "Yes", "Sí")
        } else {
            i18n::tr(locale, "Não", "No", "No")
        },
        pal.text_primary,
    );
}
#[test]
fn ambiguous_pci_model() {
    assert_eq!(pci_name("0000:03:00.0 VGA compatible controller [0300]: Advanced Micro Devices, Inc. [AMD/ATI] Navi 44 [Radeon RX 9050 / 9060 XT] [1002:7590] (rev c0)").unwrap(),"AMD Radeon RX 9050 / 9060 XT");
    assert_eq!(
        marketing("7590, C0, AMD Radeon RX 9060 XT", "0x7590", "0xc0").as_deref(),
        Some("AMD Radeon RX 9060 XT")
    );
    assert!(marketing("7590, C0, AMD Radeon RX 9060 XT", "0x7590", "0xc1").is_none());
}
