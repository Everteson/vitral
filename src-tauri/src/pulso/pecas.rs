//! As peças do PC, com tudo o que o Windows conta sobre elas sem administrador. A ficha da placa-mãe é lida uma vez; endereços e espaço livre, a cada pedido.
use std::{collections::HashMap, os::windows::{fs::OpenOptionsExt, io::AsRawHandle}, sync::OnceLock};
use serde::Serialize;
use windows::{core::*, Win32::{Devices::{DeviceAndDriverInstallation::*, Properties::*}, Foundation::*, NetworkManagement::IpHelper::*, Networking::WinSock::*, Storage::FileSystem::*, System::{Ioctl::*, SystemInformation::*, Threading::*, IO::DeviceIoControl}}};

#[derive(Serialize, Clone, Default, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Volume { pub letra: String, pub nome: String, pub sistema: String, pub total: u64, pub livre: u64 }
#[derive(Serialize, Clone, Default, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Unidade { /** "C: E:", como o Windows junta. */ pub nome: String, pub numero: u32, pub modelo: String, pub firmware: String, pub tipo: String, /** Do disco inteiro. */ pub total: u64, pub setor: u32, pub trim: bool, pub saude: Option<super::saude::Saude>, pub volumes: Vec<Volume> }
#[derive(Serialize, Clone, Default, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Pente { pub lugar: String, pub canal: String, pub tamanho: u64, pub tipo: String, pub marca: String, pub modelo: String, /** A velocidade em uso, e a que ele aguenta. */ pub mts: u32, pub mts_max: u32, /** Em bits. */ pub barramento: u32, pub volts: f32, pub fileiras: u32 }
#[derive(Serialize, Clone, Default, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Rede { pub nome: String, pub conexao: String, pub wifi: bool, /** Em bits por segundo. */ pub vel: u64, pub ipv4: Vec<String>, pub ipv6: Vec<String>, pub mascara: String, pub roteador: Vec<String>, pub dns: Vec<String>, pub dhcp: bool, pub mac: String, pub mtu: u32 }
#[derive(Serialize, Clone, Default, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Pecas {
    pub nucleos: u32, pub logicos: u32, /** Em bytes. */ pub cache_l1: u64, pub cache_l2: u64, pub cache_l3: u64, pub encaixe_cpu: String, pub base: u32, pub virtual_ligada: bool, pub placa_mae: String, pub bios: String,
    pub memoria: String, pub pentes: Vec<Pente>, pub encaixes: u32, pub mts: u32, pub canais: u32, /** Bits de todos os canais juntos. */ pub barramento: u32, /** Bytes por segundo, no melhor caso. */ pub banda: u64, pub instalada: u64,
    pub discos: Vec<Unidade>, pub rede: Rede,
}

fn processador(p: &mut Pecas) {
    unsafe {
        let mut n = 0u32;
        let _ = GetLogicalProcessorInformation(None, &mut n);
        let mut v = vec![SYSTEM_LOGICAL_PROCESSOR_INFORMATION::default(); n as usize / size_of::<SYSTEM_LOGICAL_PROCESSOR_INFORMATION>() + 1];
        if GetLogicalProcessorInformation(Some(v.as_mut_ptr()), &mut n).is_err() { return }
        for i in &v[..n as usize / size_of::<SYSTEM_LOGICAL_PROCESSOR_INFORMATION>()] {
            if i.Relationship == RelationProcessorCore { p.nucleos += 1 }
            if i.Relationship == RelationCache { let c = i.Anonymous.Cache; *match c.Level { 1 => &mut p.cache_l1, 2 => &mut p.cache_l2, 3 => &mut p.cache_l3, _ => continue } += c.Size as u64 }
        }
        p.virtual_ligada = IsProcessorFeaturePresent(PF_VIRT_FIRMWARE_ENABLED).as_bool();
        let mut kb = 0u64;
        if GetPhysicallyInstalledSystemMemory(&mut kb).is_ok() { p.instalada = kb << 10 }
    }
    p.logicos = super::processos::nucleos();
    p.base = super::maquina::processador().1;
}
/// "P0 CHANNEL A" e "DIMM_A1" dizem o canal. Sem uma letra dessas, não se chuta.
fn canal(lugar: &str, banco: &str) -> String {
    for t in [banco, lugar] {
        let t = t.to_uppercase();
        if let Some(c) = t.split("CHANNEL").nth(1).and_then(|r| r.trim_start_matches([' ', '_', '-']).chars().next()).filter(char::is_ascii_alphanumeric) { return c.to_string() }
        if let Some(r) = t.split("DIMM").nth(1) { let r = r.trim_start_matches([' ', '_', '-']).as_bytes(); if r.first().is_some_and(|c| (b'A'..=b'H').contains(c)) && r.get(1).is_some_and(u8::is_ascii_digit) { return (r[0] as char).to_string() } }
    }
    String::new()
}
/// A ficha que a placa-mãe entrega. Cada peça é um bloco fixo, seguido dos textos dele e de dois zeros.
fn ficha(p: &mut Pecas, b: &[u8]) {
    let mut i = 8;
    while i + 4 <= b.len() {
        let (tipo, n) = (b[i], b[i + 1] as usize);
        if n < 4 || i + n > b.len() { break }
        let f = &b[i..i + n];
        i += n;
        let de = i;
        while i + 1 < b.len() && (b[i] != 0 || b[i + 1] != 0) { i += 1 }
        let textos: Vec<String> = b[de.min(b.len())..i.min(b.len())].split(|c| *c == 0).map(|t| String::from_utf8_lossy(t).trim().to_string()).collect();
        i += 2;
        let um = |o: usize| f.get(o).copied().unwrap_or(0) as u32;
        let par = |o: usize| um(o) | um(o + 1) << 8;
        // O campo diz a ordem do texto, a partir de 1. "To Be Filled" e parentes são ficha em branco.
        let texto = |o: usize| (um(o) as usize).checked_sub(1).and_then(|k| textos.get(k)).filter(|t| !["to be filled", "default string", "unknown", "not specified", "system manufacturer"].iter().any(|r| t.to_lowercase().starts_with(r))).cloned().unwrap_or_default();
        match tipo {
            0 => p.bios = [texto(4), texto(5), texto(8)].iter().filter(|t| !t.is_empty()).cloned().collect::<Vec<_>>().join(", "),
            2 if p.placa_mae.is_empty() => p.placa_mae = format!("{} {}", texto(4), texto(5)).trim().to_string(),
            4 if p.encaixe_cpu.is_empty() => p.encaixe_cpu = texto(4),
            17 => {
                p.encaixes += 1;
                let t = par(0x0C);
                if t == 0 { continue }
                let tamanho = match t { 0xFFFF => 0, 0x7FFF => ((par(0x1C) | par(0x1E) << 16) as u64 & 0x7FFF_FFFF) << 20, _ if t & 0x8000 != 0 => ((t & 0x7FFF) as u64) << 10, _ => (t as u64) << 20 };
                let (lugar, banco) = (texto(0x10), texto(0x11));
                let x = Pente { canal: canal(&lugar, &banco), lugar, tamanho, tipo: match um(0x12) { 0x18 => "DDR3", 0x1A => "DDR4", 0x1D => "LPDDR3", 0x1E => "LPDDR4", 0x22 => "DDR5", 0x23 => "LPDDR5", _ => "" }.into(), marca: texto(0x17), modelo: texto(0x1A), mts: if par(0x20) > 0 { par(0x20) } else { par(0x15) }, mts_max: par(0x15), barramento: match par(0x0A) { 0xFFFF => 0, b => b }, volts: par(0x26) as f32 / 1000.0, fileiras: um(0x1B) & 15 };
                p.mts = p.mts.max(x.mts);
                p.memoria = x.tipo.clone();
                p.pentes.push(x);
            }
            127 => break,
            _ => {}
        }
    }
    let mut c: Vec<&str> = p.pentes.iter().map(|x| x.canal.as_str()).filter(|c| !c.is_empty()).collect();
    c.sort_unstable(); c.dedup();
    p.canais = c.len() as u32;
    p.barramento = p.canais * p.pentes.iter().map(|x| x.barramento).max().unwrap_or(0);
    p.banda = p.barramento as u64 / 8 * p.mts as u64 * 1_000_000;
}

// ---------- discos ----------
pub fn abrir(caminho: &str) -> Option<std::fs::File> { std::fs::OpenOptions::new().access_mode(0).share_mode(7).open(caminho).ok() }
fn perguntar<T: Default>(f: &std::fs::File, qual: STORAGE_PROPERTY_ID) -> Option<T> {
    let (mut r, q, mut n) = (T::default(), STORAGE_PROPERTY_QUERY { PropertyId: qual, QueryType: PropertyStandardQuery, ..Default::default() }, 0u32);
    unsafe { DeviceIoControl(HANDLE(f.as_raw_handle()), IOCTL_STORAGE_QUERY_PROPERTY, Some(&q as *const _ as _), size_of_val(&q) as u32, Some(&mut r as *mut _ as _), size_of::<T>() as u32, Some(&mut n), None) }.ok()?;
    (n > 0).then_some(r)
}
fn numero(f: &std::fs::File) -> Option<u32> { let mut d = STORAGE_DEVICE_NUMBER::default(); unsafe { DeviceIoControl(HANDLE(f.as_raw_handle()), IOCTL_STORAGE_GET_DEVICE_NUMBER, None, 0, Some(&mut d as *mut _ as _), size_of_val(&d) as u32, None, None) }.ok()?; (d.DeviceType == 7).then_some(d.DeviceNumber) }
fn volumes() -> HashMap<u32, Vec<Volume>> {
    let (letras, mut v) = (unsafe { GetLogicalDrives() }, HashMap::<u32, Vec<Volume>>::new());
    for l in (0..26u8).filter(|i| letras >> i & 1 == 1).map(|i| (b'A' + i) as char) {
        let raiz = HSTRING::from(format!("{l}:\\"));
        const FIXO: u32 = 3;
        if unsafe { GetDriveTypeW(&raiz) } != FIXO { continue }
        let Some(n) = abrir(&format!("\\\\.\\{l}:")).and_then(|f| numero(&f)) else { continue };
        let (mut x, mut nome, mut sis) = (Volume { letra: format!("{l}:"), ..Default::default() }, [0u16; 64], [0u16; 32]);
        unsafe { let _ = GetDiskFreeSpaceExW(&raiz, None, Some(&mut x.total), Some(&mut x.livre)); let _ = GetVolumeInformationW(&raiz, Some(&mut nome), None, None, None, Some(&mut sis)); }
        let t = |b: &[u16]| String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(b.len())]);
        (x.nome, x.sistema) = (t(&nome), t(&sis));
        v.entry(n).or_default().push(x);
    }
    v
}
pub fn disco(n: u32, volumes: Vec<Volume>) -> Option<Unidade> {
    let f = abrir(&format!("\\\\.\\PhysicalDrive{n}"))?;
    #[repr(C, align(8))] struct Folha([u8; 1024]);
    impl Default for Folha { fn default() -> Self { Self([0; 1024]) } }
    let folha = perguntar::<Folha>(&f, StorageDeviceProperty)?;
    let b = &folha.0;
    let d = unsafe { &*(b.as_ptr() as *const STORAGE_DEVICE_DESCRIPTOR) };
    let ler = |o: u32| if o == 0 || o as usize >= 1024 { String::new() } else { b[o as usize..].iter().take_while(|c| **c != 0).map(|c| *c as char).collect::<String>().trim().to_string() };
    let prato = perguntar::<DEVICE_SEEK_PENALTY_DESCRIPTOR>(&f, StorageDeviceSeekPenaltyProperty).is_some_and(|p| p.IncursSeekPenalty);
    let via = match d.BusType.0 { 17 => "NVMe", 11 => "SATA", 7 => "USB", 8 => "RAID", _ => "" };
    let mut g = [0u64; 32];
    let total = unsafe { DeviceIoControl(HANDLE(f.as_raw_handle()), IOCTL_DISK_GET_DRIVE_GEOMETRY_EX, None, 0, Some(g.as_mut_ptr() as _), 256, None, None) }.map_or(0, |_| unsafe { (*(g.as_ptr() as *const DISK_GEOMETRY_EX)).DiskSize as u64 });
    Some(Unidade { nome: volumes.iter().map(|v| v.letra.as_str()).collect::<Vec<_>>().join(" "), numero: n, modelo: format!("{} {}", ler(d.VendorIdOffset), ler(d.ProductIdOffset)).trim().to_string(), firmware: ler(d.ProductRevisionOffset), tipo: format!("{}{}{via}", if prato { "HD" } else { "SSD" }, if via.is_empty() { "" } else { ", " }), total, setor: perguntar::<STORAGE_ACCESS_ALIGNMENT_DESCRIPTOR>(&f, StorageAccessAlignmentProperty).map_or(0, |a| a.BytesPerPhysicalSector), trim: perguntar::<DEVICE_TRIM_DESCRIPTOR>(&f, StorageDeviceTrimProperty).is_some_and(|t| t.TrimEnabled), saude: None, volumes })
}
/// O driver de quem comanda o disco, pelo número. Perguntar a temperatura a drivers de fabricante já travou PC: só os três do próprio Windows recebem a pergunta.
fn de_confianca() -> Vec<u32> {
    unsafe {
        let mut n = 0u32;
        if CM_Get_Device_Interface_List_SizeW(&mut n, &GUID_DEVINTERFACE_DISK, PCWSTR::null(), CM_GET_DEVICE_INTERFACE_LIST_PRESENT) != CR_SUCCESS { return vec![] }
        let mut l = vec![0u16; n as usize + 2];
        if CM_Get_Device_Interface_ListW(&GUID_DEVINTERFACE_DISK, PCWSTR::null(), &mut l, CM_GET_DEVICE_INTERFACE_LIST_PRESENT) != CR_SUCCESS { return vec![] }
        l.split(|c| *c == 0).filter(|c| !c.is_empty()).filter_map(|c| {
            let caminho = HSTRING::from_wide(c);
            let (mut id, mut t, mut tipo) = ([0u16; 400], 800u32, DEVPROPTYPE::default());
            (CM_Get_Device_Interface_PropertyW(&caminho, &DEVPKEY_Device_InstanceId, &mut tipo, Some(id.as_mut_ptr() as _), &mut t, 0) == CR_SUCCESS).then_some(())?;
            let (mut no, mut pai, mut s, mut t) = (0u32, 0u32, [0u16; 100], 200u32);
            (CM_Locate_DevNodeW(&mut no, PCWSTR(id.as_ptr()), CM_LOCATE_DEVNODE_NORMAL) == CR_SUCCESS && CM_Get_Parent(&mut pai, no, 0) == CR_SUCCESS && CM_Get_DevNode_Registry_PropertyW(pai, CM_DRP_SERVICE, None, Some(s.as_mut_ptr() as _), &mut t, 0) == CR_SUCCESS).then_some(())?;
            let s = String::from_utf16_lossy(&s[..s.iter().position(|c| *c == 0)?]).to_lowercase();
            ["stornvme", "storahci", "atapi"].contains(&s.as_str()).then(|| abrir(&caminho.to_string()).and_then(|f| numero(&f)))?
        }).collect()
    }
}
/// Graus de cada disco que conta, pelo número.
pub fn graus() -> HashMap<u32, i16> {
    let confio = de_confianca();
    let direto = |n: u32| { let t = perguntar::<STORAGE_TEMPERATURE_DATA_DESCRIPTOR>(&abrir(&format!("\\\\.\\PhysicalDrive{n}"))?, StorageDeviceTemperatureProperty)?; let g = t.TemperatureInfo[0].Temperature; (t.InfoCount > 0 && (1..=110).contains(&g)).then_some(g) };
    // Alguns só contam na ficha de saúde.
    confio.iter().filter_map(|n| Some((*n, direto(*n).or_else(|| super::saude::de(*n, &confio)?.graus)?))).collect()
}

// ---------- rede ----------
unsafe fn endereco(s: &SOCKET_ADDRESS) -> Option<String> {
    if s.lpSockaddr.is_null() { return None }
    match (*s.lpSockaddr).sa_family { AF_INET => Some(std::net::Ipv4Addr::from((*(s.lpSockaddr as *const SOCKADDR_IN)).sin_addr.S_un.S_addr.to_ne_bytes()).to_string()), AF_INET6 => Some(std::net::Ipv6Addr::from((*(s.lpSockaddr as *const SOCKADDR_IN6)).sin6_addr.u.Byte).to_string()), _ => None }
}
/// A placa de verdade que mais trabalhou: é por ela que a internet passa.
pub fn principal() -> Option<(u64, String)> {
    unsafe {
        let mut t = std::ptr::null_mut();
        if GetIfTable2(&mut t) != ERROR_SUCCESS || t.is_null() { return None }
        let v = std::slice::from_raw_parts((*t).Table.as_ptr(), (*t).NumEntries as usize);
        let r = v.iter().filter(|l| l.InterfaceAndOperStatusFlags._bitfield & 1 == 1 && l.OperStatus.0 == 1).max_by_key(|l| l.InOctets + l.OutOctets).map(|l| (l.InterfaceLuid.Value, String::from_utf16_lossy(&l.Description[..l.Description.iter().position(|c| *c == 0).unwrap_or(0)])));
        FreeMibTable(t as _);
        r
    }
}
fn rede() -> Rede {
    let Some((luid, nome)) = principal() else { return Rede::default() };
    let mut r = Rede { nome, ..Default::default() };
    unsafe {
        let mut n = 32u32 << 10;
        for _ in 0..3 {
            let mut b = vec![0u64; n as usize / 8 + 1];
            match WIN32_ERROR(GetAdaptersAddresses(AF_UNSPEC.0 as u32, GAA_FLAG_INCLUDE_GATEWAYS | GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST, None, Some(b.as_mut_ptr() as _), &mut n)) { ERROR_BUFFER_OVERFLOW => continue, ERROR_SUCCESS => {} _ => break }
            let mut a = b.as_ptr() as *const IP_ADAPTER_ADDRESSES_LH;
            while !a.is_null() && (*a).Luid.Value != luid { a = (*a).Next }
            if a.is_null() { break }
            let a = &*a;
            r.conexao = a.FriendlyName.to_string().unwrap_or_default();
            (r.wifi, r.vel, r.mtu) = (a.IfType == 71, a.ReceiveLinkSpeed, a.Mtu);
            r.dhcp = a.Anonymous2.Flags & 4 != 0;
            r.mac = a.PhysicalAddress[..(a.PhysicalAddressLength as usize).min(8)].iter().map(|c| format!("{c:02X}")).collect::<Vec<_>>().join("-");
            let mut u = a.FirstUnicastAddress;
            while let Some(x) = u.as_ref() { if let Some(e) = endereco(&x.Address) { if e.contains(':') { r.ipv6.push(e) } else { r.mascara = std::net::Ipv4Addr::from(u32::MAX.checked_shl(32 - (x.OnLinkPrefixLength as u32).min(32)).unwrap_or(0)).to_string(); r.ipv4.push(e) } } u = x.Next }
            let mut d = a.FirstDnsServerAddress;
            while let Some(x) = d.as_ref() { if let Some(e) = endereco(&x.Address).filter(|e| !r.dns.contains(e)) { r.dns.push(e) } d = x.Next }
            let mut g = a.FirstGatewayAddress;
            while let Some(x) = g.as_ref() { r.roteador.extend(endereco(&x.Address)); g = x.Next }
            break;
        }
    }
    r
}
pub fn ler() -> Pecas {
    static P: OnceLock<Pecas> = OnceLock::new();
    let mut p = P.get_or_init(|| {
        let mut p = Pecas::default();
        processador(&mut p);
        unsafe { let n = GetSystemFirmwareTable(RSMB, 0, None); let mut b = vec![0u8; n as usize]; GetSystemFirmwareTable(RSMB, 0, Some(&mut b)); ficha(&mut p, &b) }
        p
    }).clone();
    let confio = de_confianca();
    p.discos = volumes().into_iter().filter_map(|(n, v)| disco(n, v)).map(|d| Unidade { saude: super::saude::de(d.numero, &confio), ..d }).collect();
    p.discos.sort_by(|a, b| a.nome.cmp(&b.nome));
    p.rede = rede();
    p
}
#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn le_as_pecas() { let p = ler(); println!("{p:#?}\n{:?} {:?}", de_confianca(), graus()); assert!(p.nucleos > 0 && p.logicos >= p.nucleos && p.discos.iter().any(|d| d.nome.contains("C:") && d.total > 0 && d.volumes[0].livre > 0)); }
    #[test] fn ficha_da_placa_mae() {
        let mut pente = vec![17u8, 0x28, 0, 0]; pente.resize(0x28, 0);
        (pente[0x0A], pente[0x0D], pente[0x10], pente[0x11], pente[0x12], pente[0x17], pente[0x1B]) = (64, 0x20, 1, 2, 0x1A, 3, 2);
        pente[0x20..0x22].copy_from_slice(&2667u16.to_le_bytes()); pente[0x26..0x28].copy_from_slice(&1200u16.to_le_bytes());
        let mut vazio = pente.clone(); vazio[0x0D] = 0;
        let b: Vec<u8> = [vec![0; 8], pente.clone(), b"DIMM 0\0P0 CHANNEL A\0Kingston\0\0".to_vec(), pente, b"DIMM 0\0P0 CHANNEL B\0Unknown\0\0".to_vec(), vazio, vec![0, 0], vec![127, 4, 0, 0, 0, 0]].concat();
        let mut p = Pecas::default(); ficha(&mut p, &b);
        assert_eq!((p.encaixes, p.pentes.len(), p.mts, p.memoria.as_str(), p.canais, p.barramento, p.banda), (3, 2, 2667, "DDR4", 2, 128, 42_672_000_000));
        let x = &p.pentes[0];
        assert_eq!((x.tamanho, x.marca.as_str(), x.canal.as_str(), x.fileiras, x.volts), (8 << 30, "Kingston", "A", 2, 1.2));
        assert!(p.pentes[1].marca.is_empty());
        for n in 0..b.len() { ficha(&mut Pecas::default(), &b[..n]) }
        assert_eq!((canal("DIMM_B2", ""), canal("DIMM 1", "BANK 0"), canal("ChannelA-DIMM0", "")), ("B".into(), String::new(), "A".into()));
    }
}
