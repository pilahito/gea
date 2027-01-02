// Menú de aplicaciones de Gea. Se vuelve a crear: no lo edites.
import QtQuick
import QtQuick.Controls
import Quickshell
import Quickshell.Io
import Quickshell.Wayland

ShellRoot {
    id: raiz
    readonly property string gea: Quickshell.env("GEA_BINARIO")
    readonly property bool es: Quickshell.env("GEA_IDIOMA") === "es"
    property bool abierto: true
    property var apps: []
    property var estilo: ({})
    property string grupo: ""
    property string error: ""
    readonly property var c: estilo.colores || ({fondo: "#151a20", panel: "#242c35", acento: "#a8c7d8", texto: "#eef2f5"})
    function dos(a: string, b: string): string { return es ? a : b; }
    function llano(t: string): string { return t.toLowerCase().normalize("NFD").replace(/[\u0300-\u036f]/g, ""); }
    readonly property var vistas: {
        const q = llano(busca.text.trim());
        const l = apps.filter(a => (!grupo || a.grupo === grupo) && (!q || llano(a.nombre).includes(q) || llano(a.busca).includes(q)));
        // Al buscar, primero lo que empieza así.
        return q ? l.sort((a, b) => Number(llano(b.nombre).startsWith(q)) - Number(llano(a.nombre).startsWith(q))) : l;
    }
    function cerrar(): void { abierto = false; menu.app = null; }
    function abrir(): void {
        busca.text = "";
        grupo = "";
        error = "";
        menu.app = null;
        lista.running = true;
        lector.running = true;
        abierto = true;
        rejilla.currentIndex = 0;
        rejilla.positionViewAtBeginning();
        busca.forceActiveFocus();
    }
    IpcHandler {
        target: "aplicaciones"
        function alternar(): void { raiz.abierto ? raiz.cerrar() : raiz.abrir(); }
        function buscar(t: string): void { busca.text = t; }
        function opciones(n: int): void { menu.mostrar(raiz.vistas[n], 500, 300); }
        function status(): string { return JSON.stringify({abierto: raiz.abierto, total: raiz.apps.length, vistas: raiz.vistas.length, menu: menu.app ? menu.app.nombre : "", aviso: menu.aviso, error: raiz.error}); }
    }
    // Cerrado, espera diez minutos por si vuelve a hacer falta y suelta la memoria.
    Timer { interval: 600000; running: !raiz.abierto; onTriggered: Qt.quit() }
    Process {
        id: lista
        command: [raiz.gea, "apps", "list"]
        running: true
        stdout: StdioCollector { onStreamFinished: { try { raiz.apps = JSON.parse(text); } catch (e) {} } }
    }
    Process {
        id: lector
        command: [raiz.gea, "style", "get"]
        running: true
        stdout: StdioCollector { onStreamFinished: { try { raiz.estilo = JSON.parse(text); } catch (e) {} } }
    }
    Process {
        id: accion
        stderr: StdioCollector { onStreamFinished: raiz.error = text.trim() }
        onExited: lista.running = true
    }
    function hacer(que: string, app: var, cierra: bool): void {
        if (!app) return;
        if (cierra) {
            Quickshell.execDetached([gea, "apps", que, app.ruta]);
            cerrar();
        } else if (!accion.running) {
            accion.command = [gea, "apps", que, app.ruta];
            accion.running = true;
        }
    }

    PanelWindow {
        id: ventana
        visible: raiz.abierto
        color: "transparent"
        exclusionMode: ExclusionMode.Ignore
        WlrLayershell.layer: WlrLayer.Overlay
        WlrLayershell.namespace: "gea-aplicaciones"
        WlrLayershell.keyboardFocus: visible ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.None
        anchors { top: true; bottom: true; left: true; right: true }
        Rectangle {
            anchors.fill: parent
            color: Qt.alpha(raiz.c.fondo, 0.94)
            MouseArea {
                anchors.fill: parent
                acceptedButtons: Qt.LeftButton | Qt.RightButton
                onClicked: raiz.cerrar()
            }
        }
        Column {
            id: cabeza
            anchors.horizontalCenter: parent.horizontalCenter
            y: Math.max(48, parent.height * 0.06)
            spacing: 18
            Rectangle {
                anchors.horizontalCenter: parent.horizontalCenter
                width: Math.min(620, ventana.width - 80); height: 52; radius: 26
                color: raiz.c.panel
                border.color: Qt.alpha(raiz.c.acento, 0.7)
                MouseArea { anchors.fill: parent; onClicked: busca.forceActiveFocus() }
                TextInput {
                    id: busca
                    anchors { fill: parent; leftMargin: 24; rightMargin: 24 }
                    verticalAlignment: TextInput.AlignVCenter
                    color: raiz.c.texto; font.pixelSize: 17; clip: true
                    focus: true
                    Component.onCompleted: forceActiveFocus()
                    onTextChanged: rejilla.currentIndex = 0
                    onAccepted: raiz.hacer("open", raiz.vistas[rejilla.currentIndex], true)
                    Keys.onEscapePressed: menu.app ? menu.app = null : raiz.cerrar()
                    Keys.onUpPressed: rejilla.moveCurrentIndexUp()
                    Keys.onDownPressed: rejilla.moveCurrentIndexDown()
                    Keys.onLeftPressed: e => { if (text) e.accepted = false; else rejilla.moveCurrentIndexLeft(); }
                    Keys.onRightPressed: e => { if (text) e.accepted = false; else rejilla.moveCurrentIndexRight(); }
                    Keys.onMenuPressed: { const i = rejilla.currentItem; if (i) { const p = i.mapToItem(null, 90, 90); menu.mostrar(raiz.vistas[rejilla.currentIndex], p.x, p.y); } }
                    Text { visible: !busca.text; anchors.verticalCenter: parent.verticalCenter; text: raiz.dos("Buscar aplicaciones…", "Search apps…"); color: raiz.c.texto; opacity: 0.5; font: busca.font }
                }
            }
            Row {
                anchors.horizontalCenter: parent.horizontalCenter
                spacing: 8
                Repeater {
                    model: [
                        {id: "", t: raiz.dos("Todas", "All")},
                        {id: "juegos", t: raiz.dos("Juegos", "Games")},
                        {id: "internet", t: "Internet"},
                        {id: "multimedia", t: raiz.dos("Multimedia", "Media")},
                        {id: "desarrollo", t: raiz.dos("Desarrollo", "Development")},
                        {id: "oficina", t: raiz.dos("Oficina", "Office")},
                        {id: "sistema", t: raiz.dos("Sistema", "System")}
                    ]
                    Rectangle {
                        id: pastilla
                        required property var modelData
                        readonly property bool activa: raiz.grupo === modelData.id
                        width: rotulo.implicitWidth + 30; height: 34; radius: 17
                        color: activa ? raiz.c.acento : ver.hovered ? Qt.lighter(raiz.c.panel, 1.3) : raiz.c.panel
                        Accessible.role: Accessible.Button
                        Accessible.name: modelData.t
                        Text { id: rotulo; anchors.centerIn: parent; text: pastilla.modelData.t; color: pastilla.activa ? raiz.c.fondo : raiz.c.texto; font.pixelSize: 13; font.weight: Font.DemiBold }
                        HoverHandler { id: ver }
                        TapHandler { onTapped: { raiz.grupo = pastilla.modelData.id; rejilla.currentIndex = 0; busca.forceActiveFocus(); } }
                    }
                }
            }
        }
        GridView {
            id: rejilla
            readonly property int columnas: Math.max(3, Math.min(9, Math.floor((ventana.width * 0.84) / 190)))
            anchors { top: cabeza.bottom; topMargin: 28; bottom: pie.top; bottomMargin: 12; horizontalCenter: parent.horizontalCenter }
            width: columnas * cellWidth
            cellWidth: 190; cellHeight: 156
            clip: true
            model: raiz.vistas
            boundsBehavior: Flickable.StopAtBounds
            // Cada paso mueve lo suyo en el acto: las ruedas de giro libre mandan cientos de pasos
            // pequeños por segundo y el desplazamiento animado de Qt se ahoga con ellos.
            WheelHandler {
                acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
                onWheel: e => {
                    rejilla.cancelFlick();
                    const paso = e.pixelDelta.y || e.angleDelta.y / 120 * rejilla.cellHeight;
                    const tope = Math.max(0, rejilla.contentHeight - rejilla.height);
                    rejilla.contentY = Math.max(0, Math.min(tope, rejilla.contentY - paso));
                }
            }
            ScrollBar.vertical: ScrollBar { policy: rejilla.contentHeight > rejilla.height ? ScrollBar.AlwaysOn : ScrollBar.AlwaysOff }
            delegate: Item {
                id: hueco
                required property var modelData
                required property int index
                width: rejilla.cellWidth; height: rejilla.cellHeight
                Rectangle {
                    anchors { fill: parent; margins: 6 }
                    radius: 18
                    color: raton.containsMouse ? Qt.alpha(raiz.c.acento, 0.22) : hueco.GridView.isCurrentItem ? Qt.alpha(raiz.c.acento, 0.13) : "transparent"
                    border.width: hueco.GridView.isCurrentItem ? 1 : 0
                    border.color: raiz.c.acento
                    Image {
                        anchors.horizontalCenter: parent.horizontalCenter
                        y: 16; width: 64; height: 64
                        sourceSize: Qt.size(128, 128)
                        fillMode: Image.PreserveAspectFit
                        asynchronous: true
                        source: {
                            const i = hueco.modelData.icono;
                            return i.startsWith("/") ? "file://" + encodeURI(i).replace(/#/g, "%23").replace(/\?/g, "%3F") : Quickshell.iconPath(i, "application-x-executable");
                        }
                    }
                    Text {
                        visible: hueco.modelData.favorita
                        anchors { right: parent.right; top: parent.top; margins: 10 }
                        text: "★"; color: raiz.c.acento; font.pixelSize: 14
                    }
                    Text {
                        anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: 8 }
                        height: 42
                        text: hueco.modelData.nombre
                        textFormat: Text.PlainText
                        horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter
                        wrapMode: Text.Wrap; maximumLineCount: 2; elide: Text.ElideRight
                        color: raiz.c.texto; font.pixelSize: 14
                    }
                    Accessible.role: Accessible.Button
                    Accessible.name: hueco.modelData.nombre
                    MouseArea {
                        id: raton
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        acceptedButtons: Qt.LeftButton | Qt.RightButton
                        onClicked: m => {
                            rejilla.currentIndex = hueco.index;
                            if (m.button === Qt.RightButton) {
                                const p = mapToItem(null, m.x, m.y);
                                menu.mostrar(hueco.modelData, p.x, p.y);
                            } else raiz.hacer("open", hueco.modelData, true);
                        }
                    }
                }
            }
        }
        Text {
            id: pie
            anchors { bottom: parent.bottom; bottomMargin: 22; horizontalCenter: parent.horizontalCenter }
            text: raiz.error || (raiz.vistas.length ? raiz.dos("Clic para abrir · botón derecho para más opciones", "Click to open · right click for more options") : raiz.dos("No hay nada con ese nombre", "Nothing matches"))
            color: raiz.error ? "#ff8a80" : raiz.c.texto
            opacity: 0.7; font.pixelSize: 13
        }

        // ---- Menú de una aplicación ----
        MouseArea {
            anchors.fill: parent
            visible: menu.app !== null
            acceptedButtons: Qt.LeftButton | Qt.RightButton
            onClicked: menu.app = null
        }
        Rectangle {
            id: menu
            property var app: null
            property bool quitar: false
            property string aviso: ""
            function mostrar(a: var, px: real, py: real): void {
                if (!a) return;
                quitar = false;
                aviso = "";
                app = a;
                mirar();
                x = Math.max(8, Math.min(px, ventana.width - width - 8));
                y = Math.max(8, Math.min(py, ventana.height - 330));
            }
            // Vive aquí y no en el botón: al cambiar las opciones, el botón pulsado desaparece a mitad.
            function elegir(id: string): void {
                const a = app;
                if (id === "quitar") {
                    menu.quitar = true;
                    if (!menu.aviso) menu.mirar();
                    return;
                }
                menu.app = null;
                if (id === "no") return;
                if (id === "si") raiz.hacer("uninstall", a, true);
                else raiz.hacer(id, a, id === "open" || id === "where");
                busca.forceActiveFocus();
            }
            // Se averigua al abrir el menú, para que al pulsar Desinstalar ya se sepa.
            function mirar(): void {
                if (!app || origen.running) return;
                origen.para = app.ruta;
                origen.command = [raiz.gea, "apps", "origin", app.ruta];
                origen.running = true;
            }
            Process {
                id: origen
                property string para: ""
                stdout: StdioCollector { onStreamFinished: if (menu.app && origen.para === menu.app.ruta) menu.aviso = text.trim() }
                onExited: if (menu.app && origen.para !== menu.app.ruta) menu.mirar()
            }
            visible: app !== null
            width: 290; height: opciones.implicitHeight + 16
            radius: 16
            color: raiz.c.panel
            border.color: Qt.alpha(raiz.c.acento, 0.6)
            MouseArea { anchors.fill: parent; acceptedButtons: Qt.LeftButton | Qt.RightButton }
            Column {
                id: opciones
                x: 8; y: 8; width: parent.width - 16
                Text {
                    width: parent.width; leftPadding: 12; rightPadding: 12; topPadding: 6; bottomPadding: 8
                    text: menu.app ? (menu.quitar ? raiz.dos("¿Desinstalar ", "Uninstall ") + menu.app.nombre + "?" : menu.app.nombre) : ""
                    textFormat: Text.PlainText; elide: Text.ElideRight
                    color: raiz.c.acento; font.pixelSize: 13; font.weight: Font.DemiBold
                }
                Text {
                    visible: menu.quitar
                    width: parent.width; leftPadding: 12; rightPadding: 12; bottomPadding: 10
                    text: menu.aviso || raiz.dos("Mirando cómo se instaló…", "Checking how it was installed…")
                    textFormat: Text.PlainText; wrapMode: Text.Wrap
                    color: raiz.c.texto; opacity: 0.85; font.pixelSize: 12
                }
                Repeater {
                    model: !menu.app ? [] : menu.quitar ? [
                        {id: "no", t: raiz.dos("Cancelar", "Cancel")}
                    ].concat(menu.aviso ? [{id: "si", t: raiz.dos("Sí, continuar", "Yes, continue"), rojo: true}] : []) : [
                        {id: "open", t: raiz.dos("Abrir", "Open")},
                        {id: menu.app.anclada ? "unpin" : "pin", t: menu.app.anclada ? raiz.dos("Quitar del escritorio", "Remove from desktop") : raiz.dos("Anclar al escritorio", "Pin to desktop")},
                        {id: "favorite", t: menu.app.favorita ? raiz.dos("Quitar de favoritas", "Remove from favorites") : raiz.dos("Poner la primera (favorita)", "Keep first (favorite)")},
                        {id: "where", t: raiz.dos("Abrir ubicación", "Open location")},
                        {id: "hide", t: raiz.dos("Ocultar de este menú", "Hide from this menu")},
                        {id: "quitar", t: raiz.dos("Desinstalar…", "Uninstall…"), rojo: true}
                    ]
                    Rectangle {
                        id: linea
                        required property var modelData
                        width: opciones.width; height: 36; radius: 10
                        color: encima.containsMouse ? Qt.alpha(raiz.c.acento, 0.2) : "transparent"
                        Accessible.role: Accessible.MenuItem
                        Accessible.name: modelData.t
                        Text { x: 12; anchors.verticalCenter: parent.verticalCenter; text: linea.modelData.t; color: linea.modelData.rojo ? "#ff8a80" : raiz.c.texto; font.pixelSize: 14 }
                        MouseArea {
                            id: encima
                            anchors.fill: parent
                            hoverEnabled: true
                            onClicked: menu.elegir(linea.modelData.id)
                        }
                    }
                }
            }
        }
    }
}
