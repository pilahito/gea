# Permiso de Polkit para la pantalla de inicio

Gea nunca usa `sudo`. Para cambiar la pantalla de inicio, Gea llama a este ayudante con `pkexec`, y Polkit te pide la contraseña en su diálogo. Gea no la ve ni la guarda.

Instálalo una sola vez, tú, desde tu terminal:

```
sudo install -Dm755 polkit/gea-aplicar-pantalla-inicio /usr/lib/gea/gea-aplicar-pantalla-inicio
sudo install -Dm644 polkit/io.pilahito.gea.policy /usr/share/polkit-1/actions/io.pilahito.gea.policy
```

Para quitarlo:

```
sudo rm /usr/lib/gea/gea-aplicar-pantalla-inicio /usr/share/polkit-1/actions/io.pilahito.gea.policy
```

Qué hace el ayudante:
- Solo acepta carpetas dentro de `~/.local/share/gea/repos/`.
- Rechaza carpetas con enlaces simbólicos.
- Antes de copiar, guarda `/etc/greetd` en `/etc/greetd.gea-copia-<fecha>`.
- Solo escribe en `/etc/greetd`.
