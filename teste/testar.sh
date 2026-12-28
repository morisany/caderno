set -x
P=app.caderno.notas
shot() {
  set +x
  adb exec-out screencap -p > "$1.png"
  convert "$1.png" -resize 324x -quality 70 "$1.jpg"
  echo "BEGINSHOT $1"; base64 -w 200 "$1.jpg"; echo "ENDSHOT $1"
  set -x
}
# Atualização por cima da versão que já está no celular.
adb install antigo/caderno.apk
adb install -r novo/caderno.apk
sleep 15
adb shell appops set --uid $P MANAGE_EXTERNAL_STORAGE allow
adb shell appops set $P MANAGE_EXTERNAL_STORAGE allow
adb shell appops get $P MANAGE_EXTERNAL_STORAGE
adb shell mkdir -p /sdcard/Cofre /sdcard/DCIM
convert -size 640x360 gradient:'#6f9fc0'-'#2f4a5c' foto.png
convert -size 640x360 gradient:'#c9a45c'-'#6b5328' camera.png
adb push foto.png "/sdcard/Cofre/Pasted image 2026.png"
adb push camera.png /sdcard/DCIM/camera.png
adb push teste/Matematica.md /sdcard/Cofre/Matematica.md
adb root; adb wait-for-device; sleep 3
adb shell "U=\$(stat -c %u /data/data/$P); mkdir -p /data/data/$P/files; echo -n /storage/emulated/0/Cofre > /data/data/$P/files/cofre.txt; chown -R \$U:\$U /data/data/$P/files; restorecon -R /data/data/$P"
adb logcat -c
adb shell am start -W -n $P/android.app.NativeActivity
sleep 25
shot lista
adb shell input tap 540 430
sleep 12
shot nota
adb shell input swipe 540 1900 540 900 150
sleep 8
shot rolada
adb shell input tap 975 188
sleep 8
shot editor
adb shell input tap 675 188
sleep 12
shot galeria
adb shell input tap 190 440
sleep 8
shot inserida
adb shell cat /sdcard/Cofre/Matematica.md
adb shell ls -la /sdcard/Cofre
adb shell pidof $P || echo "APP NAO ESTA RODANDO"
adb logcat -d | grep -i -E 'caderno|AndroidRuntime|RustPanic|panicked|FATAL|DEBUG   ' | tail -60
