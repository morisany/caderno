# Caderno

App de notas em Markdown para Android, feito em Rust + Slint.

## Recursos
- Abre um **cofre**: uma pasta com arquivos `.md` e subpastas, como no Obsidian
- Ler, editar, renomear e criar notas e pastas
- Excluir move a nota para `.trash` dentro do cofre
- Tags `#tag` e da propriedade `tags`; `[[links]]`; tarefas marcáveis
- Se a nota mudar fora do app enquanto aberta, seu texto vai para uma cópia "(conflito)"

Exige Android 11+ e a permissão "Acesso a todos os arquivos". O cofre precisa estar
no armazenamento do aparelho (não na pasta privada do Obsidian).

Limites: tabelas aparecem como texto, imagens e anexos não são exibidos, e renomear
uma nota não atualiza os links que apontam para ela.

## Baixar
O APK mais recente fica em [Releases](../../releases/latest).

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
- A chave de teste fica no cache do GitHub por tempo limitado. Se ela mudar, desinstale antes de atualizar (o cofre não é apagado).
- Antes de publicar, confira os termos de licença do Slint.
