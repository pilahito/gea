// Iconos del escritorio de Gea. Se vuelve a crear: no lo edites.
import QtQuick
import Quickshell
import Quickshell.Io
import Quickshell.Wayland

ShellRoot {
    id: raiz
    property var iconos: []
    readonly property string gea: Quickshell.env("GEA_BINARIO")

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
                y: 16
                height: Math.min(parent.height - 32, implicitHeight > 0 ? parent.height - 32 : 0)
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
                            onClicked: ventana.elegido = modelData.ruta
                            onDoubleClicked: {
                                ventana.elegido = "";
                                Quickshell.execDetached(["gio", modelData.lanzar ? "launch" : "open", modelData.ruta]);
                            }
                        }
                    }
                }
            }
        }
    }
}
