import "@fontsource/archivo-black";
import "@fontsource/dm-sans/400.css";
import "@fontsource/dm-sans/700.css";
import "./estilos.css";

import type { EntradaTop, EstadoDia, ResultadoTiro, Stats } from "./contrato";
import { TiroSinResultado, cuentaExiste, lanzar, pedirFondos, ponerNombre, verEstado, verJugador, verNombres, verTop, type PasoEnvio } from "./api";
import { CONFIG } from "./config";
import {
  CARAS,
  escaparHTML,
  nombreVisible,
  validarNombre,
  enPeligro,
  avisoDiaIncompleto,
  INTENTOS_POR_DIA,
  carasPermitidas,
  corta,
  cuentaRegresiva,
  describirFallo,
  faseDe,
  listaBloqueo,
  ofertasDe,
  pistaCadena,
  proximaMedianoche,
  selloDe,
  selloTrasRiesgo,
  type Eleccion,
} from "./logica";
import { conectar, direccionSilenciosa, enRedCorrecta, hayFreighter } from "./wallet";
import { efectos } from "./efectos";

// ---------- Estado de la app ----------

type Pantalla = "cargando" | "sin-freighter" | "sin-wallet" | "red" | "sin-fondos" | "juego";

const app = {
  pantalla: "cargando" as Pantalla,
  direccion: null as string | null,
  estado: null as EstadoDia | null,
  stats: null as Stats | null,
  top: [] as EntradaTop[],
  eleccion: null as Eleccion,
  tirando: false,
  paso: null as PasoEnvio | null,
  aviso: null as { tono: "error" | "info"; texto: string } | null,
  ultimo: null as ResultadoTiro | null,
  /** Puntaje que se ve en pantalla (sube con animación). */
  puntajeVisible: 0,
  /** Nombres visibles (dirección → nombre) del top y del jugador. */
  nombres: {} as Record<string, string>,
  editandoNombre: false,
  guardandoNombre: null as PasoEnvio | "inicio" | null,
  avisoNombre: null as string | null,
};

const $ = <T extends HTMLElement = HTMLElement>(sel: string) => document.querySelector(sel) as T;

// ---------- Esqueleto ----------

document.querySelector("#app")!.innerHTML = `
  <header class="barra">
    <div class="marca">
      <span class="marca-dado" aria-hidden="true"></span>
      <div>
        <h1>El Dado Tico</h1>
        <p class="sub">Pura Vida Arcade · Stellar Testnet</p>
      </div>
    </div>
    <div class="barra-der">
      <button id="sonido" class="chip" type="button" aria-pressed="true" title="Sonido">🔊</button>
      <div id="cuenta" class="chip cuenta" hidden></div>
    </div>
  </header>

  <main class="tablero">
    <section class="mesa" aria-label="Mesa de juego">
      <div class="rueda-wrap">
        <div class="rueda" aria-hidden="true"><div class="rueda-centro"></div></div>
        <div id="dado" class="dado" role="img" aria-label="Dado"></div>
        <div id="sello" class="sello" hidden></div>
      </div>
      <p id="estado-texto" class="estado-texto" aria-live="polite"></p>
      <div id="panel" class="panel"></div>
    </section>

    <aside class="lado">
      <section id="marcador" class="tarjeta marcador" hidden></section>
      <section id="nombre" class="tarjeta nombre" hidden></section>
      <section class="tarjeta top">
        <h2>Top 10</h2>
        <ol id="top" class="top-lista"></ol>
      </section>
      <details class="tarjeta reglas">
        <summary>Reglas del dado</summary>
        <ul>
          <li><b>5 tiros por día</b> (medianoche de Costa Rica). Tu puntaje del día suma a tu racha si juegas días seguidos.</li>
          <li><b>Par de pares:</b> dos pares seguidos multiplican y suman. <b>Par de impares:</b> multiplican y restan.</li>
          <li><b>Sale 1:</b> tus puntos del día quedan <b>en riesgo</b>. Si el siguiente es <b>6</b>, los salvas y ganas ¡jackpot de +50! Si no, se pierden.</li>
          <li><b>Escalerita</b> (n, n+1, n+2): sumas el producto de los tres.</li>
          <li><b>Tres 6 seguidos:</b> pierdes el día y la racha.</li>
          <li><b>Usa tus 5 tiros:</b> el día cuenta para tu racha y el top al cerrarse. Si lo dejas a medias, se cierra cuando vuelvas a jugar otro día.</li>
          <li>Del tiro 2 al 4 puedes <b>bloquear</b> caras con una de las ofertas: A, B o el par.</li>
        </ul>
      </details>
    </aside>
  </main>

  <footer class="pie">
    Contrato <a id="enlace-contrato" target="_blank" rel="noopener"></a> · El azar sale de <code>env.prng()</code> en Testnet: es un juego, no apuestas.
  </footer>
`;

const enlace = $<HTMLAnchorElement>("#enlace-contrato");
enlace.href = `${CONFIG.explorador}/contract/${CONFIG.contractId}`;
enlace.textContent = corta(CONFIG.contractId);

efectos.pintarCara($("#dado"), 6);

$("#sonido").addEventListener("click", (e) => {
  const boton = e.currentTarget as HTMLButtonElement;
  const activo = efectos.alternarSonido();
  boton.textContent = activo ? "🔊" : "🔇";
  boton.setAttribute("aria-pressed", String(activo));
});

// ---------- Render ----------

function render(): void {
  renderNombre();
  document.body.classList.toggle("peligro", app.pantalla === "juego" && enPeligro(app.estado));
  renderCuenta();
  renderPanel();
  renderMarcador();
  renderTop();
}

function renderCuenta(): void {
  const el = $("#cuenta");
  el.hidden = !app.direccion;
  if (app.direccion) {
    el.textContent = nombreVisible(app.direccion, app.nombres);
    el.title = app.direccion;
  }
}

function texto(t: string): void {
  $("#estado-texto").textContent = t;
}

function avisoHTML(): string {
  if (!app.aviso) return "";
  return `<p class="aviso aviso-${app.aviso.tono}" role="alert">${app.aviso.texto}</p>`;
}

function renderPanel(): void {
  const panel = $("#panel");
  switch (app.pantalla) {
    case "cargando":
      texto("Afinando la carreta…");
      panel.innerHTML = "";
      return;

    case "sin-freighter":
      texto("Tira el dado, encadena combos y sube al top 10 de hoy.");
      panel.innerHTML = `
        ${introHTML()}
        <a class="boton boton-grande" href="https://freighter.app" target="_blank" rel="noopener">Instalar Varial (Freighter)</a>
        <p class="nota">Necesitas la extensión Varial, el nuevo nombre de Freighter. Instálala, crea tu cuenta y recarga esta página.</p>`;
      return;

    case "sin-wallet":
      texto("Tira el dado, encadena combos y sube al top 10 de hoy.");
      panel.innerHTML = `
        ${introHTML()}
        ${avisoHTML()}
        <button id="conectar" class="boton boton-grande" type="button">Conectar wallet</button>`;
      $("#conectar").addEventListener("click", alConectar);
      return;

    case "red":
      texto("Tu wallet está en otra red.");
      panel.innerHTML = `
        <div class="caja">
          <p><b>El Dado Tico vive en Testnet.</b></p>
          <ol class="pasos">
            <li>Abre la extensión <b>Varial</b> (antes Freighter).</li>
            <li>Toca el nombre de tu cuenta arriba (<b>Account 1 ⌄</b>).</li>
            <li>Toca el engranaje ⚙️ → <b>Network</b>.</li>
            <li>En <b>Current Network</b> elige <b>Testnet</b>.</li>
          </ol>
          <p>Luego toca “Ya cambié”.</p>
        </div>
        <button id="reintentar" class="boton" type="button">Ya cambié</button>`;
      $("#reintentar").addEventListener("click", () => void arrancar());
      return;

    case "sin-fondos":
      texto("Tu cuenta todavía no existe en Testnet.");
      panel.innerHTML = `
        <div class="caja"><p>Para firmar tiros necesitas XLM de prueba (no valen nada, son gratis).</p></div>
        ${avisoHTML()}
        <button id="fondos" class="boton boton-grande" type="button">Pedir fondos de prueba</button>`;
      $("#fondos").addEventListener("click", alPedirFondos);
      return;

    case "juego":
      renderJuego(panel);
      return;
  }
}

function introHTML(): string {
  return `
    <ul class="intro">
      <li><span>🎲</span> 5 tiros al día, el puntaje se acumula en racha.</li>
      <li><span>✨</span> Pares, escaleritas y jackpot multiplican.</li>
      <li><span>💀</span> Un 1 pone tus puntos en riesgo: solo un 6 los salva. Tres 6 te tumban el día.</li>
    </ul>`;
}

function renderJuego(panel: HTMLElement): void {
  const fase = faseDe(app.estado);
  const ofertas = ofertasDe(app.estado);
  const intento = (app.estado?.intentos ?? 0) + 1;

  if (app.tirando) {
    const pasos: Record<PasoEnvio, string> = {
      firma: "Firma en tu wallet ✍️",
      enviando: "Enviando a Testnet…",
      confirmando: "Confirmando en el ledger…",
    };
    texto(app.paso ? pasos[app.paso] : "Preparando el tiro…");
  } else if (fase === "terminado") {
    texto("Día terminado");
  } else if (fase === "nuevo") {
    texto("Día nuevo. ¡Primer tiro!");
  } else if (fase === "ultimo") {
    texto("Último tiro del día");
  } else {
    texto(`Tiro ${intento} de ${INTENTOS_POR_DIA}`);
  }

  if (fase === "terminado") {
    panel.innerHTML = `${avisoHTML()}${finDiaHTML()}`;
    return;
  }

  const bloqueadas = listaBloqueo(app.eleccion);
  const permitidas = carasPermitidas(bloqueadas);
  const deshabilitado = app.tirando ? "disabled" : "";

  let ofertasHTML = "";
  if (ofertas && fase === "medio") {
    const [p, q] = ofertas.par;
    const marcada = (o: string, caras: number[]) =>
      app.eleccion?.oferta === o && app.eleccion.caras.join() === caras.join() ? "activa" : "";
    ofertasHTML = `
      <div class="ofertas" role="group" aria-label="Ofertas de bloqueo">
        <p class="ofertas-titulo">Bloquea caras para este tiro <span>(opcional, una oferta)</span></p>
        <div class="ofertas-fila">
          <button class="oferta ${marcada("A", [ofertas.a])}" data-o="A" data-c="${ofertas.a}" ${deshabilitado}>
            <span class="oferta-letra">A</span>${caraMini(ofertas.a)}
          </button>
          <button class="oferta ${marcada("B", [ofertas.b])}" data-o="B" data-c="${ofertas.b}" ${deshabilitado}>
            <span class="oferta-letra">B</span>${caraMini(ofertas.b)}
          </button>
          <div class="oferta oferta-par">
            <span class="oferta-letra">C</span>
            <button class="mini ${marcada("C", [p])}" data-o="C" data-c="${p}" ${deshabilitado} title="Bloquear ${p}">${caraMini(p)}</button>
            <button class="mini ${marcada("C", [q])}" data-o="C" data-c="${q}" ${deshabilitado} title="Bloquear ${q}">${caraMini(q)}</button>
            <button class="mini ambos ${marcada("C", [p, q])}" data-o="C" data-c="${p},${q}" ${deshabilitado}>los dos</button>
          </div>
        </div>
      </div>`;
  }

  const filaCaras = CARAS.map(
    (c) => `<span class="cara-fila ${permitidas.includes(c) ? "" : "tachada"}" aria-label="${c}${permitidas.includes(c) ? "" : " bloqueada"}">${caraMini(c)}</span>`,
  ).join("");

  const textoBoton =
    fase === "nuevo" ? "Lanzar el dado" : app.eleccion ? `Lanzar bloqueando ${bloqueadas.join(" y ")}` : ofertas && fase === "medio" ? "Lanzar sin bloquear" : "Lanzar el dado";

  panel.innerHTML = `
    ${avisoHTML()}
    ${ofertasHTML}
    <div class="pueden-salir"><span>Pueden salir</span><div class="fila">${filaCaras}</div></div>
    <button id="lanzar" class="boton boton-grande boton-lanzar" type="button" ${deshabilitado}>
      ${app.tirando ? "Rodando…" : textoBoton}
    </button>
    ${app.eleccion && !app.tirando ? `<button id="quitar" class="enlace" type="button">Quitar bloqueo</button>` : ""}`;

  panel.querySelectorAll<HTMLButtonElement>("[data-o]").forEach((b) =>
    b.addEventListener("click", () => {
      const caras = b.dataset.c!.split(",").map(Number);
      const oferta = b.dataset.o as "A" | "B" | "C";
      const misma = app.eleccion?.oferta === oferta && app.eleccion.caras.join() === caras.join();
      app.eleccion = misma ? null : { oferta, caras };
      efectos.sonar("clic");
      render();
    }),
  );
  $("#lanzar")?.addEventListener("click", alLanzar);
  $("#quitar")?.addEventListener("click", () => {
    app.eleccion = null;
    render();
  });
}

function finDiaHTML(): string {
  const puntaje = Number(app.estado?.puntaje_dia ?? 0);
  const puesto = app.direccion ? app.top.findIndex((e) => e.jugador === app.direccion) : -1;
  const objetivo = proximaMedianoche(Date.now());
  const tresSeises = app.estado?.cerrado && (app.estado?.intentos ?? 0) < INTENTOS_POR_DIA;
  return `
    <div class="fin-dia">
      <p class="fin-etiqueta">${tresSeises ? "Te tumbaron los tres 6" : "Puntaje de hoy"}</p>
      <p class="fin-puntaje">${puntaje}</p>
      <p class="fin-puesto">${puesto >= 0 ? `Vas <b>#${puesto + 1}</b> en el top 10` : "Todavía no estás en el top 10"}</p>
      <p class="fin-reloj">Nuevo día en <b id="reloj" data-objetivo="${objetivo}">${cuentaRegresiva(Date.now(), objetivo)}</b></p>
      <p class="nota">Medianoche de Costa Rica (UTC−6).</p>
    </div>`;
}

function renderMarcador(): void {
  const el = $("#marcador");
  el.hidden = app.pantalla !== "juego";
  if (el.hidden) return;
  const e = app.estado;
  const intentos = e?.intentos ?? 0;
  const puntos = Array.from({ length: INTENTOS_POR_DIA }, (_, i) => `<span class="punto ${i < intentos ? "usado" : ""}"></span>`).join("");
  const cadena = e?.cadena.tag === "Pendiente" ? e.cadena.values[0] : null;
  const pistas: string[] = [];
  if (cadena) pistas.push(`${pistaCadena(cadena.par)} (abrió con ${cadena.valor})`);
  if (e?.zona_peligro) {
    const enRiesgo = Number(e.puntaje_dia);
    pistas.push(enRiesgo > 0 ? `¡${enRiesgo} puntos en riesgo! Un 6 los salva y suma +50` : "¡Zona jackpot! Un 6 ahora da +50");
  }
  if ((e?.seises_seguidos ?? 0) === 2) pistas.push("Cuidado: dos 6 seguidos");
  const incompleto = avisoDiaIncompleto(e);
  if (incompleto) pistas.push(incompleto);
  el.innerHTML = `
    <div class="marcador-fila">
      <div>
        <p class="etiqueta">Hoy</p>
        <p id="puntaje" class="puntaje">${app.puntajeVisible}</p>
      </div>
      <div class="intentos" aria-label="${intentos} de ${INTENTOS_POR_DIA} tiros">${puntos}</div>
    </div>
    <div class="marcador-stats">
      <div><p class="etiqueta">Racha</p><p class="cifra">${Number(app.stats?.acumulado ?? 0)}</p></div>
      <div><p class="etiqueta">Mejor</p><p class="cifra">${Number(app.stats?.mejor ?? 0)}</p></div>
    </div>
    ${pistas.map((p) => `<p class="pista">${p}</p>`).join("")}`;
}

function renderTop(): void {
  const el = $("#top");
  if (app.top.length === 0) {
    el.innerHTML = `<li class="vacio">Nadie en el top todavía. ¡El primero eres tú!</li>`;
    return;
  }
  el.innerHTML = app.top
    .map((e, i) => {
      const yo = e.jugador === app.direccion;
      return `<li class="${yo ? "yo" : ""}">
        <span class="pos">${i + 1}</span>
        <span class="quien ${app.nombres[e.jugador] ? "con-nombre" : ""}" title="${e.jugador}">${escaparHTML(nombreVisible(e.jugador, app.nombres))}${yo ? " (tú)" : ""}</span>
        <span class="pts">${Number(e.mejor)}</span>
      </li>`;
    })
    .join("");
}

function caraMini(v: number): string {
  return `<span class="cara-mini" data-v="${v}">${pips(v)}</span>`;
}

function pips(v: number): string {
  return efectos.pipsHTML(v);
}

// ---------- Datos ----------

async function refrescarJugador(): Promise<void> {
  if (!app.direccion) return;
  const [estado, stats] = await Promise.all([verEstado(app.direccion), verJugador(app.direccion)]);
  app.estado = estado;
  app.stats = stats;
  if (!app.tirando) app.puntajeVisible = Number(estado.puntaje_dia);
}

async function refrescarTop(): Promise<void> {
  try {
    app.top = await verTop();
    renderTop();
    void refrescarNombres();
    if (app.pantalla === "juego" && faseDe(app.estado) === "terminado" && !app.tirando) renderPanel();
  } catch {
    /* El top se reintenta en el siguiente ciclo. */
  }
}

/** Nombres del top y del jugador conectado (una sola simulación, máx. 10). */
async function refrescarNombres(): Promise<void> {
  const direcciones = app.top.map((e) => e.jugador);
  if (app.direccion && !direcciones.includes(app.direccion)) {
    direcciones.splice(Math.min(direcciones.length, 9), 1, app.direccion);
  }
  try {
    app.nombres = await verNombres(direcciones);
    renderTop();
    renderCuenta();
    renderNombre();
  } catch {
    /* Sin nombres se muestran las direcciones. */
  }
}

// ---------- Nombre del jugador ----------

function renderNombre(): void {
  const el = $("#nombre");
  el.hidden = app.pantalla !== "juego" || !app.direccion;
  if (el.hidden || !app.direccion) return;
  // No repintar mientras se escribe: se perdería el foco.
  if (app.editandoNombre && !app.guardandoNombre && el.querySelector("input")) return;
  const actual = app.nombres[app.direccion] ?? "";
  if (app.editandoNombre) {
    const pasos: Record<string, string> = {
      inicio: "Preparando…",
      firma: "Firma en tu wallet ✍️",
      enviando: "Enviando…",
      confirmando: "Confirmando…",
    };
    const ocupado = app.guardandoNombre !== null;
    el.innerHTML = `
      <form id="form-nombre" class="form-nombre">
        <label for="input-nombre">Tu nombre en el top</label>
        <div class="fila-nombre">
          <input id="input-nombre" maxlength="24" autocomplete="nickname" value="${escaparHTML(actual)}" placeholder="Ej.: Tico Suertudo" ${ocupado ? "disabled" : ""} />
          <button class="boton" type="submit" ${ocupado ? "disabled" : ""}>${ocupado ? pasos[app.guardandoNombre ?? "inicio"] : "Guardar"}</button>
        </div>
        ${app.avisoNombre ? `<p class="aviso aviso-error">${escaparHTML(app.avisoNombre)}</p>` : ""}
        ${ocupado ? "" : `<button id="cancelar-nombre" class="enlace" type="button">Cancelar</button>`}
      </form>`;
    const input = $<HTMLInputElement>("#input-nombre");
    if (!ocupado) input.focus();
    $("#form-nombre").addEventListener("submit", (ev) => {
      ev.preventDefault();
      void alGuardarNombre(input.value.trim());
    });
    $("#cancelar-nombre")?.addEventListener("click", () => {
      app.editandoNombre = false;
      app.avisoNombre = null;
      renderNombre();
    });
    return;
  }
  el.innerHTML = actual
    ? `<p class="nombre-actual"><span>Juegas como</span> <b>${escaparHTML(actual)}</b></p><button id="editar-nombre" class="enlace" type="button">Cambiar nombre</button>`
    : `<p class="nombre-actual">Ponte un nombre para que se vea en el top.</p><button id="editar-nombre" class="boton" type="button">Poner nombre</button>`;
  $("#editar-nombre").addEventListener("click", () => {
    app.editandoNombre = true;
    renderNombre();
  });
}

async function alGuardarNombre(nombre: string): Promise<void> {
  if (!app.direccion) return;
  const error = validarNombre(nombre);
  if (error) {
    app.avisoNombre = error;
    // Forzar repintado del formulario con el aviso.
    $("#nombre").innerHTML = "";
    renderNombre();
    return;
  }
  app.avisoNombre = null;
  app.guardandoNombre = "inicio";
  renderNombre();
  try {
    await ponerNombre(app.direccion, nombre, (paso) => {
      app.guardandoNombre = paso;
      renderNombre();
    });
    app.nombres = { ...app.nombres, [app.direccion]: nombre };
    app.editandoNombre = false;
    efectos.sonar("combo");
  } catch (e) {
    const fallo = describirFallo(String((e as Error)?.message ?? e));
    app.avisoNombre = fallo.tipo === "rechazada" ? "Cancelaste la firma: el nombre no cambió." : fallo.mensaje;
  }
  app.guardandoNombre = null;
  $("#nombre").innerHTML = "";
  renderNombre();
  renderCuenta();
  renderTop();
}

// ---------- Flujo ----------

async function arrancar(): Promise<void> {
  app.aviso = null;
  void refrescarTop();
  if (!(await hayFreighter())) {
    app.pantalla = "sin-freighter";
    return render();
  }
  app.direccion = await direccionSilenciosa();
  if (!app.direccion) {
    app.pantalla = "sin-wallet";
    return render();
  }
  await entrar();
}

async function entrar(): Promise<void> {
  if (!app.direccion) return;
  try {
    if (!(await enRedCorrecta())) {
      app.pantalla = "red";
      return render();
    }
    if (!(await cuentaExiste(app.direccion))) {
      app.pantalla = "sin-fondos";
      return render();
    }
    app.pantalla = "juego";
    await refrescarJugador();
  } catch (e) {
    app.pantalla = app.pantalla === "juego" ? "juego" : "sin-wallet";
    app.aviso = { tono: "error", texto: describirFallo(String((e as Error)?.message ?? e)).mensaje };
  }
  render();
}

async function alConectar(): Promise<void> {
  efectos.desbloquearAudio();
  try {
    app.direccion = await conectar();
    await entrar();
  } catch (e) {
    app.aviso = { tono: "error", texto: `No se pudo conectar: ${(e as Error).message}` };
    render();
  }
}

async function alPedirFondos(): Promise<void> {
  if (!app.direccion) return;
  const b = $<HTMLButtonElement>("#fondos");
  b.disabled = true;
  b.textContent = "Pidiendo fondos…";
  try {
    await pedirFondos(app.direccion);
    await entrar();
  } catch (e) {
    app.aviso = { tono: "error", texto: `Friendbot no respondió (${(e as Error).message}). Prueba de nuevo en unos segundos.` };
    render();
  }
}

async function alLanzar(): Promise<void> {
  if (!app.direccion || app.tirando) return;
  efectos.desbloquearAudio();
  const bloquear = listaBloqueo(app.eleccion);
  const enRiesgo = app.estado?.zona_peligro ? Number(app.estado.puntaje_dia) : 0;
  app.tirando = true;
  app.paso = null;
  app.aviso = null;
  $("#sello").hidden = true;
  render();
  const rodando = efectos.rodar($("#dado"), carasPermitidas(bloquear));

  try {
    const r = await lanzar(app.direccion, bloquear, (paso) => {
      app.paso = paso;
      renderPanel();
    });
    await rodando.aterrizar(r.valor);
    app.ultimo = r;
    app.eleccion = null;
    const antes = app.puntajeVisible;
    // Estado provisional con el resultado confirmado, mientras llega el refresco.
    if (app.estado) {
      app.estado = {
        ...app.estado,
        intentos: r.intentos,
        puntaje_dia: r.puntaje_dia,
        cerrado: r.fin_dia,
        ofertas: r.ofertas,
        zona_peligro: r.efecto.tag === "Uno" && !r.fin_dia,
      };
    }
    app.tirando = false;
    render();
    app.puntajeVisible = Number(r.puntaje_dia);
    const perdidos = r.valor !== 6 ? enRiesgo : 0;
    efectos.celebrar(selloTrasRiesgo(selloDe(r.efecto, r.fin_dia), perdidos), $("#sello"), antes, Number(r.puntaje_dia), r.fin_dia);
    // Refresco en segundo plano: no bloquea las animaciones.
    void refrescarJugador().then(render).catch(() => undefined);
    void refrescarTop();
  } catch (e) {
    rodando.cancelar();
    app.tirando = false;
    app.paso = null;
    if (e instanceof TiroSinResultado) {
      app.aviso = { tono: "info", texto: e.message };
      void refrescarJugador().then(render).catch(() => undefined);
      void refrescarTop();
      render();
      return;
    }
    const fallo = describirFallo(String((e as Error)?.message ?? e));
    app.aviso = { tono: fallo.tipo === "rechazada" ? "info" : "error", texto: fallo.mensaje };
    // Ante cualquier fallo que no sea una firma rechazada, el estado real manda.
    if (fallo.tipo !== "rechazada") void refrescarJugador().then(render).catch(() => undefined);
    efectos.sonar(fallo.tipo === "rechazada" ? "clic" : "error");
    render();
  }
}

// Reloj del fin de día: al llegar a cero recarga el estado.
setInterval(() => {
  const reloj = document.querySelector<HTMLElement>("#reloj");
  if (!reloj) return;
  const objetivo = Number(reloj.dataset.objetivo);
  reloj.textContent = cuentaRegresiva(Date.now(), objetivo);
  if (Date.now() >= objetivo) {
    reloj.removeAttribute("id");
    void refrescarJugador().then(render).catch(() => undefined);
  }
}, 1000);

// Top cada 30 s.
setInterval(() => void refrescarTop(), 30_000);

render();
void arrancar();
