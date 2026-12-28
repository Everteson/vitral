import { createApp, type Component } from "vue";
import "@fontsource/jersey-10/latin-400.css";
import "@fontsource/vt323/latin-400.css";
// A base vem antes das telas: ela zera os botões, e as telas desenham por cima.
import "./temas/base.css";
import "./temas/vidro.css";
import "./temas/pixel.css";
import Acervo from "./acervo/Acervo.vue";
import Alternar from "./alternar/Alternar.vue";
import Agenda from "./agenda/Agenda.vue";
import Configuracoes from "./Configuracoes.vue";
import Ilha from "./Ilha.vue";
import Iniciar from "./iniciar/Iniciar.vue";
import Dash from "./dash/Dash.vue";
import Dock from "./dock/Dock.vue";
import Notas from "./notas/Notas.vue";
import Rapido from "./rapido/Rapido.vue";
import Topo from "./topo/Topo.vue";
import { iniciarConfig } from "./config";

await iniciarConfig();
const telas: Record<string, Component> = { "#acervo": Acervo, "#config": Configuracoes, "#agenda": Agenda, "#agenda-baixo": Agenda, "#avisos": Agenda, "#rapido": Rapido, "#rapido-baixo": Rapido, "#topo": Topo, "#dock": Dock, "#iniciar": Iniciar, "#alternar": Alternar, "#notas": Notas, "#dash": Dash };
// "#dock-2" em diante são os das outras telas.
createApp(telas[location.hash] ?? (location.hash.startsWith("#dock-") ? Dock : Ilha)).mount("#app");
