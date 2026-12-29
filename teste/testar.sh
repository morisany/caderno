P=app.caderno.notas
shot() {
  adb exec-out screencap -p > "$1.png"
  convert "$1.png" -resize 324x -quality 70 "$1.jpg"
  echo "BEGINSHOT $1"; base64 -w 200 "$1.jpg"; echo "ENDSHOT $1"
}
desliza() { adb shell input swipe "$1" "$2" "$3" "$4" "$5"; sleep "${6:-4}"; }
abrir() { adb shell am force-stop $P; sleep 2; adb shell am start -W -n $P/android.app.NativeActivity; sleep 25; }

mkdir -p Cofre/Escola Cofre/Trabalho
for i in $(seq -w 40 -1 1); do printf 'Texto da nota %s para rolar a lista, com uma frase um pouco mais longa para quebrar em varias linhas da folha e encher o cartao.\n#lista\n' "$i" > "Cofre/Nota $i.md"; touch -d "@$((1796000000 + (100 - 10#$i) * 60))" "Cofre/Nota $i.md"; done

preparar() {
  adb shell appops set --uid $P MANAGE_EXTERNAL_STORAGE allow
  adb shell appops set $P MANAGE_EXTERNAL_STORAGE allow
  adb shell am force-stop $P
  adb shell "U=\$(stat -c %u /data/data/$P); mkdir -p /data/data/$P/files; echo -n /storage/emulated/0/Cofre > /data/data/$P/files/cofre.txt; chown -R \$U:\$U /data/data/$P/files; restorecon -R /data/data/$P"
}

adb root; adb wait-for-device; sleep 5
adb push Cofre /sdcard/
# O emulador recém-ligado costuma abrir o aviso de "não está respondendo" por cima.
adb shell settings put global hide_error_dialogs 1
sleep 60
adb shell input keyevent KEYCODE_HOME
for volta in 1 2; do
  for v in antigo novo semcache; do
    adb uninstall $P > /dev/null 2>&1
    adb install apks/$v.apk
    preparar
    abrir
    adb logcat -G 4M
    adb logcat -c
    for i in 1 2 3; do desliza 540 1900 540 500 1500 2; done
    for i in 1 2 3; do desliza 540 500 540 1900 1500 2; done
    adb logcat -d -s MEDIR > $v-$volta.log
    echo "RESULTADO $v volta $volta: $(python3 teste/resumo.py $v-$volta.log)"
    desliza 540 1800 540 1300 100 5
    shot ${v}_impulso_$volta
    adb logcat -d | grep -i -E 'AndroidRuntime|panicked|FATAL' | tail -10
  done
done
