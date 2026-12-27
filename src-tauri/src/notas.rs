//! Notas da agenda, em JSON ao lado das preferências. Ficam só neste PC.
use std::{fs, io, path::{Path, PathBuf}, sync::Mutex};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Nota {
    pub id: u64,
    /// AAAA-MM-DD
    pub dia: String,
    /// HH:MM, ou vazio para o dia todo.
    pub hora: String,
    pub texto: String,
}

pub struct Notas { caminho: PathBuf, lista: Mutex<Vec<Nota>> }

impl Notas {
    pub fn abrir(caminho: PathBuf) -> Self {
        let lista = match fs::read(&caminho) {
            Ok(b) => serde_json::from_slice(&b).unwrap_or_else(|_| {
                // São textos da pessoa: um arquivo que não abre é guardado, nunca sobrescrito.
                let _ = fs::rename(&caminho, caminho.with_extension("estragado.json"));
                vec![]
            }),
            Err(_) => vec![],
        };
        Self { caminho, lista: Mutex::new(lista) }
    }
    pub fn ler(&self) -> Vec<Nota> { self.lista.lock().unwrap().clone() }

    pub fn criar(&self, dia: String, hora: String, texto: String) -> io::Result<Vec<Nota>> {
        self.alterar(|l| {
            let id = l.iter().map(|n| n.id).max().unwrap_or(0) + 1;
            l.push(Nota { id, dia, hora, texto });
            l.sort_by(|a, b| (&a.dia, &a.hora, a.id).cmp(&(&b.dia, &b.hora, b.id)));
        })
    }
    pub fn apagar(&self, id: u64) -> io::Result<Vec<Nota>> { self.alterar(|l| l.retain(|n| n.id != id)) }

    fn alterar(&self, f: impl FnOnce(&mut Vec<Nota>)) -> io::Result<Vec<Nota>> {
        let mut l = self.lista.lock().unwrap();
        let mut nova = l.clone();
        f(&mut nova);
        gravar(&self.caminho, &nova)?;
        *l = nova.clone();
        Ok(nova)
    }
}

/// Grava ao lado e troca, para uma queda de luz não deixar o arquivo pela metade.
pub fn gravar(caminho: &Path, dados: &impl Serialize) -> io::Result<()> {
    if let Some(p) = caminho.parent() { fs::create_dir_all(p)? }
    let ao_lado = caminho.with_extension("novo");
    fs::write(&ao_lado, serde_json::to_vec_pretty(dados)?)?;
    fs::rename(ao_lado, caminho)
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn cria_em_ordem_apaga_e_nao_perde_arquivo_estragado() {
        let pasta = std::env::temp_dir().join(format!("vitral-notas-{}", std::process::id()));
        let p = pasta.join("notas.json");
        let n = Notas::abrir(p.clone());
        n.criar("2026-12-28".into(), "".into(), "b".into()).unwrap();
        n.criar("2026-12-27".into(), "14:00".into(), "a2".into()).unwrap();
        n.criar("2026-12-27".into(), "09:00".into(), "a1".into()).unwrap();
        assert_eq!(Notas::abrir(p.clone()).ler().iter().map(|n| n.texto.as_str()).collect::<Vec<_>>(), ["a1", "a2", "b"]);
        let id = n.ler()[0].id;
        assert_eq!(n.apagar(id).unwrap().len(), 2);
        fs::write(&p, "[quebrado").unwrap();
        assert!(Notas::abrir(p.clone()).ler().is_empty());
        assert_eq!(fs::read_to_string(pasta.join("notas.estragado.json")).unwrap(), "[quebrado");
        fs::remove_dir_all(pasta).unwrap();
    }
}
