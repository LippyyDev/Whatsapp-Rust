; Installer RustWA (NSIS 3, Modern UI 2).
; Pemasangan per pengguna: tidak butuh hak administrator.
;
; Dibangun dengan, misalnya:
;   makensis /DVERSION=0.1.0 /DEXE_PATH=..\target\release\rustwa.exe installer\rustwa.nsi
;
; Parameter (semua opsional):
;   VERSION   versi, mis. 0.1.0 (harus berbentuk angka.angka.angka)
;   EXE_PATH  jalur rustwa.exe yang dikemas
;   OUT_FILE  nama berkas installer hasil

Unicode true
!include "MUI2.nsh"
!include "LogicLib.nsh"

!ifndef VERSION
  !define VERSION "0.0.0"
!endif
!ifndef EXE_PATH
  !define EXE_PATH "..\target\release\rustwa.exe"
!endif
!ifndef OUT_FILE
  !define OUT_FILE "RustWA-Setup-${VERSION}.exe"
!endif

!define NAMA_APP "RustWA"
!define KUNCI_HAPUS "Software\Microsoft\Windows\CurrentVersion\Uninstall\${NAMA_APP}"
!define KUNCI_APP "Software\${NAMA_APP}"

Name "${NAMA_APP}"
OutFile "${OUT_FILE}"
InstallDir "$LOCALAPPDATA\Programs\${NAMA_APP}"
InstallDirRegKey HKCU "${KUNCI_APP}" "InstallDir"
RequestExecutionLevel user
SetCompressor /SOLID lzma
BrandingText "${NAMA_APP} ${VERSION}"
ShowInstDetails nevershow
ShowUninstDetails nevershow

!define MUI_ICON "..\assets\icon.ico"
!define MUI_UNICON "..\assets\icon.ico"
!define MUI_ABORTWARNING

; Halaman peringatan yang harus disetujui (teks ASCII agar aman di NSIS).
!define MUI_LICENSEPAGE_CHECKBOX
!define MUI_LICENSEPAGE_CHECKBOX_TEXT "Saya sudah membaca dan memahami risikonya"
!define MUI_PAGE_HEADER_TEXT "Peringatan penting"
!define MUI_PAGE_HEADER_SUBTEXT "RustWA adalah klien tidak resmi. Baca dulu sebelum memasang."

!define MUI_FINISHPAGE_RUN "$INSTDIR\rustwa.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Jalankan RustWA sekarang"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "peringatan.txt"
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "Indonesian"

; Info versi pada berkas installer (harus setelah bahasa didefinisikan).
VIProductVersion "${VERSION}.0"
VIAddVersionKey /LANG=${LANG_INDONESIAN} "ProductName" "${NAMA_APP}"
VIAddVersionKey /LANG=${LANG_INDONESIAN} "FileDescription" "Pemasang ${NAMA_APP} (klien WhatsApp tidak resmi, proyek belajar)"
VIAddVersionKey /LANG=${LANG_INDONESIAN} "FileVersion" "${VERSION}"
VIAddVersionKey /LANG=${LANG_INDONESIAN} "ProductVersion" "${VERSION}"
VIAddVersionKey /LANG=${LANG_INDONESIAN} "LegalCopyright" "Proyek belajar, tidak berafiliasi dengan WhatsApp atau Meta"

Section "RustWA (wajib)" SecApp
  ; Versi lama bernama "Obrolan": copot programnya secara senyap (datanya
  ; tetap; RustWA memindahkannya sendiri saat pertama kali dibuka).
  IfFileExists "$LOCALAPPDATA\Programs\Obrolan\Uninstall.exe" 0 +3
    ExecWait '"$LOCALAPPDATA\Programs\Obrolan\Uninstall.exe" /S _?=$LOCALAPPDATA\Programs\Obrolan'
    RMDir /r "$LOCALAPPDATA\Programs\Obrolan"
  SectionIn RO
  SetOutPath "$INSTDIR"
  ; Bila RustWA sedang berjalan, berkasnya terkunci: NSIS akan menawarkan
  ; Ulangi/Abaikan/Batal, jadi tutup aplikasinya lalu pilih Ulangi.
  File "${EXE_PATH}"
  WriteUninstaller "$INSTDIR\Uninstall.exe"

  CreateShortcut "$SMPROGRAMS\${NAMA_APP}.lnk" "$INSTDIR\rustwa.exe" "" "$INSTDIR\rustwa.exe" 0

  WriteRegStr HKCU "${KUNCI_APP}" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "${KUNCI_HAPUS}" "DisplayName" "${NAMA_APP}"
  WriteRegStr HKCU "${KUNCI_HAPUS}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${KUNCI_HAPUS}" "DisplayIcon" "$INSTDIR\rustwa.exe"
  WriteRegStr HKCU "${KUNCI_HAPUS}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${KUNCI_HAPUS}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "${KUNCI_HAPUS}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
  WriteRegDWORD HKCU "${KUNCI_HAPUS}" "NoModify" 1
  WriteRegDWORD HKCU "${KUNCI_HAPUS}" "NoRepair" 1
  SectionGetSize ${SecApp} $0
  WriteRegDWORD HKCU "${KUNCI_HAPUS}" "EstimatedSize" $0
SectionEnd

Section "Pintasan di Desktop" SecDesktop
  CreateShortcut "$DESKTOP\${NAMA_APP}.lnk" "$INSTDIR\rustwa.exe" "" "$INSTDIR\rustwa.exe" 0
SectionEnd

LangString DESC_SecApp ${LANG_INDONESIAN} "Program RustWA dan pintasan di menu Start."
LangString DESC_SecDesktop ${LANG_INDONESIAN} "Menambahkan pintasan RustWA di Desktop."
!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
  !insertmacro MUI_DESCRIPTION_TEXT ${SecApp} $(DESC_SecApp)
  !insertmacro MUI_DESCRIPTION_TEXT ${SecDesktop} $(DESC_SecDesktop)
!insertmacro MUI_FUNCTION_DESCRIPTION_END

Section "Uninstall"
  ; Hanya berkas milik kita yang dihapus; folder pemasangan dihapus bila kosong.
  Delete "$INSTDIR\rustwa.exe"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\${NAMA_APP}.lnk"
  Delete "$DESKTOP\${NAMA_APP}.lnk"
  DeleteRegKey HKCU "${KUNCI_HAPUS}"
  DeleteRegKey HKCU "${KUNCI_APP}"

  ; Data pengguna (sesi dan riwayat) TIDAK dihapus secara diam-diam.
  ; Pada pencopotan senyap (/S) datanya selalu dipertahankan.
  IfSilent data_dipertahankan
  StrCmp "$APPDATA" "" data_dipertahankan
  MessageBox MB_YESNO|MB_ICONQUESTION|MB_DEFBUTTON2 \
    "Hapus juga data RustWA (sesi akun dan riwayat pesan) di:$\r$\n$APPDATA\${NAMA_APP}$\r$\n$\r$\nSaran: sebelum mencopot, buka RustWA dan pakai Keluar (logout) agar perangkat ini juga dicabut dari akun WhatsApp Anda.$\r$\n$\r$\nHapus data sekarang?" \
    IDNO data_dipertahankan
  RMDir /r "$APPDATA\${NAMA_APP}"
  data_dipertahankan:
SectionEnd
