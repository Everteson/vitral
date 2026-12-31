//! O motor de cenas do Mural.
//! Lê o pacote que a pessoa baixou e usa os shaders da instalação do Wallpaper Engine dela. Nada disso vem com o Vitral.
#![allow(unsafe_op_in_unsafe_fn, clippy::missing_safety_doc)]
pub mod boneco;
pub mod cena;
pub mod facho;
pub mod filme;
#[cfg(feature = "medir")]
pub mod medir;
pub mod mundo;
pub mod pacote;
pub mod particulas;
pub mod retalho;
pub mod roteiro;
pub mod shader;
pub mod texto;
pub mod textura;
pub mod valor;
