// Panel de Gea: fondos y estilo, sobre cualquier tema. Se vuelve a crear: no lo edites.
import QtQuick
import QtQuick.Controls
import Quickshell
import Quickshell.Io
import Quickshell.Wayland

ShellRoot {
    id: raiz
    readonly property string gea: Quickshell.env("GEA_BINARIO")
    readonly property bool es: Quickshell.env("GEA_IDIOMA") === "es"
    property string parte: ["estilo", "ventanas"].includes(Quickshell.env("GEA_PARTE")) ? Quickshell.env("GEA_PARTE") : "fondos"
    property var fondos: []
    property var estilo: ({})
    property string error: ""
    property string poniendo: ""
    readonly property var c: estilo.colores || ({fondo: "#11161d", panel: "#1d2630", acento: "#8fd3c8", texto: "#edf2f4"})
    function dos(a: string, b: string): string { return es ? a : b; }

    IpcHandler {
        target: "panel"
        function close(): void { Qt.quit(); }
        function ver(parte: string): void { raiz.parte = parte; }
    }
    Process {
        command: [raiz.gea, "style", "walls"]
        running: true
        stdout: SplitParser {
            onRead: linea => { try { raiz.fondos = raiz.fondos.concat([JSON.parse(linea)]); } catch (e) {} }
        }
    }
    Process {
        id: lector
        command: [raiz.gea, "style", "get"]
        running: true
        stdout: StdioCollector { onStreamFinished: { try { raiz.estilo = JSON.parse(text); } catch (e) {} } }
    }
    property var ventanas: []
    Process {
        command: [raiz.gea, "style", "windows"]
        running: true
        stdout: StdioCollector { onStreamFinished: { try { raiz.ventanas = JSON.parse(text); } catch (e) {} } }
    }
    function recuperar(v: var): void {
        if (!v) return;
        // Se cierra antes: mientras el panel está abierto, el teclado es suyo.
        Quickshell.execDetached(["sh", "-c", "sleep 0.2; exec \"$0\" style window \"$1\"", gea, v.dir]);
        Qt.quit();
    }
    // Los cambios se mandan de uno en uno; si llegan varios del mismo ajuste, vale el último.
    property var cola: ({})
    Process {
        id: escritor
        stderr: StdioCollector { onStreamFinished: raiz.error = text.trim() }
        function sigue(): void {
            const k = Object.keys(raiz.cola)[0];
            if (running || !k) return;
            command = [raiz.gea, "style", "set", k, String(raiz.cola[k])];
            const r = Object.assign({}, raiz.cola);
            delete r[k];
            raiz.cola = r;
            running = true;
        }
        onExited: Qt.callLater(sigue)
    }
    function poner(k: string, v: var): void {
        cola = Object.assign({}, cola, {[k]: Number(v)});
        escritor.sigue();
    }
    Process {
        id: pintor
        stderr: StdioCollector { onStreamFinished: raiz.error = text.trim() }
        onExited: { raiz.poniendo = ""; lector.running = true; }
    }
    function fondo(f: var): void {
        if (pintor.running || !f) return;
        poniendo = f.ruta;
        error = "";
        pintor.command = [gea, "style", "wall", f.ruta];
        pintor.running = true;
    }

    component Pastilla: Rectangle {
        id: pastilla
        property string texto
        property bool activa: false
        signal pulsada
        implicitWidth: t.implicitWidth + 30
        implicitHeight: 34
        radius: 17
        color: activa ? raiz.c.acento : ver.hovered ? Qt.lighter(raiz.c.panel, 1.3) : raiz.c.panel
        Accessible.role: Accessible.Button
        Accessible.name: texto
        Text { id: t; anchors.centerIn: parent; text: pastilla.texto; color: pastilla.activa ? raiz.c.fondo : raiz.c.texto; font.pixelSize: 13; font.weight: Font.DemiBold }
        HoverHandler { id: ver }
        TapHandler { onTapped: pastilla.pulsada() }
    }
    component Interruptor: Item {
        id: inter
        property string texto
        property string clave
        property bool valor: raiz.estilo[clave] === true
        implicitHeight: 34
        Text { anchors.verticalCenter: parent.verticalCenter; text: inter.texto; color: raiz.c.texto; font.pixelSize: 13 }
        Rectangle {
            anchors { right: parent.right; verticalCenter: parent.verticalCenter }
            width: 44; height: 24; radius: 12
            color: inter.valor ? raiz.c.acento : raiz.c.panel
            border.color: Qt.alpha(raiz.c.texto, 0.25)
            Rectangle { width: 18; height: 18; radius: 9; y: 3; x: inter.valor ? 23 : 3; color: inter.valor ? raiz.c.fondo : raiz.c.texto; Behavior on x { NumberAnimation { duration: 120 } } }
        }
        Accessible.role: Accessible.CheckBox
        Accessible.name: texto
        TapHandler {
            onTapped: {
                inter.valor = !inter.valor;
                raiz.poner(inter.clave, inter.valor ? 1 : 0);
            }
        }
    }
    component Regla: Item {
        id: regla
        property string texto
        property string clave
        property string unidad: " px"
        readonly property var dato: raiz.estilo[clave] || ({v: 0, min: 0, max: 1})
        implicitHeight: 34
        Text { anchors.verticalCenter: parent.verticalCenter; text: regla.texto; color: raiz.c.texto; font.pixelSize: 13 }
        Slider {
            id: mando
            anchors { right: cifra.left; rightMargin: 10; verticalCenter: parent.verticalCenter }
            width: parent.width * 0.5
            stepSize: 1
            // Los límites van antes que el valor: al revés, el valor se recorta.
            function carga(): void { from = regla.dato.min; to = regla.dato.max; value = regla.dato.v; }
            Component.onCompleted: carga()
            Connections { target: regla; function onDatoChanged() { if (!mando.pressed) mando.carga(); } }
            Accessible.name: regla.texto
            onMoved: raiz.poner(regla.clave, Math.round(value))
            background: Rectangle {
                x: mando.leftPadding; y: mando.topPadding + mando.availableHeight / 2 - 3
                width: mando.availableWidth; height: 6; radius: 3; color: raiz.c.panel
                Rectangle { width: mando.visualPosition * parent.width; height: 6; radius: 3; color: raiz.c.acento }
            }
            handle: Rectangle {
                x: mando.leftPadding + mando.visualPosition * (mando.availableWidth - width)
                y: mando.topPadding + mando.availableHeight / 2 - 8
                width: 16; height: 16; radius: 8; color: raiz.c.texto
            }
        }
        Text { id: cifra; anchors { right: parent.right; verticalCenter: parent.verticalCenter } width: 48; horizontalAlignment: Text.AlignRight; text: Math.round(mando.value) + regla.unidad; color: raiz.c.texto; opacity: 0.8; font.pixelSize: 12 }
    }

    // Sin pantalla indicada, el compositor lo abre en la que se está usando.
    PanelWindow {
        id: ventana
        color: "transparent"
        exclusionMode: ExclusionMode.Ignore
        WlrLayershell.layer: WlrLayer.Overlay
        WlrLayershell.namespace: "gea-panel"
        WlrLayershell.keyboardFocus: WlrKeyboardFocus.Exclusive
        anchors { top: true; bottom: true; left: true; right: true }
        Rectangle {
            anchors.fill: parent
            color: raiz.parte === "fondos" ? "#70000000" : "#20000000"
            MouseArea { anchors.fill: parent; onClicked: Qt.quit() }
        }
        Rectangle {
            id: hoja
            anchors { bottom: parent.bottom; bottomMargin: 28; horizontalCenter: parent.horizontalCenter }
            width: raiz.parte === "fondos" ? Math.min(parent.width - 56, 1700) : 520
            height: raiz.parte === "fondos" ? 330 : 470
            radius: 24
            color: Qt.alpha(raiz.c.fondo, 0.97)
            border.color: Qt.alpha(raiz.c.acento, 0.5)
            Behavior on width { NumberAnimation { duration: 160; easing.type: Easing.OutCubic } }
            MouseArea { anchors.fill: parent }
            focus: true
            Keys.onEscapePressed: Qt.quit()
            Row {
                id: cabeza
                x: 20; y: 16; spacing: 8
                Pastilla { texto: raiz.dos("Fondos", "Wallpapers"); activa: raiz.parte === "fondos"; onPulsada: raiz.parte = "fondos" }
                Pastilla { texto: raiz.dos("Estilo", "Style"); activa: raiz.parte === "estilo"; onPulsada: raiz.parte = "estilo" }
                Pastilla { texto: raiz.dos("Ventanas", "Windows") + (raiz.ventanas.length ? " · " + raiz.ventanas.length : ""); activa: raiz.parte === "ventanas"; onPulsada: raiz.parte = "ventanas" }
            }
            Pastilla {
                anchors { right: parent.right; rightMargin: 20 }
                y: 16
                texto: raiz.dos("Abrir Gea", "Open Gea")
                onPulsada: { Quickshell.execDetached([raiz.gea]); Qt.quit(); }
            }

            // ---- Fondos ----
            Item {
                visible: raiz.parte === "fondos"
                anchors { top: cabeza.bottom; topMargin: 12; left: parent.left; right: parent.right; bottom: parent.bottom; margins: 20 }
                readonly property var vistos: { const q = busca.text.toLowerCase(); return q ? raiz.fondos.filter(f => f.nombre.toLowerCase().includes(q)) : raiz.fondos; }
                Rectangle {
                    id: caja
                    width: 260; height: 34; radius: 17; color: raiz.c.panel
                    TextInput {
                        id: busca
                        anchors { fill: parent; leftMargin: 14; rightMargin: 14 }
                        verticalAlignment: TextInput.AlignVCenter
                        color: raiz.c.texto; font.pixelSize: 13; clip: true
                        focus: raiz.parte === "fondos"
                        Component.onCompleted: forceActiveFocus()
                        Keys.onLeftPressed: tira.decrementCurrentIndex()
                        Keys.onRightPressed: tira.incrementCurrentIndex()
                        Keys.onEscapePressed: Qt.quit()
                        onAccepted: raiz.fondo(parent.parent.vistos[tira.currentIndex])
                        Text { visible: !parent.text; anchors.verticalCenter: parent.verticalCenter; text: raiz.dos("Buscar · ← → · Enter", "Search · ← → · Enter"); color: raiz.c.texto; opacity: 0.5; font.pixelSize: 13 }
                    }
                }
                Interruptor {
                    anchors { right: parent.right; verticalCenter: caja.verticalCenter }
                    width: 270
                    texto: raiz.dos("Teñir el escritorio con el fondo", "Tint the desktop from it")
                    clave: "colores_del_fondo"
                }
                Text { anchors { left: caja.right; leftMargin: 14; verticalCenter: caja.verticalCenter } text: raiz.error || raiz.fondos.length + raiz.dos(" fondos", " wallpapers"); color: raiz.error ? "#ff8a80" : raiz.c.texto; opacity: 0.8; font.pixelSize: 12 }
                ListView {
                    id: tira
                    anchors { top: caja.bottom; topMargin: 12; left: parent.left; right: parent.right; bottom: parent.bottom }
                    orientation: ListView.Horizontal
                    spacing: 12; clip: true
                    model: parent.vistos
                    highlightMoveDuration: 160
                    preferredHighlightBegin: width / 2 - 150; preferredHighlightEnd: width / 2 + 150
                    highlightRangeMode: ListView.ApplyRange
                    WheelHandler { acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad; onWheel: e => {
                        tira.cancelFlick();
                        const paso = e.pixelDelta.y || e.pixelDelta.x || (e.angleDelta.y || e.angleDelta.x) / 120 * 302;
                        tira.contentX = Math.max(0, Math.min(Math.max(0, tira.contentWidth - tira.width), tira.contentX - paso));
                    } }
                    delegate: Rectangle {
                        id: carta
                        required property var modelData
                        required property int index
                        readonly property bool actual: ListView.isCurrentItem
                        width: 290; height: tira.height; radius: 16
                        color: raiz.c.panel
                        border.width: actual ? 3 : 0
                        border.color: raiz.c.acento
                        Image {
                            anchors { fill: parent; margins: 5; bottomMargin: 28 }
                            source: "file://" + encodeURI(carta.modelData.mini).replace(/#/g, "%23").replace(/\?/g, "%3F")
                            fillMode: Image.PreserveAspectCrop; asynchronous: true
                            sourceSize: Qt.size(480, 270)
                            opacity: raiz.poniendo === carta.modelData.ruta ? 0.4 : 1
                        }
                        Text {
                            anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: 7 }
                            text: (carta.modelData.animado ? "▶ " : "") + carta.modelData.nombre
                            textFormat: Text.PlainText; elide: Text.ElideRight; color: raiz.c.texto; font.pixelSize: 12
                        }
                        Accessible.role: Accessible.Button
                        Accessible.name: modelData.nombre
                        TapHandler { onTapped: { tira.currentIndex = carta.index; raiz.fondo(carta.modelData); } }
                    }
                }
            }

            // ---- Ventanas minimizadas ----
            Item {
                visible: raiz.parte === "ventanas"
                onVisibleChanged: if (visible) lista.forceActiveFocus()
                anchors { top: cabeza.bottom; topMargin: 14; left: parent.left; right: parent.right; bottom: parent.bottom; margins: 20 }
                Text {
                    visible: !raiz.ventanas.length
                    anchors.centerIn: parent
                    text: raiz.dos("No hay ventanas minimizadas.", "No minimized windows.")
                    color: raiz.c.texto; opacity: 0.7; font.pixelSize: 14
                }
                ListView {
                    id: lista
                    anchors.fill: parent
                    spacing: 6; clip: true
                    model: raiz.ventanas
                    Keys.onEscapePressed: Qt.quit()
                    Keys.onReturnPressed: raiz.recuperar(raiz.ventanas[currentIndex])
                    delegate: Rectangle {
                        id: fila
                        required property var modelData
                        required property int index
                        width: lista.width; height: 56; radius: 14
                        color: paso.hovered ? Qt.lighter(raiz.c.panel, 1.3) : raiz.c.panel
                        border.width: ListView.isCurrentItem ? 2 : 0
                        border.color: raiz.c.acento
                        Image {
                            x: 12; anchors.verticalCenter: parent.verticalCenter
                            width: 32; height: 32; sourceSize: Qt.size(64, 64)
                            source: Quickshell.iconPath(fila.modelData.app, "application-x-executable")
                        }
                        Column {
                            anchors { left: parent.left; leftMargin: 56; right: parent.right; rightMargin: 14; verticalCenter: parent.verticalCenter }
                            Text { width: parent.width; text: fila.modelData.titulo || fila.modelData.app; textFormat: Text.PlainText; elide: Text.ElideRight; color: raiz.c.texto; font.pixelSize: 13; font.weight: Font.DemiBold }
                            Text { width: parent.width; text: fila.modelData.app; textFormat: Text.PlainText; elide: Text.ElideRight; color: raiz.c.texto; opacity: 0.65; font.pixelSize: 11 }
                        }
                        Accessible.role: Accessible.Button
                        Accessible.name: fila.modelData.titulo
                        HoverHandler { id: paso }
                        TapHandler { onTapped: raiz.recuperar(fila.modelData) }
                    }
                }
            }

            // ---- Estilo ----
            Column {
                visible: raiz.parte === "estilo"
                anchors { top: cabeza.bottom; topMargin: 14; left: parent.left; right: parent.right; margins: 24 }
                spacing: 2
                Regla { width: parent.width; texto: raiz.dos("Espacio entre ventanas", "Gaps between windows"); clave: "huecos" }
                Regla { width: parent.width; texto: raiz.dos("Margen de la pantalla", "Screen margin"); clave: "margen" }
                Regla { width: parent.width; texto: raiz.dos("Grosor del borde", "Border width"); clave: "borde" }
                Regla { width: parent.width; texto: raiz.dos("Esquinas redondas", "Rounded corners"); clave: "esquinas" }
                Regla { width: parent.width; texto: raiz.dos("Ventanas sin usar", "Unfocused windows"); clave: "inactivas"; unidad: " %" }
                Regla { width: parent.width; texto: raiz.dos("Desenfoque", "Blur"); clave: "desenfoque"; unidad: "" }
                Interruptor { width: parent.width; texto: raiz.dos("Animaciones", "Animations"); clave: "animaciones" }
                Interruptor { width: parent.width; texto: raiz.dos("Sombras", "Shadows"); clave: "sombras" }
                Interruptor { width: parent.width; texto: raiz.dos("Colores del fondo de pantalla", "Colors from the wallpaper"); clave: "colores_del_fondo" }
                Item { width: 1; height: 8 }
                Pastilla {
                    texto: raiz.dos("Volver al estilo del tema", "Back to the theme's style")
                    onPulsada: { pintor.command = [raiz.gea, "style", "reset"]; pintor.running = true; }
                }
                Text { visible: raiz.error !== ""; width: parent.width; text: raiz.error; color: "#ff8a80"; font.pixelSize: 12; elide: Text.ElideRight }
            }
        }
    }
}
