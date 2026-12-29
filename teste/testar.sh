P=app.caderno.notas
shot() {
  adb exec-out screencap -p > "$1.png"
  convert "$1.png" -resize 324x -quality 70 "$1.jpg"
  echo "BEGINSHOT $1"; base64 -w 200 "$1.jpg"; echo "ENDSHOT $1"
}
toque() { adb shell input tap "$1" "$2"; sleep "${3:-4}"; }
desliza() { adb shell input swipe "$1" "$2" "$3" "$4" "$5"; sleep "${6:-4}"; }
abrir() { adb shell am force-stop $P; sleep 2; adb shell am start -W -n $P/android.app.NativeActivity; sleep 25; }

# Cofre com pastas dentro de pastas e notas numeradas para medir a rolagem.
mkdir -p Cofre/Escola/Ciencias Cofre/Trabalho
echo "Movimento #escola" > Cofre/Escola/Aviso.md
echo "Celulas #escola" > Cofre/Escola/Ciencias/Biologia.md
for i in $(seq -w 40 -1 1); do printf 'Texto da nota %s para rolar a lista.\n#lista\n' "$i" > "Cofre/Nota $i.md"; touch -d "@$((1796000000 + (100 - 10#$i) * 60))" "Cofre/Nota $i.md"; done

preparar() {
  adb shell appops set --uid $P MANAGE_EXTERNAL_STORAGE allow
  adb shell appops set $P MANAGE_EXTERNAL_STORAGE allow
  adb shell am force-stop $P
  adb shell "U=\$(stat -c %u /data/data/$P); mkdir -p /data/data/$P/files; echo -n /storage/emulated/0/Cofre > /data/data/$P/files/cofre.txt; chown -R \$U:\$U /data/data/$P/files; restorecon -R /data/data/$P"
}

adb install antigo/caderno.apk
adb root; adb wait-for-device; sleep 5
adb push Cofre /sdcard/
preparar
adb logcat -c

# Rolagem da versão anterior, com e sem as animações do Android.
for escala in 1 0; do
  adb shell settings put global animator_duration_scale $escala
  abrir
  desliza 540 1800 540 1300 100 5
  shot antigo_rolagem_$escala
done

adb install -r novo/caderno.apk
preparar
for escala in 1 0; do
  adb shell settings put global animator_duration_scale $escala
  abrir
  desliza 540 1800 540 1300 100 5
  shot novo_rolagem_$escala
done
adb shell settings put global animator_duration_scale 1

# Gaveta: deslizar devagar, fechar, deslizar rápido.
abrir
shot lista
desliza 250 1000 900 1000 400
shot gaveta
desliza 900 1000 250 1000 400
shot fechada
desliza 300 700 800 720 60
shot gaveta_rapida
desliza 900 700 300 700 60

# Árvore: abrir Escola e Ciencias, fechar Escola.
toque 540 219
shot arvore1
toque 560 371
shot arvore2
toque 540 219
shot arvore3

# Teclado: sugestões e escrita em uma nota nova.
toque 975 2270 8
shot nova
toque 540 900 5
toque 430 2023 1; toque 110 1870 1; toque 217 1870 1; toque 110 1870 3
shot teclado
toque 540 2175 3
toque 430 2023 1; toque 110 1870 1; toque 217 1870 1; toque 110 1870 3
shot teclado2
toque 540 1575 3
shot sugestao
adb shell 'for f in /sdcard/Cofre/Sem*.md /sdcard/Cofre/Nova*.md; do [ -f "$f" ] && { echo "== $f"; cat "$f"; echo "<fim>"; }; done'
adb shell ls /sdcard/Cofre | head
adb shell pidof $P || echo "APP NAO ESTA RODANDO"
adb logcat -d | grep -i -E 'caderno|AndroidRuntime|RustPanic|panicked|FATAL|DEBUG   |UnsatisfiedLink' | tail -60
