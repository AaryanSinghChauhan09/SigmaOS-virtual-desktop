#![forbid(unsafe_code)]
use virtual_desktop::*;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("switch") => {
            let idx: u32 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(0);
            println!("{}", switch_cmd(idx).join(" "));
        }
        _ => {
            let ds = live_desktops();
            if ds.is_empty() {
                println!("no wmctrl/EWMH desktops detected");
                return;
            }
            let (n, cur, names) = live_net();
            println!("desktops: {}", ds.len());
            for d in &ds {
                println!(
                    "  {} {} {}x{} @{}+{}  {:?}",
                    if d.current { "*" } else { " " },
                    d.index,
                    d.geometry.2,
                    d.geometry.3,
                    d.geometry.0,
                    d.geometry.1,
                    d.name
                );
            }
            if let Some(n) = n {
                println!("_NET_NUMBER_OF_DESKTOPS={n} current={cur:?} names={names:?}");
            }
        }
    }
}
