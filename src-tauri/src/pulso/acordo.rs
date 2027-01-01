//! O que o Vitral pode pedir ao serviço de administrador. É só isto: o que não está aqui, ele não faz.
use serde::{Deserialize, Serialize};

/// Muda quando um pedido muda. Diferente do que está instalado, a tela oferece atualizar.
pub const VERSAO: u32 = 4;
/// A primeira que conta quadros.
#[allow(dead_code)] pub const CONTA_QUADROS: u32 = 4;
/// O mais antigo que ainda entende todos os pedidos de hoje: até a pessoa aprovar a troca, ele continua servindo.
#[allow(dead_code)] pub const SERVE: u32 = 2;
pub const CANO: &str = r"\\.\pipe\vitral-pulso";
pub const NOME: &str = "VitralPulso";
/// Abrir no lugar do Gerenciador do Windows: um pede, o outro responde que a janela apareceu.
pub const ABRIR_PULSO: windows::core::PCWSTR = windows::core::w!("Local\\VitralPulsoAbrir");
pub const PULSO_ABRIU: windows::core::PCWSTR = windows::core::w!("Local\\VitralPulsoAbriu");
pub const GERENTE: &str = "--gerente";

#[derive(Serialize, Deserialize, Debug, PartialEq)]
#[serde(tag = "o", rename_all = "camelCase", deny_unknown_fields)]
pub enum Pedido {
    Ola,
    Medir,
    /// Só a temperatura e a energia, para o histórico: sem contar rede nem disco, quase não custa.
    Sensores,
    /// Quantos quadros por segundo um programa entrega.
    Quadros { pid: u32 },
    /// Quem tem abertos estes arquivos. Responde números de processo, e nunca o que há dentro.
    Preso { caminhos: Vec<String> },
    Encerrar { alvos: Vec<(u32, i64)>, filhos: bool },
    Suspender { pid: u32, criado: i64, sim: bool },
    Prioridade { pid: u32, criado: i64, qual: String },
    Eficiencia { pid: u32, criado: i64, sim: bool },
}
/// Bytes desde que o serviço abriu.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq)]
pub struct Trafego { pub le: u64, pub grava: u64, pub desce: u64, pub sobe: u64 }
#[derive(Serialize, Deserialize, Default, Debug)]
pub struct Medida { pub trafego: Vec<(u32, Trafego)>, pub graus: Option<f32>, pub watts: Option<f32>, /** Por que não veio temperatura. */ pub falta: String, /** Graus de cada núcleo. Nos Ryzen, de cada bloco de núcleos. */ #[serde(default)] pub nucleos: Vec<f32>, #[serde(default)] pub blocos: bool }
#[derive(Serialize, Deserialize, Debug)]
pub enum Volta { Versao(u32), Medida(Medida), Quadros(Option<f32>), /** Um por caminho. Nulo quando não deu para olhar. */ Presos(Vec<Option<Vec<u32>>>), Fim(super::mexer::Fim), Feito, Erro(String) }

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn so_o_que_esta_na_lista() {
        let l = |t: &str| serde_json::from_str::<Pedido>(t);
        assert_eq!(l(r#"{"o":"suspender","pid":4,"criado":9,"sim":true}"#).unwrap(), Pedido::Suspender { pid: 4, criado: 9, sim: true });
        for ruim in [r#"{"o":"abrir","programa":"cmd.exe"}"#, r#"{"o":"suspender","pid":4,"criado":9,"sim":true,"extra":1}"#, r#"{"o":"encerrar","alvos":[[1,2]]}"#, r#"{"o":"suspender","pid":-1,"criado":9,"sim":true}"#, "", "[]"] { assert!(l(ruim).is_err(), "{ruim}") }
    }
}
