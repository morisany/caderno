# Caderno

App de notas em Markdown para Android, feito em Rust + Slint.

## Recursos
- Lista em folhas de caderno, gaveta de tags (`#tag` no texto)
- Editor com salvamento automático e visualização de Markdown
- Tarefas `- [ ]` marcáveis com um toque
- Notas guardadas como arquivos `.md` no armazenamento interno do app

Markdown suportado: títulos 1–3, negrito, itálico, código, links, listas simples,
tarefas, citações, blocos de código e linha horizontal. Tabelas e imagens não.

## Gerar o APK pelo GitHub
Envie esta pasta (incluindo `.github`) para um repositório. Na aba **Actions**,
abra a execução **APK** e baixe `caderno-apk` (ARM de 64 bits).

## Gerar no computador
Com JDK 17, Android SDK e NDK (`ANDROID_HOME`, `ANDROID_NDK_ROOT`):

    rustup target add aarch64-linux-android
    cargo install cargo-apk
    keytool -genkeypair -keystore teste.keystore -storepass android -keypass android -alias androiddebugkey -keyalg RSA -validity 10000 -dname "CN=Teste"
    cargo apk run --release --lib

Testar no desktop: `cargo run`

## Atenção
- O APK do GitHub usa uma chave temporária: para instalar uma versão nova, desinstale a anterior.
- Desinstalar o app apaga as notas.
- Antes de publicar, confira os termos de licença do Slint.
