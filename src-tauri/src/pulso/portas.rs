//! Quem está em cada porta. O Windows conta de todos, sem administrador.
use std::net::{Ipv4Addr, Ipv6Addr};
use serde::Serialize;
use windows::Win32::{NetworkManagement::IpHelper::*, Networking::WinSock::{AF_INET, AF_INET6}};

#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct Porta { pub tipo: &'static str, pub local: String, pub porta: u16, pub remoto: String, pub estado: &'static str, pub pid: u32 }

fn estado(e: u32) -> &'static str { match e { 2 => "esperando", 5 => "ligada", 3 | 4 => "ligando", 6..=12 => "fechando", _ => "fechada" } }
/// O número da porta vem com os bytes trocados.
fn porta(p: u32) -> u16 { u16::from_be(p as u16) }
fn tabela(mut pedir: impl FnMut(Option<*mut core::ffi::c_void>, &mut u32) -> u32) -> Vec<u64> {
    let mut n = 0u32;
    pedir(None, &mut n);
    for _ in 0..4 {
        n += 4096;
        let mut b = vec![0u64; n as usize / 8 + 1];
        if pedir(Some(b.as_mut_ptr() as _), &mut n) == 0 { return b }
    }
    vec![]
}
/// SAFETY: `T` tem de ser a linha da tabela pedida, que começa com a quantidade.
unsafe fn linhas<T: Copy>(b: &[u64], salto: usize) -> Vec<T> {
    if b.is_empty() { return vec![] }
    let p = b.as_ptr() as *const u8;
    let n = (*(p as *const u32) as usize).min((b.len() * 8 - salto) / size_of::<T>());
    (0..n).map(|i| std::ptr::read_unaligned(p.add(salto + i * size_of::<T>()) as *const T)).collect()
}
pub fn ler() -> Vec<Porta> {
    let v4 = |a: u32| Ipv4Addr::from(a.to_ne_bytes()).to_string();
    let v6 = |a: [u8; 16]| { let i = Ipv6Addr::from(a); i.to_ipv4_mapped().map_or_else(|| i.to_string(), |x| x.to_string()) };
    let longe = |ip: String, p: u16| if p == 0 { String::new() } else if ip.contains(':') { format!("[{ip}]:{p}") } else { format!("{ip}:{p}") };
    let mut v = vec![];
    unsafe {
        for l in linhas::<MIB_TCPROW_OWNER_PID>(&tabela(|b, n| GetExtendedTcpTable(b, n, false, AF_INET.0 as u32, TCP_TABLE_OWNER_PID_ALL, 0)), 4) { v.push(Porta { tipo: "TCP", local: v4(l.dwLocalAddr), porta: porta(l.dwLocalPort), remoto: longe(v4(l.dwRemoteAddr), if l.dwState == 2 { 0 } else { porta(l.dwRemotePort) }), estado: estado(l.dwState), pid: l.dwOwningPid }) }
        for l in linhas::<MIB_TCP6ROW_OWNER_PID>(&tabela(|b, n| GetExtendedTcpTable(b, n, false, AF_INET6.0 as u32, TCP_TABLE_OWNER_PID_ALL, 0)), 4) { v.push(Porta { tipo: "TCP", local: v6(l.ucLocalAddr), porta: porta(l.dwLocalPort), remoto: longe(v6(l.ucRemoteAddr), if l.dwState == 2 { 0 } else { porta(l.dwRemotePort) }), estado: estado(l.dwState), pid: l.dwOwningPid }) }
        for l in linhas::<MIB_UDPROW_OWNER_PID>(&tabela(|b, n| GetExtendedUdpTable(b, n, false, AF_INET.0 as u32, UDP_TABLE_OWNER_PID, 0)), 4) { v.push(Porta { tipo: "UDP", local: v4(l.dwLocalAddr), porta: porta(l.dwLocalPort), remoto: String::new(), estado: "esperando", pid: l.dwOwningPid }) }
        for l in linhas::<MIB_UDP6ROW_OWNER_PID>(&tabela(|b, n| GetExtendedUdpTable(b, n, false, AF_INET6.0 as u32, UDP_TABLE_OWNER_PID, 0)), 4) { v.push(Porta { tipo: "UDP", local: v6(l.ucLocalAddr), porta: porta(l.dwLocalPort), remoto: String::new(), estado: "esperando", pid: l.dwOwningPid }) }
    }
    v
}
#[cfg(test)]
mod testes {
    #[test] fn acha_a_porta_deste_teste() {
        let ouve = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let p = ouve.local_addr().unwrap().port();
        let c = std::net::TcpStream::connect(("127.0.0.1", p)).unwrap();
        let v = super::ler();
        let eu = std::process::id();
        assert!(v.iter().any(|x| x.porta == p && x.pid == eu && x.estado == "esperando" && x.local == "127.0.0.1" && x.remoto.is_empty()));
        assert!(v.iter().any(|x| x.porta == c.local_addr().unwrap().port() && x.estado == "ligada" && x.remoto == format!("127.0.0.1:{p}")));
        let u = std::net::UdpSocket::bind("[::1]:0").unwrap();
        assert!(super::ler().iter().any(|x| x.tipo == "UDP" && x.porta == u.local_addr().unwrap().port() && x.local == "::1"));
    }
}
