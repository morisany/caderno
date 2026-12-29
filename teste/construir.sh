set -e
mkdir -p apks
cd app
python3 ../teste/instrumentar.py
export ANDROID_NDK_ROOT="$ANDROID_NDK_LATEST_HOME"
export CARGO_PROFILE_RELEASE_LTO=false CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16
keytool -genkeypair -keystore teste.keystore -storepass android -keypass android -alias androiddebugkey -keyalg RSA -validity 10000 -dname "CN=Teste"
construir() {
  cargo apk build --release --target x86_64-linux-android --lib
  cp "$(find target -name caderno.apk -newer teste.keystore | head -1)" "../apks/$1.apk"
  find target -name caderno.apk -delete
}
construir novo
sed -i '/cache-rendering-hint: true;/d' ui/app.slint
construir semcache
git checkout c20267e -- src ui
construir antigo
ls -la ../apks
