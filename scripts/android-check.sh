#!/usr/bin/env bash
set -u
apk="$(ls *.apk | head -1)"
adb install -r "$apk"
adb shell monkey -p app.functor.desktop -c android.intent.category.LAUNCHER 1
found=1
for i in $(seq 1 12); do
  sleep 10
  adb exec-out screencap -p > android-start.png
  tesseract android-start.png ocr > /dev/null 2>&1
  if grep -qiE "first Functor|Symbols are built" ocr.txt; then found=0; break; fi
done
echo "--- text on the screen"
cat ocr.txt
pid="$(adb shell pidof app.functor.desktop | tr -d '\r')"
echo "--- app pid: ${pid:-none}"
if [ -n "$pid" ]; then adb logcat -d --pid="$pid" | tail -120; fi
adb logcat -d | grep -E "AndroidRuntime|FATAL|panicked" | tail -40
exit $found
