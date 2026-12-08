#![forbid(unsafe_code)]
//! SigmaOS-virtual-desktop — virtual desktop inventory.
//!
//! Parses `wmctrl -d` (desktop list) and `xprop` EWMH props
//! (_NET_DESKTOP_NAMES, _NET_CURRENT_DESKTOP, _NET_NUMBER_OF_DESKTOPS)
//! for desktop count, names, and current index.

/// One virtual desktop.
#[derive(Debug, Clone, PartialEq)]
pub struct Desktop {
    pub index: u32,
    pub name: String,
    pub current: bool,
    pub geometry: (i32, i32, u32, u32),
    pub viewport: (i32, i32),
}

/// Parse `wmctrl -d` line.
/// "0  * DG: 1920x1080  VP: 0,0  WA: 0,0 1920x1080  Workspace 1"
pub fn parse_wmctrl_d(text: &str) -> Vec<Desktop> {
    text.lines()
        .filter_map(|l| {
            let t = l.trim();
            let mut it = t.split_whitespace();
            let index: u32 = it.next()?.parse().ok()?;
            let current = it.next()? == "*";
            if it.next()? != "DG:" {
                return None;
            }
            let (w, _h) = it.next()?.split_once('x')?;
            if it.next()? != "VP:" {
                return None;
            }
            let (vx, vy) = it.next()?.split_once(',')?;
            if it.next()? != "WA:" {
                return None;
            }
            let _wa = it.next()?;
            let wa_geo = it.next()?;
            let (_aw, ah) = wa_geo.split_once('x')?;
            let name = it.collect::<Vec<_>>().join(" ");
            Some(Desktop {
                index,
                name,
                current,
                geometry: (
                    vx.parse().ok()?,
                    vy.parse().ok()?,
                    w.parse().ok()?,
                    ah.parse().ok()?,
                ),
                viewport: (0, 0),
            })
        })
        .collect()
}

/// Parse `xprop` output for _NET props.
pub fn parse_net_desktops(xprop: &str) -> (Option<u32>, Option<u32>, Vec<String>) {
    // returns (number_of_desktops, current_desktop, names)
    let mut n = None;
    let mut cur = None;
    let mut names = Vec::new();
    let mut lines = xprop.lines().peekable();
    while let Some(line) = lines.next() {
        if let Some(v) = line.strip_prefix("_NET_NUMBER_OF_DESKTOPS(CARDINAL) = ") {
            n = v.trim().parse().ok();
        } else if let Some(v) = line.strip_prefix("_NET_CURRENT_DESKTOP(CARDINAL) = ") {
            cur = v.trim().parse().ok();
        } else if let Some(v) = line.strip_prefix("_NET_DESKTOP_NAMES(UTF8_STRING) = ") {
            // value may span continuation lines; each line is one desktop name
            // xprop escapes embedded newlines as literal "\n" inside the value
            let v = v.replace("\\n", "\n");
            let mut parts: Vec<&str> = vec![v.as_str()];
            while let Some(&next) = lines.peek() {
                if next.contains(" = ") || next.trim().is_empty() {
                    break;
                }
                parts.push(next.trim());
                lines.next();
            }
            let flat: Vec<String> = parts
                .iter()
                .flat_map(|p| {
                    p.split('\n')
                        .flat_map(|s| s.split("\", \""))
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                        .collect::<Vec<_>>()
                })
                .collect();
            names = flat
                .iter()
                .enumerate()
                .map(|(i, s)| {
                    let s = s.trim();
                    let base = if i == 0 {
                        // strip "0x...  " prefix if present
                        s.split_whitespace()
                            .skip_while(|t| t.starts_with("0x"))
                            .collect::<Vec<_>>()
                            .join(" ")
                    } else {
                        s.to_string()
                    };
                    base.trim_matches(|c| c == '"' || c == ',')
                        .trim()
                        .to_string()
                })
                .collect();
        }
    }
    (n, cur, names)
}

/// Live wmctrl desktops.
pub fn live_desktops() -> Vec<Desktop> {
    let Ok(out) = std::process::Command::new("wmctrl").args(["-d"]).output() else {
        return vec![];
    };
    if !out.status.success() {
        return vec![];
    }
    parse_wmctrl_d(&String::from_utf8_lossy(&out.stdout))
}

/// Live EWMH props via xprop on root.
pub fn live_net() -> (Option<u32>, Option<u32>, Vec<String>) {
    let Ok(out) = std::process::Command::new("xprop")
        .args([
            "-root",
            "_NET_NUMBER_OF_DESKTOPS",
            "_NET_CURRENT_DESKTOP",
            "_NET_DESKTOP_NAMES",
        ])
        .output()
    else {
        return (None, None, vec![]);
    };
    if !out.status.success() {
        return (None, None, vec![]);
    }
    parse_net_desktops(&String::from_utf8_lossy(&out.stdout))
}

/// Current desktop index (from wmctrl list).
pub fn current_index(desktops: &[Desktop]) -> Option<u32> {
    desktops.iter().find(|d| d.current).map(|d| d.index)
}

/// Desktop switching plan: wmctrl -s <idx>.
pub fn switch_cmd(index: u32) -> Vec<String> {
    vec!["wmctrl".into(), "-s".into(), index.to_string()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_d_line() {
        let t = "0  * DG: 1920x1080  VP: 0,0  WA: 0,0 1920x1080  Workspace 1\n1  - DG: 1920x1080  VP: 0,0  WA: 0,0 1920x1080  Work\n";
        let v = parse_wmctrl_d(t);
        assert_eq!(v.len(), 2);
        assert!(v[0].current);
        assert_eq!(v[0].name, "Workspace 1");
    }

    #[test]
    fn parse_net() {
        let t = "_NET_NUMBER_OF_DESKTOPS(CARDINAL) = 2\n_NET_CURRENT_DESKTOP(CARDINAL) = 0\n_NET_DESKTOP_NAMES(UTF8_STRING) = Workspace 1\nWorkspace 2\n";
        let (n, c, names) = parse_net_desktops(t);
        assert_eq!(n, Some(2));
        assert_eq!(c, Some(0));
        assert_eq!(names.len(), 2);
    }
}
