# Participar en Gea · Contributing to Gea

Todo entra por revisión: nada se publica hasta que pilahito lo aprueba.
Everything is reviewed: nothing ships until pilahito approves it.

## Proponer un tema o shell · Suggest a theme or shell

Lo más fácil es abrir una propuesta (*Issues → New issue → Proponer un tema*). Si prefieres hacerlo
tú, añade la ficha a `assets/catalogo.json` y abre un pull request.

The easy way is opening an issue with the form. Or add the entry to `assets/catalogo.json` yourself
and open a pull request.

```json
{
  "id": "mi-shell",
  "nombre": "Mi Shell",
  "repo": "usuario/mi-shell",
  "motor": "Quickshell",
  "compositores": ["Hyprland"],
  "notas": ""
}
```

Pruébalo antes con / Try it first with `gea demo <carpeta>`.

## Traducir · Translate

Cada idioma es un archivo en `assets/idiomas/` (`ur`, `id`, `zh`, `ja`, `ru`). Las claves están en
`src/idioma.rs`; lo que falte se ve en inglés. Las traducciones actuales están hechas con IA y
necesitan el repaso de alguien que hable el idioma.

Each language is one file in `assets/idiomas/`. Keys are listed in `src/idioma.rs`; anything missing
is shown in English. Current translations were made with AI and need a native speaker's review.

## Antes de enviar · Before sending

```sh
cargo fmt --all && cargo clippy --all-targets -- -D warnings && cargo test --lib
```

La misma comprobación se ejecuta sola en cada pull request. The same checks run on every pull request.
