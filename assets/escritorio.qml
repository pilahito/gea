// Iconos del escritorio de Gea. Se vuelve a crear: no lo edites.
import QtQuick
import Quickshell
import Quickshell.Io
import Quickshell.Wayland

ShellRoot {
    id: raiz
    property var iconos: []
    readonly property string gea: Quickshell.env("GEA_BINARIO")
    readonly property int margen: parseInt(Quickshell.env("GEA_ICONOS_MARGEN")) || 16
    readonly property bool es: Quickshell.env("GEA_IDIOMA") === "es"
    function dos(a: string, b: string): string { return es ? a : b; }
    property string error: ""
    // Cambios en la carpeta: se hacen de uno en uno y después se vuelve a leer.
    Process {
        id: cambio
        stderr: StdioCollector { onStreamFinished: raiz.error = text.trim() }
        onExited: lector.running = true
    }
    function cambiar(orden: var): void {
        if (cambio.running) return;
        error = "";
        cambio.command = orden;
        cambio.running = true;
    }

    Process {
        id: lector
        command: [raiz.gea, "desktop", "list"]
        running: true
        stdout: StdioCollector {
            onStreamFinished: {
                try {
                    if (text !== raiz.ultimo) {
                        raiz.ultimo = text;
                        raiz.iconos = JSON.parse(text);
                    }
                } catch (e) {}
            }
        }
    }
    property string ultimo: ""
    // Sitio de cada icono: pantalla → archivo → [columna, fila]. Lo que no se ha movido se
    // coloca solo.
    property var sitios: ({})
    readonly property int ancho: 124
    readonly property int alto: 112
    function archivo(ruta: string): string { return ruta.replace(/^.*\//, ""); }
    Process {
        command: [raiz.gea, "desktop", "places"]
        running: true
        stdout: StdioCollector { onStreamFinished: { try { raiz.sitios = JSON.parse(text); } catch (e) {} } }
    }
    function guardar(s: var): void {
        sitios = s;
        Quickshell.execDetached([gea, "desktop", "places", JSON.stringify(s)]);
    }
    function colocar(pantalla: string, cambios: var): void {
        const s = Object.assign({}, sitios);
        s[pantalla] = Object.assign({}, s[pantalla], cambios);
        guardar(s);
    }
    // El tema puede abrir este menú desde su propio fondo.
    signal pedirMenu(string pantalla, real x, real y)
    IpcHandler {
        target: "escritorio"
        function menu(pantalla: string, x: real, y: real): void { raiz.pedirMenu(pantalla, x, y); }
        function status(): string { return JSON.stringify({iconos: raiz.iconos.length, sitios: raiz.sitios, error: raiz.error}); }
    }
    Timer {
        interval: 4000
        running: true
        repeat: true
        onTriggered: lector.running = true
    }

    Variants {
        model: Quickshell.screens
        PanelWindow {
            id: ventana
            required property var modelData
            property string elegido: ""
            screen: modelData
            color: "transparent"
            WlrLayershell.layer: WlrLayer.Bottom
            WlrLayershell.namespace: "gea-escritorio"
            // Algunos temas ponen después un adorno a pantalla completa que se queda con el ratón:
            // los iconos se vuelven a colocar encima.
            visible: !subiendo
            property bool subiendo: false
            Timer {
                interval: 4000
                running: true
                repeat: true
                triggeredOnStart: true
                onTriggered: capas.running = true
            }
            Timer {
                id: vuelve
                interval: 60
                onTriggered: ventana.subiendo = false
            }
            Process {
                id: capas
                command: ["/usr/bin/hyprctl", "layers", "-j"]
                stdout: StdioCollector {
                    onStreamFinished: {
                        try {
                            const l = JSON.parse(text)[ventana.screen.name].levels["1"];
                            ventana.libre = !l.some(c => c.namespace !== "gea-escritorio");
                            const yo = l.findIndex(c => c.namespace === "gea-escritorio");
                            const tapa = c => c.namespace !== "gea-escritorio" && c.w * c.h > ventana.screen.width * ventana.screen.height / 2;
                            if (yo >= 0 && l.slice(yo + 1).some(tapa)) {
                                ventana.subiendo = true;
                                vuelve.start();
                            }
                        } catch (e) {}
                    }
                }
            }
            WlrLayershell.keyboardFocus: WlrKeyboardFocus.None
            anchors {
                top: true
                bottom: true
                left: true
                right: true
            }
            // Sin adornos del tema, todo el fondo es del escritorio; con ellos, solo los iconos.
            property bool libre: false
            readonly property int margenY: raiz.margen % raiz.alto
            readonly property int filas: Math.max(1, Math.floor((height - margenY) / raiz.alto))
            readonly property int columnas: Math.max(1, Math.floor((width - 16) / raiz.ancho))
            readonly property int primera: Math.min(Math.floor(raiz.margen / raiz.alto), filas - 1)
            property var moviendo: null
            property string encima: ""
            readonly property var orden: {
                const mios = raiz.sitios[modelData.name] || {}, r = {}, usados = {};
                for (const i of raiz.iconos) {
                    const p = mios[raiz.archivo(i.ruta)];
                    if (!p || p[0] >= columnas || p[1] >= filas || usados[p]) continue;
                    usados[p] = true;
                    r[i.ruta] = p;
                }
                let c = 0, f = primera;
                for (const i of raiz.iconos) {
                    if (r[i.ruta]) continue;
                    while (usados[[c, f]] && c < columnas) { f++; if (f >= filas) { f = primera; c++; } }
                    usados[[c, f]] = true;
                    r[i.ruta] = [c, f];
                }
                return r;
            }
            function en(c: int, f: int): var { return raiz.iconos.find(i => orden[i.ruta][0] === c && orden[i.ruta][1] === f) || null; }
            function celda(x: real, y: real): var {
                return [Math.max(0, Math.min(columnas - 1, Math.floor((x - 16) / raiz.ancho))),
                        Math.max(0, Math.min(filas - 1, Math.floor((y - margenY) / raiz.alto)))];
            }
            // Carpeta sobre la que se soltaría: solo si se apunta a su dibujo, no al borde.
            function destino(i: var, x: real, y: real): var {
                const c = celda(x, y), o = en(c[0], c[1]);
                const dx = x - 16 - c[0] * raiz.ancho - 58, dy = y - margenY - c[1] * raiz.alto - 45;
                return o && o.ruta !== i.ruta && o.carpeta && Math.abs(dx) < 36 && Math.abs(dy) < 40 ? o : null;
            }
            function soltar(i: var, x: real, y: real): void {
                const carpeta = destino(i, x, y);
                if (carpeta) { raiz.cambiar([raiz.gea, "desktop", "move", i.ruta, carpeta.ruta]); return; }
                const c = celda(x, y), otro = en(c[0], c[1]), antes = orden[i.ruta], n = {};
                // Al mover uno, los demás se quedan donde estaban.
                for (const k of raiz.iconos) n[raiz.archivo(k.ruta)] = orden[k.ruta];
                if (otro && otro.ruta !== i.ruta) n[raiz.archivo(otro.ruta)] = antes;
                n[raiz.archivo(i.ruta)] = c;
                raiz.colocar(modelData.name, n);
            }
            Variants {
                id: zonas
                model: raiz.iconos
                Region {
                    required property var modelData
                    readonly property var p: ventana.orden[modelData.ruta] || [0, 0]
                    x: 16 + p[0] * raiz.ancho
                    y: ventana.margenY + p[1] * raiz.alto
                    width: 116
                    height: 104
                }
            }
            mask: Region {
                width: ventana.libre || ventana.moviendo ? ventana.width : 0
                height: ventana.libre || ventana.moviendo ? ventana.height : 0
                regions: zonas.instances
            }
            MouseArea {
                anchors.fill: parent
                acceptedButtons: Qt.LeftButton | Qt.RightButton
                onClicked: mouse => {
                    ventana.elegido = "";
                    if (mouse.button === Qt.RightButton) menu.abrir(null, mouse.x, mouse.y);
                }
            }
            Connections {
                target: raiz
                function onPedirMenu(pantalla: string, x: real, y: real): void {
                    if (pantalla === ventana.modelData.name) menu.abrir(null, x, y);
                }
            }
            Repeater {
                model: raiz.iconos
                Rectangle {
                    id: icono
                    required property var modelData
                    readonly property var sitio: ventana.orden[modelData.ruta] || [0, 0]
                    property bool arrastrado: false
                    property real dx: 0
                    property real dy: 0
                    x: 16 + sitio[0] * raiz.ancho + dx
                    y: ventana.margenY + sitio[1] * raiz.alto + dy
                    z: arrastrado ? 2 : 1
                    opacity: arrastrado ? 0.8 : 1
                    width: 116
                    height: 104
                    radius: 10
                    color: ventana.encima === modelData.ruta ? "#708fd3c8" : zona.containsMouse || ventana.elegido === modelData.ruta ? "#40ffffff" : "transparent"
                    Image {
                        id: dibujo
                        anchors.horizontalCenter: parent.horizontalCenter
                        y: 8
                        width: 52
                        height: 52
                        sourceSize: Qt.size(104, 104)
                        fillMode: Image.PreserveAspectFit
                        asynchronous: true
                        source: modelData.icono.startsWith("/") ? "file://" + encodeURI(modelData.icono).replace(/#/g, "%23").replace(/\?/g, "%3F") : Quickshell.iconPath(modelData.icono, modelData.reserva)
                    }
                    Text {
                        anchors {
                            top: dibujo.bottom
                            topMargin: 4
                            left: parent.left
                            right: parent.right
                            margins: 3
                        }
                        text: modelData.nombre
                        textFormat: Text.PlainText
                        color: "white"
                        style: Text.Outline
                        styleColor: "#b0000000"
                        font.pixelSize: 12
                        horizontalAlignment: Text.AlignHCenter
                        wrapMode: Text.Wrap
                        maximumLineCount: 2
                        elide: Text.ElideRight
                    }
                    MouseArea {
                        id: zona
                        property real px: 0
                        property real py: 0
                        anchors.fill: parent
                        hoverEnabled: true
                        preventStealing: true
                        acceptedButtons: Qt.LeftButton | Qt.RightButton
                        cursorShape: icono.arrastrado ? Qt.ClosedHandCursor : Qt.ArrowCursor
                        onPressed: mouse => {
                            px = mouse.x;
                            py = mouse.y;
                            ventana.elegido = modelData.ruta;
                        }
                        onPositionChanged: mouse => {
                            if (!(pressedButtons & Qt.LeftButton)) return;
                            if (!icono.arrastrado && Math.hypot(mouse.x - px, mouse.y - py) < 10) return;
                            icono.arrastrado = true;
                            ventana.moviendo = modelData;
                            icono.dx += mouse.x - px;
                            icono.dy += mouse.y - py;
                            const d = ventana.destino(modelData, icono.x + px, icono.y + py);
                            ventana.encima = d ? d.ruta : "";
                        }
                        function fin(): void {
                            icono.arrastrado = false;
                            icono.dx = 0;
                            icono.dy = 0;
                            ventana.moviendo = null;
                            ventana.encima = "";
                        }
                        onReleased: mouse => {
                            if (!icono.arrastrado) return;
                            const x = icono.x + px, y = icono.y + py;
                            fin();
                            ventana.soltar(modelData, x, y);
                        }
                        onCanceled: fin()
                        onClicked: mouse => {
                            if (mouse.button === Qt.RightButton) {
                                const p = mapToItem(null, mouse.x, mouse.y);
                                menu.abrir(modelData, p.x, p.y);
                            }
                        }
                        onDoubleClicked: mouse => {
                            if (mouse.button !== Qt.LeftButton) return;
                            ventana.elegido = "";
                            Quickshell.execDetached(["gio", modelData.lanzar ? "launch" : "open", modelData.ruta]);
                        }
                    }
                }
            }
            // Menú del botón derecho. Ocupa la pantalla mientras está abierto para poder
            // cerrarlo pulsando fuera.
            PanelWindow {
                id: menu
                property var icono: null
                property real px: 0
                property real py: 0
                property string modo: ""
                property string aviso: ""
                Process {
                    id: origen
                    stdout: StdioCollector { onStreamFinished: menu.aviso = text.trim() }
                }
                function abrir(i: var, x: real, y: real): void {
                    icono = i;
                    px = x;
                    py = y;
                    modo = "";
                    raiz.error = "";
                    visible = true;
                }
                function aceptar(): void {
                    const n = campo.text.trim();
                    if (!n) return;
                    if (modo === "nombre") {
                        const viejo = raiz.archivo(icono.ruta), p = ventana.orden[icono.ruta];
                        // El icono renombrado se queda en su sitio.
                        if (p && !viejo.endsWith(".desktop")) raiz.colocar(ventana.modelData.name, {[n]: p});
                        raiz.cambiar([raiz.gea, "desktop", "rename", icono.ruta, n]);
                    } else {
                        const final = modo === "texto" && !/[^.]\.[^.]+$/.test(n) ? n + ".txt" : n;
                        const c = ventana.celda(px, py);
                        // Lo nuevo aparece donde se pulsó, si está libre.
                        if (!ventana.en(c[0], c[1])) raiz.colocar(ventana.modelData.name, {[final]: c});
                        raiz.cambiar([raiz.gea, "desktop", modo === "nueva" ? "mkdir" : "touch", final]);
                    }
                    visible = false;
                }
                screen: ventana.modelData
                visible: false
                color: "transparent"
                exclusionMode: ExclusionMode.Ignore
                WlrLayershell.layer: WlrLayer.Overlay
                WlrLayershell.namespace: "gea-escritorio-menu"
                WlrLayershell.keyboardFocus: visible ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.None
                anchors {
                    top: true
                    bottom: true
                    left: true
                    right: true
                }
                MouseArea {
                    anchors.fill: parent
                    acceptedButtons: Qt.LeftButton | Qt.RightButton
                    onClicked: menu.visible = false
                }
                Rectangle {
                    x: Math.min(menu.px, parent.width - width - 8)
                    y: Math.min(menu.py, parent.height - height - 8)
                    width: 230
                    height: lista.implicitHeight + 12
                    radius: 12
                    color: "#f01b2128"
                    border.color: "#40ffffff"
                    MouseArea { anchors.fill: parent }
                    Column {
                        id: lista
                        x: 6
                        y: 6
                        width: parent.width - 12
                        Text {
                            width: parent.width
                            leftPadding: 10
                            topPadding: 4
                            bottomPadding: 6
                            wrapMode: menu.modo === "quitar" ? Text.Wrap : Text.NoWrap
                            text: menu.modo === "quitar" ? menu.aviso || raiz.dos("Mirando cómo se instaló…", "Checking how it was installed…") : menu.modo === "nueva" ? raiz.dos("Nombre de la carpeta", "Folder name") : menu.modo === "texto" ? raiz.dos("Nombre del documento", "Document name") : menu.modo === "nombre" ? raiz.dos("Nuevo nombre", "New name") : menu.icono ? menu.icono.nombre : raiz.dos("Escritorio", "Desktop")
                            textFormat: Text.PlainText
                            elide: Text.ElideRight
                            color: "#b0ffffff"
                            font.pixelSize: 12
                        }
                        Repeater {
                            model: menu.modo === "quitar" ? [
                                {id: "no", t: raiz.dos("Cancelar", "Cancel")}
                            ].concat(menu.aviso ? [{id: "si", t: raiz.dos("Sí, continuar", "Yes, continue")}] : []) : menu.modo ? [] : (menu.icono ? [
                                {id: "abrir", t: raiz.dos("Abrir", "Open")},
                                {id: "nombre", t: raiz.dos("Cambiar nombre", "Rename")},
                            ] : []).concat(menu.icono && menu.icono.lanzar ? [
                                {id: "ubicacion", t: raiz.dos("Abrir ubicación", "Open location")},
                                {id: "papelera", t: raiz.dos("Quitar del escritorio", "Remove from desktop")},
                                {id: "desinstalar", t: raiz.dos("Desinstalar…", "Uninstall…")}
                            ] : menu.icono ? [
                                {id: "papelera", t: raiz.dos("Mover a la papelera", "Move to trash")}
                            ] : []).concat([
                                {id: "nueva", t: raiz.dos("Nueva carpeta", "New folder")},
                                {id: "texto", t: raiz.dos("Nuevo documento de texto", "New text document")},
                                {id: "ordenar", t: raiz.dos("Ordenar iconos", "Arrange icons")},
                                {id: "carpeta", t: raiz.dos("Abrir la carpeta Escritorio", "Open the Desktop folder")},
                                {id: "estilo", t: raiz.dos("Fondo y estilo", "Wallpaper and style")}
                            ])
                            Rectangle {
                                required property var modelData
                                width: lista.width
                                height: 32
                                radius: 8
                                color: sobre.containsMouse ? "#30ffffff" : "transparent"
                                Text {
                                    anchors.verticalCenter: parent.verticalCenter
                                    x: 10
                                    text: parent.modelData.t
                                    color: ["papelera", "desinstalar"].includes(parent.modelData.id) ? "#ff8a80" : "white"
                                    font.pixelSize: 13
                                }
                                MouseArea {
                                    id: sobre
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    onClicked: {
                                        const i = menu.icono, id = parent.modelData.id;
                                        if (id === "desinstalar") {
                                            menu.aviso = "";
                                            menu.modo = "quitar";
                                            origen.command = [raiz.gea, "apps", "origin", i.ruta];
                                            origen.running = true;
                                            return;
                                        }
                                        if (id === "si") {
                                            Quickshell.execDetached([raiz.gea, "apps", "uninstall", i.ruta]);
                                            menu.visible = false;
                                            return;
                                        }
                                        if (id === "no") { menu.visible = false; return; }
                                        if (id === "nombre" || id === "nueva" || id === "texto") {
                                            menu.modo = id;
                                            campo.text = id === "nombre" ? i.nombre : id === "nueva" ? raiz.dos("Carpeta nueva", "New folder") : raiz.dos("Documento nuevo", "New document");
                                            campo.selectAll();
                                            campo.forceActiveFocus();
                                            return;
                                        }
                                        if (id === "abrir") Quickshell.execDetached(["gio", i.lanzar ? "launch" : "open", i.ruta]);
                                        else if (id === "carpeta") Quickshell.execDetached([raiz.gea, "desktop", "open"]);
                                        else if (id === "ubicacion") Quickshell.execDetached([raiz.gea, "apps", "where", i.ruta]);
                                        else if (id === "estilo") Quickshell.execDetached([raiz.gea, "style", "panel", "fondos"]);
                                        else if (id === "ordenar") { const s = Object.assign({}, raiz.sitios); delete s[ventana.modelData.name]; raiz.guardar(s); }
                                        else raiz.cambiar(["gio", "trash", i.ruta]);
                                        menu.visible = false;
                                    }
                                }
                            }
                        }
                        Rectangle {
                            visible: menu.modo !== "" && menu.modo !== "quitar"
                            width: lista.width
                            height: 36
                            radius: 8
                            color: "#25ffffff"
                            TextInput {
                                id: campo
                                anchors.fill: parent
                                anchors.margins: 10
                                color: "white"
                                font.pixelSize: 13
                                clip: true
                                selectByMouse: true
                                onAccepted: menu.aceptar()
                                Keys.onEscapePressed: menu.visible = false
                            }
                        }
                    }
                }
            }
            Text {
                visible: raiz.error !== ""
                x: 20
                y: parent.height - 30
                text: raiz.error
                textFormat: Text.PlainText
                color: "#ff8a80"
                style: Text.Outline
                styleColor: "black"
            }
        }
    }
}
