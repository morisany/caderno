# Caderno

App de notas em Markdown para Android, feito em Rust + Slint.

## Recursos
- Abre um **cofre**: uma pasta com arquivos `.md` e subpastas, como no Obsidian
- Ler, editar, renomear e criar notas e pastas
- Pastas em árvore: tocar abre ou fecha a pasta ali mesmo; "+ Nota" e "+ Pasta" criam
  dentro da última pasta aberta
- Deslizar para a direita abre as tags (comece um pouco longe da borda, que é o
  gesto de voltar do Android)
- Excluir move a nota para `.trash` dentro do cofre
- Tags `#tag` e da propriedade `tags`; `[[links]]`; tarefas marcáveis
- Fórmulas LaTeX (`$...$` no meio do texto e `$$...$$` em bloco)
- Imagens do cofre (`![[foto.png|300]]` e `![](caminho.png)`), e botão **+ Imagem**
  no editor, que copia a foto para o cofre e insere o link
- Se a nota mudar fora do app enquanto aberta, seu texto vai para uma cópia "(conflito)"

Exige Android 11+ e a permissão "Acesso a todos os arquivos". O cofre precisa estar
no armazenamento do aparelho (não na pasta privada do Obsidian).

A imagem inserida vai para a pasta de anexos configurada no Obsidian ou, sem essa
configuração, para a pasta da própria nota.

Limites: tabelas aparecem como texto, imagens da internet e outros anexos (PDF, áudio)
não são exibidos, o editor mostra o Markdown puro e renomear uma nota não atualiza
os links que apontam para ela.

## Créditos
Fonte Caderno Sans: derivada da Source Sans 3 (SIL OFL, veja `ui/fonts/OFL.txt`), com
símbolos da DejaVu Sans (veja `ui/fonts/LICENCA-DejaVu.txt`).
Fórmulas desenhadas com [RaTeX](https://crates.io/crates/ratex-render).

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
