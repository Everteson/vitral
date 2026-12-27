//! Onde o PC está, pelo serviço de localização do Windows.
use serde::Serialize;
use windows::{core::HSTRING, Devices::Geolocation::*, Foundation::{TimeSpan, Uri}, Web::Http::HttpClient};

#[derive(Serialize, Debug)]
pub struct Local { pub lat: f64, pub lon: f64, pub cidade: Option<String> }

pub fn do_windows() -> Result<Local, String> {
    let erro = |e: windows::core::Error| e.message();
    if Geolocator::RequestAccessAsync().and_then(|a| a.join()).map_err(erro)? != GeolocationAccessStatus::Allowed {
        return Err("A localização está desligada no Windows.".into());
    }
    let s = |n: i64| TimeSpan { Duration: n * 10_000_000 };
    // Serve uma posição de até 1 hora atrás; sem ela, espera no máximo 12 s.
    let p = Geolocator::new().and_then(|g| g.GetGeopositionAsyncWithAgeAndTimeout(s(3600), s(12))).and_then(|a| a.join()).map_err(erro)?;
    let c = p.Coordinate().and_then(|c| c.Point()).and_then(|p| p.Position()).map_err(erro)?;
    let cidade = p.CivicAddress().and_then(|e| e.City()).ok().map(|c| c.to_string()).filter(|c| !c.trim().is_empty());
    Ok(Local { lat: arredondar(c.Latitude), lon: arredondar(c.Longitude), cidade })
}

/// O Windows entrega só a coordenada. O nome vem do OpenStreetMap, que pede para o app se identificar.
pub fn nome(lat: f64, lon: f64) -> Result<Option<String>, String> {
    let (lat, lon) = (arredondar(lat), arredondar(lon));
    let url = format!("https://nominatim.openstreetmap.org/reverse?lat={lat}&lon={lon}&format=jsonv2&zoom=10&accept-language=pt-BR");
    let ler = || -> windows::core::Result<HSTRING> {
        let c = HttpClient::new()?;
        c.DefaultRequestHeaders()?.UserAgent()?.ParseAdd(&concat!("Vitral/", env!("CARGO_PKG_VERSION")).into())?;
        c.GetStringAsync(&Uri::CreateUri(&url.into())?)?.join()
    };
    Ok(cidade_do_endereco(&ler().map_err(|e| e.message())?.to_string()))
}

fn cidade_do_endereco(json: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let e = &v["address"];
    let estado = e["ISO3166-2-lvl4"].as_str().and_then(|s| s.split('-').nth(1));
    // O Distrito Federal não tem município: viria "Plano Piloto".
    if estado == Some("DF") && e["country_code"] == "br" { return Some("Brasília, DF".into()) }
    let cidade = ["municipality", "city", "town", "village"].iter().find_map(|k| e[k].as_str())?;
    Some(estado.map_or(cidade.into(), |uf| format!("{cidade}, {uf}")))
}

/// Duas casas dão cerca de 1 km: basta para o clima e não entrega o endereço da pessoa.
fn arredondar(v: f64) -> f64 { (v * 100.0).round() / 100.0 }

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn le_o_nome_da_cidade() {
        let e = |a: &str| cidade_do_endereco(&format!(r#"{{"address":{a}}}"#));
        assert_eq!(e(r#"{"town":"Florianópolis","ISO3166-2-lvl4":"BR-SC","country_code":"br"}"#).unwrap(), "Florianópolis, SC");
        assert_eq!(e(r#"{"city":"Plano Piloto","ISO3166-2-lvl4":"BR-DF","country_code":"br"}"#).unwrap(), "Brasília, DF");
        assert_eq!(e(r#"{"state":"x"}"#), None);
        assert_eq!(cidade_do_endereco("<html>"), None);
    }
    #[test]
    fn nao_entrega_o_endereco() { assert_eq!((arredondar(-12.345678), arredondar(98.765432)), (-12.35, 98.77)) }
}
