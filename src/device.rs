use std::path::Path;
use std::time::Duration;

use anyhow::{Result, bail};
use serde::Serialize;
use sysinfo::{Components, Networks};

use crate::app_usage::Metric;
use crate::process::{self, Finished};

const TIME_LIMIT: Duration = Duration::from_secs(5);
const KELVIN: i64 = 273;
const PROCESSOR_SENSORS: [&str; 4] = ["PMU tdie", "PMU2 tdie", "pACC", "eACC"];
const SANE_TEMPERATURES: std::ops::Range<f32> = 1.0..130.0;
const NO_ROUTE: &str = "not in table";
const HIDDEN_HARDWARE_ADDRESS: &str = "02:00:00:00:00:00";

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Device {
    pub processor_temperature: Option<f32>,
    pub drive: Option<Drive>,
    pub link: Option<Link>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Drive {
    pub name: Option<String>,
    pub read: Option<u64>,
    pub written: Option<u64>,
    pub temperature: Option<i64>,
    pub health: Option<u8>,
    pub is_verified: Option<bool>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Link {
    pub interface: String,
    pub port: Option<String>,
    pub is_active: Option<bool>,
    pub hardware_address: Option<String>,
    pub is_hardware_address_hidden: bool,
    pub factory_address: Option<String>,
    pub addresses: Vec<String>,
    pub received: Option<u64>,
    pub sent: Option<u64>,
}

pub fn read(metric: Metric) -> Result<Device> {
    Ok(match metric {
        Metric::Cpu => Device {
            processor_temperature: processor_temperature(),
            ..Device::default()
        },
        Metric::Memory => Device::default(),
        Metric::Disk => Device {
            drive: Some(drive()?),
            ..Device::default()
        },
        Metric::Network => Device {
            link: link()?,
            ..Device::default()
        },
    })
}

fn output(program: &str, args: &[&str]) -> Result<String> {
    let finished = process::run(Path::new(program), args, Path::new("/"), TIME_LIMIT)?;
    if !finished.success {
        bail!("{program} failed: {}", finished.stderr.trim());
    }
    Ok(finished.stdout)
}

fn processor_temperature() -> Option<f32> {
    let sensors = Components::new_with_refreshed_list().ok()?;
    hottest(
        sensors
            .iter()
            .map(|sensor| (sensor.label(), sensor.temperature())),
    )
}

fn hottest<'a>(sensors: impl Iterator<Item = (&'a str, Option<f32>)>) -> Option<f32> {
    sensors
        .filter(|(label, _)| {
            PROCESSOR_SENSORS
                .iter()
                .any(|prefix| label.starts_with(prefix))
        })
        .filter_map(|(_, temperature)| temperature)
        .filter(|temperature| SANE_TEMPERATURES.contains(temperature))
        .max_by(f32::total_cmp)
}

fn drive() -> Result<Drive> {
    let info = output("/usr/sbin/diskutil", &["info", "-plist", "disk0"])?;
    let tree = output(
        "/usr/sbin/ioreg",
        &["-r", "-c", "IONVMeController", "-l", "-w0"],
    )?;
    Ok(parse_drive(&info, &tree))
}

fn parse_drive(info: &str, tree: &str) -> Drive {
    let (read, written) = tree
        .lines()
        .find_map(|line| {
            Some((
                counter(line, "Bytes (Read)")?,
                counter(line, "Bytes (Write)")?,
            ))
        })
        .unzip();
    let number = |key: &str| value(info, key)?.parse::<i64>().ok();
    Drive {
        name: value(info, "MediaName").map(str::to_owned),
        read,
        written,
        temperature: number("TEMPERATURE").map(|kelvin| kelvin - KELVIN),
        health: number("PERCENTAGE_USED")
            .and_then(|used| u8::try_from(100 - used.clamp(0, 100)).ok()),
        is_verified: value(info, "SMARTStatus")
            .filter(|status| *status != "Not Supported")
            .map(|status| status == "Verified"),
    }
}

fn counter(line: &str, name: &str) -> Option<u64> {
    let (_, rest) = line.split_once(&format!("\"{name}\"="))?;
    let end = rest
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(rest.len());
    rest[..end].parse().ok()
}

fn value<'a>(plist: &'a str, key: &str) -> Option<&'a str> {
    let (_, rest) = plist.split_once(&format!("<key>{key}</key>"))?;
    let (_, rest) = rest.split_once('>')?;
    Some(rest.split_once('<')?.0)
}

fn link() -> Result<Option<Link>> {
    if let Some(interface) = default_interface("-inet")? {
        return link_of(&interface).map(Some);
    }
    let Some(interface) = default_interface("-inet6")? else {
        return Ok(None);
    };
    Ok(Some(link_of(&interface)?).filter(has_address))
}

fn default_interface(family: &str) -> Result<Option<String>> {
    interface_of(&process::run(
        Path::new("/sbin/route"),
        &["-n", "get", family, "default"],
        Path::new("/"),
        TIME_LIMIT,
    )?)
}

fn interface_of(route: &Finished) -> Result<Option<String>> {
    if let Some(interface) = field(&route.stdout, "interface:") {
        return Ok(Some(interface.to_owned()));
    }
    if route.stderr.contains(NO_ROUTE) {
        return Ok(None);
    }
    bail!("/sbin/route failed: {}", route.stderr.trim())
}

fn has_address(link: &Link) -> bool {
    !link.addresses.is_empty()
}

fn link_of(interface: &str) -> Result<Link> {
    let state = output("/sbin/ifconfig", &[interface])?;
    let ports = output("/usr/sbin/networksetup", &["-listallhardwareports"])?;
    let networks = Networks::new_with_refreshed_list().ok();
    let traffic = networks.as_ref().and_then(|networks| {
        networks
            .iter()
            .find(|(name, _)| name.to_str() == Some(interface))
            .map(|(_, data)| (data.total_received(), data.total_transmitted()))
    });
    Ok(Link {
        received: traffic.map(|(received, _)| received),
        sent: traffic.map(|(_, sent)| sent),
        ..parse_link(interface, &state, &ports)
    })
}

fn field<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    text.lines()
        .find_map(|line| line.trim().strip_prefix(name))
        .map(str::trim)
}

fn parse_link(interface: &str, state: &str, ports: &str) -> Link {
    let addresses = |family: &str| {
        state
            .lines()
            .filter_map(|line| line.trim().strip_prefix(family))
            .filter(|rest| !rest.contains("temporary") && !rest.contains("deprecated"))
            .filter_map(|rest| rest.split_whitespace().next())
            .filter(|address| !address.contains('%'))
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    let (hidden, known): (Vec<_>, Vec<_>) = field(state, "ether ")
        .into_iter()
        .partition(|address| *address == HIDDEN_HARDWARE_ADDRESS);
    let port = ports
        .split("\n\n")
        .find(|port| field(port, "Device:") == Some(interface));
    Link {
        interface: interface.to_owned(),
        port: port
            .and_then(|port| field(port, "Hardware Port:"))
            .map(str::to_owned),
        is_active: field(state, "status:").map(|status| status == "active"),
        hardware_address: known.first().map(|address| (*address).to_owned()),
        is_hardware_address_hidden: !hidden.is_empty(),
        factory_address: port
            .and_then(|port| field(port, "Ethernet Address:"))
            .filter(|address| address.contains(':') && *address != HIDDEN_HARDWARE_ADDRESS)
            .map(str::to_owned),
        addresses: [addresses("inet "), addresses("inet6 ")].concat(),
        received: None,
        sent: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nhiệt_độ_lấy_cảm_biến_nóng_nhất_của_chip_và_bỏ_giá_trị_vô_lý() {
        let sensors = [
            ("PMU tdie1", Some(44.5)),
            ("PMU2 tdie3", Some(47.0)),
            ("PMU tdie2", Some(-9202.0)),
            ("PMU tdie4", None),
            ("gas gauge battery", Some(60.0)),
        ];
        assert_eq!(hottest(sensors.into_iter()), Some(47.0));
        assert_eq!(hottest(sensors.into_iter().skip(2)), None);
    }

    #[test]
    fn ổ_đĩa_đổi_độ_kelvin_và_phần_đã_hao_thành_phần_còn_tốt() {
        let info = "<key>MediaName</key>\n<string>Drive</string>\n<key>SMARTStatus</key>\n<string>Verified</string>\n<key>PERCENTAGE_USED</key>\n<integer>3</integer>\n<key>TEMPERATURE</key>\n<integer>314</integer>\n";
        let tree = "| \"Statistics\" = {\"Bytes (Read)\"=63,\"Operations (Write)\"=2,\"Bytes (Write)\"=51}\n";
        assert_eq!(
            parse_drive(info, tree),
            Drive {
                name: Some("Drive".into()),
                read: Some(63),
                written: Some(51),
                temperature: Some(41),
                health: Some(97),
                is_verified: Some(true),
            }
        );
    }

    #[test]
    fn ổ_không_báo_tình_trạng_thì_để_trống_chứ_không_báo_tốt() {
        let drive = parse_drive(
            "<key>SMARTStatus</key>\n<string>Not Supported</string>\n",
            "",
        );
        assert_eq!(
            (
                drive.read,
                drive.temperature,
                drive.health,
                drive.is_verified
            ),
            (None, None, None, None)
        );
    }

    #[test]
    fn kết_nối_nêu_cổng_trạng_thái_và_bỏ_địa_chỉ_tạm_cùng_địa_chỉ_liên_kết() {
        let state = "en0: flags=8863<UP> mtu 1500\n\tether 02:00:00:00:00:01\n\tinet6 fe80::1%en0 prefixlen 64 secured scopeid 0xf\n\tinet6 2001:db8::1 prefixlen 64 autoconf secured\n\tinet6 2001:db8::2 prefixlen 64 autoconf temporary\n\tinet 192.0.2.7 netmask 0xffffff00 broadcast 192.0.2.255\n\tstatus: active\n";
        let ports = "\nHardware Port: Ethernet\nDevice: en4\nEthernet Address: x\n\nHardware Port: Wi-Fi\nDevice: en0\nEthernet Address: y\n";
        let link = parse_link("en0", state, ports);
        assert_eq!(link.port.as_deref(), Some("Wi-Fi"));
        assert_eq!(link.is_active, Some(true));
        assert_eq!(link.hardware_address.as_deref(), Some("02:00:00:00:00:01"));
        assert_eq!(link.addresses, ["192.0.2.7", "2001:db8::1"]);
        assert_eq!(parse_link("utun4", "", ports).port, None);
    }

    #[test]
    fn địa_chỉ_gốc_lấy_đúng_cổng_và_không_nhận_số_giả() {
        let ports = "\nHardware Port: Ethernet\nDevice: en4\nEthernet Address: 02:00:00:00:00:04\n\nHardware Port: Wi-Fi\nDevice: en0\nEthernet Address: 02:00:00:00:00:07\n\nHardware Port: Bridge\nDevice: bridge0\nEthernet Address: N/A\n\nHardware Port: Hidden\nDevice: en9\nEthernet Address: 02:00:00:00:00:00\n";
        let factory = |interface| parse_link(interface, "", ports).factory_address;
        assert_eq!(factory("en0").as_deref(), Some("02:00:00:00:00:07"));
        assert_eq!(factory("bridge0"), None);
        assert_eq!(factory("en9"), None);
        assert_eq!(factory("utun4"), None);
    }

    #[test]
    fn địa_chỉ_mac_bị_macos_che_thì_không_trả_số_giả() {
        let state = "en0: flags=8863<UP> mtu 1500\n\tether 02:00:00:00:00:00\n\tstatus: active\n";
        let hidden = parse_link("en0", state, "");
        assert_eq!(
            (hidden.hardware_address, hidden.is_hardware_address_hidden),
            (None, true)
        );
        let tunnel = parse_link("utun4", "utun4: flags=8051<UP> mtu 1380\n", "");
        assert_eq!(
            (tunnel.hardware_address, tunnel.is_hardware_address_hidden),
            (None, false)
        );
    }

    fn routed(success: bool, stdout: &str, stderr: &str) -> Result<Option<String>> {
        interface_of(&Finished {
            success,
            stdout: stdout.into(),
            stderr: stderr.into(),
            stdout_truncated: false,
        })
    }

    #[test]
    fn không_có_tuyến_mặc_định_khác_với_lệnh_route_bị_lỗi() {
        let found = routed(true, "destination: default\n  interface: en0\n", "").unwrap();
        assert_eq!(found.as_deref(), Some("en0"));
        let none = "route: writing to routing socket: not in table\n";
        assert_eq!(routed(true, "", none).unwrap(), None);
        for success in [true, false] {
            let error = routed(success, "", "route: socket: denied\n").unwrap_err();
            assert!(error.to_string().contains("socket: denied"), "{error}");
        }
    }

    #[test]
    fn tuyến_ipv6_chỉ_tính_là_có_mạng_khi_giao_diện_có_địa_chỉ_dùng_được() {
        let idle = "utun0: flags=8051<UP>\n\tinet6 fe80::1%utun0 prefixlen 64\n";
        let online = "en0: flags=8863<UP>\n\tinet6 2001:db8::1 prefixlen 64 autoconf secured\n";
        assert!(!has_address(&parse_link("utun0", idle, "")));
        assert!(has_address(&parse_link("en0", online, "")));
    }

    fn has_internal_drive() -> bool {
        output("/usr/sbin/ioreg", &["-r", "-c", "IONVMeController", "-d1"])
            .is_ok_and(|tree| !tree.trim().is_empty())
    }

    #[test]
    fn mỗi_chỉ_số_chỉ_đọc_phần_của_nó_trên_máy_thật() {
        assert_eq!(read(Metric::Memory).unwrap(), Device::default());
        let cpu = read(Metric::Cpu).unwrap();
        assert!(cpu.drive.is_none() && cpu.link.is_none());
        let drive = read(Metric::Disk).unwrap().drive.unwrap();
        assert_eq!(drive.read.is_some(), drive.written.is_some());
        if has_internal_drive() {
            assert!(drive.read.unwrap() > 0);
        }
        assert!(read(Metric::Network).unwrap().drive.is_none());
    }
}
