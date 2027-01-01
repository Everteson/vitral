import { createApp, type Component } from "vue";
import "@fontsource/jersey-10/latin-400.css";
import "@fontsource/vt323/latin-400.css";
// A base vem antes das telas: ela zera os botões, e as telas desenham por cima.
import "./temas/base.css";
import "./temas/vidro.css";
import "./temas/pixel.css";
import "./temas/camaleao.css";
import Acervo from "./acervo/Acervo.vue";
import Alternar from "./alternar/Alternar.vue";
import Agenda from "./agenda/Agenda.vue";
import Captura from "./captura/Captura.vue";
import Editor from "./captura/Editor.vue";
import Gravacao from "./captura/Gravacao.vue";
import Arrumar from "./encaixe/Arrumar.vue";
import Encaixe from "./encaixe/Encaixe.vue";
import Copiados from "./copiados/Copiados.vue";
import Configuracoes from "./Configuracoes.vue";
import Ilha from "./Ilha.vue";
import Energia from "./energia/Energia.vue";
import Iniciar from "./iniciar/Iniciar.vue";
import Area from "./area/Area.vue";
import Dash from "./dash/Dash.vue";
import Dock from "./dock/Dock.vue";
import MenuBandeja from "./bandeja/Menu.vue";
import Mixer from "./mixer/Mixer.vue";
import Notas from "./notas/Notas.vue";
import Contador from "./palco/Contador.vue";
import Palco from "./palco/Palco.vue";
import Pulso from "./pulso/Pulso.vue";
import Rapido from "./rapido/Rapido.vue";
import Topo from "./topo/Topo.vue";
import Widgets from "./widgets/Widgets.vue";
import { iniciarConfig } from "./config";

await iniciarConfig();
const telas: Record<string, Component> = { "#area": Area, "#palco": Palco, "#contador": Contador, "#energia": Energia, "#energia-baixo": Energia, "#acervo": Acervo, "#pulso": Pulso, "#config": Configuracoes, "#menu": MenuBandeja, "#agenda": Agenda, "#agenda-baixo": Agenda, "#avisos": Agenda, "#rapido": Rapido, "#rapido-baixo": Rapido, "#topo": Topo, "#dock": Dock, "#iniciar": Iniciar, "#copiados": Copiados, "#captura": Captura, "#gravacao": Gravacao, "#mixer": Mixer, "#mixer-baixo": Mixer, "#encaixe": Encaixe, "#arrumar": Arrumar, "#editor": Editor, "#alternar": Alternar, "#notas": Notas, "#dash": Dash };
// "#dock-2" em diante são os das outras telas.
createApp(telas[location.hash] ?? (location.hash.startsWith("#dock-") ? Dock : location.hash.startsWith("#widgets") ? Widgets : Ilha)).mount("#app");
