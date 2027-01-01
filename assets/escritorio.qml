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
            // Solo los iconos reciben el ratón: el resto del fondo sigue siendo del tema.
            mask: Region {
                item: rejilla
            }
            Flow {
                id: rejilla
                x: 16
                y: Math.min(raiz.margen, parent.height - 130)
                height: parent.height - y - 16
                width: Math.max(1, childrenRect.width)
                flow: Flow.TopToBottom
                spacing: 8
                Repeater {
                    model: raiz.iconos
                    Rectangle {
                        required property var modelData
                        width: 116
                        height: 104
                        radius: 10
                        color: zona.containsMouse || ventana.elegido === modelData.ruta ? "#40ffffff" : "transparent"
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
                            anchors.fill: parent
                            hoverEnabled: true
                            acceptedButtons: Qt.LeftButton | Qt.RightButton
                            onClicked: mouse => {
                                ventana.elegido = modelData.ruta;
                                if (mouse.button === Qt.RightButton) {
                                    const p = mapToItem(null, mouse.x, mouse.y);
                                    menu.abrir(modelData, p.x, p.y);
                                }
                            }
                            onDoubleClicked: {
                                ventana.elegido = "";
                                Quickshell.execDetached(["gio", modelData.lanzar ? "launch" : "open", modelData.ruta]);
                            }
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
                    raiz.cambiar(modo === "nueva" ? [raiz.gea, "desktop", "mkdir", n] : [raiz.gea, "desktop", "rename", icono.ruta, n]);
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
                            text: menu.modo === "nueva" ? raiz.dos("Nombre de la carpeta", "Folder name") : menu.modo === "nombre" ? raiz.dos("Nuevo nombre", "New name") : menu.icono ? menu.icono.nombre : ""
                            textFormat: Text.PlainText
                            elide: Text.ElideRight
                            color: "#b0ffffff"
                            font.pixelSize: 12
                        }
                        Repeater {
                            model: menu.modo ? [] : [
                                {id: "abrir", t: raiz.dos("Abrir", "Open")},
                                {id: "nombre", t: raiz.dos("Cambiar nombre", "Rename")},
                                {id: "nueva", t: raiz.dos("Nueva carpeta", "New folder")},
                                {id: "carpeta", t: raiz.dos("Abrir la carpeta Escritorio", "Open the Desktop folder")},
                                {id: "papelera", t: raiz.dos("Mover a la papelera", "Move to trash")}
                            ]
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
                                    color: parent.modelData.id === "papelera" ? "#ff8a80" : "white"
                                    font.pixelSize: 13
                                }
                                MouseArea {
                                    id: sobre
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    onClicked: {
                                        const i = menu.icono, id = parent.modelData.id;
                                        if (id === "nombre" || id === "nueva") {
                                            menu.modo = id;
                                            campo.text = id === "nombre" ? i.nombre : "";
                                            campo.selectAll();
                                            campo.forceActiveFocus();
                                            return;
                                        }
                                        if (id === "abrir") Quickshell.execDetached(["gio", i.lanzar ? "launch" : "open", i.ruta]);
                                        else if (id === "carpeta") Quickshell.execDetached(["gio", "open", i.ruta.replace(/\/[^/]*$/, "")]);
                                        else raiz.cambiar(["gio", "trash", i.ruta]);
                                        menu.visible = false;
                                    }
                                }
                            }
                        }
                        Rectangle {
                            visible: menu.modo !== ""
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
