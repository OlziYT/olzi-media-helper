Unicode true
!include "MUI2.nsh"
!define MUI_ICON "olzi.ico"
!define MUI_UNICON "olzi.ico"
!include "FileFunc.nsh"
!ifdef LOCAL_PREVIEW
  !define APP_NAME "olzi Media Helper Preview"
  !define SCHEME "olzi-media-preview"
  !define LAUNCH "--desktop-preview"
  !define FROM_PAGE "--from-preview-page"
  !define BACKGROUND "--background-preview"
  !define SETTINGS "--settings-preview"
  !define PREFS "Software\olzi\MediaHelperPreview"
!else
  !define APP_NAME "olzi Media Helper"
  !define SCHEME "olzi-media"
  !define LAUNCH "--desktop"
  !define FROM_PAGE "--desktop"
  !define BACKGROUND "--background"
  !define SETTINGS "--settings"
  !define PREFS "Software\olzi\MediaHelper"
!endif
!define RUN_KEY "Software\Microsoft\Windows\CurrentVersion\Run"
!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP_NAME}"
Name "${APP_NAME}"
OutFile "${PACKAGE_OUTPUT}"
InstallDir "$LOCALAPPDATA\Programs\${APP_NAME}"
RequestExecutionLevel user
ShowInstDetails nevershow
BrandingText "olzi Super Duper Tool Box  ·  ${PACKAGE_VERSION}"
Var Automatic
Var Params

!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\olzi-media-helper.exe"
!define MUI_FINISHPAGE_RUN_PARAMETERS "${BACKGROUND}"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "French"
!insertmacro MUI_LANGUAGE "Spanish"
!insertmacro MUI_LANGUAGE "Portuguese"
!insertmacro MUI_LANGUAGE "Indonesian"
!insertmacro MUI_LANGUAGE "Italian"
!insertmacro MUI_LANGUAGE "German"

LangString Busy ${LANG_ENGLISH} "Quit the companion from the notification area and try again."
LangString Busy ${LANG_FRENCH} "Quittez le compagnon depuis son icône près de l’horloge, puis réessayez."
LangString Busy ${LANG_SPANISH} "Cierra el asistente desde el área de notificación e inténtalo de nuevo."
LangString Busy ${LANG_PORTUGUESE} "Feche o assistente na área de notificação e tente novamente."
LangString Busy ${LANG_INDONESIAN} "Tutup aplikasi dari area notifikasi dan coba lagi."
LangString Busy ${LANG_ITALIAN} "Chiudi l’assistente dall’area di notifica e riprova."
LangString Busy ${LANG_GERMAN} "Beende den Helfer im Infobereich und versuche es erneut."

Function .onInit
  StrCpy $Automatic 0
  ${GetParameters} $Params
  ClearErrors
  ${GetOptions} $Params "/UPDATE" $0
  ${IfNot} ${Errors}
    StrCpy $Automatic 1
  ${EndIf}
  ClearErrors
FunctionEnd

Section
  SetShellVarContext current
  SetOutPath "$INSTDIR"
  StrCpy $1 0
  waitForExit:
    IfFileExists "$INSTDIR\olzi-media-helper.exe" 0 unlocked
    ClearErrors
    FileOpen $0 "$INSTDIR\olzi-media-helper.exe" a
    IfErrors locked
    FileClose $0
    Goto unlocked
  locked:
    IntOp $1 $1 + 1
    Sleep 250
    IntCmp $1 80 giveUp waitForExit giveUp
  giveUp:
    StrCpy $1 0
    MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "$(Busy)" /SD IDCANCEL IDRETRY waitForExit
    SetErrorLevel 1
    Abort
  unlocked:
  File "${PACKAGE_PAYLOAD}\olzi-media-helper.exe"
  File "${PACKAGE_PAYLOAD}\runtime-lock.json"
  SetOutPath "$INSTDIR\engines"
  File "${PACKAGE_PAYLOAD}\engines\yt-dlp.exe"
  File "${PACKAGE_PAYLOAD}\engines\deno.exe"
  File "${PACKAGE_PAYLOAD}\engines\ffmpeg.exe"
  File "${PACKAGE_PAYLOAD}\engines\ffprobe.exe"
  SetOutPath "$INSTDIR"
  WriteRegStr HKCU "Software\Classes\${SCHEME}" "" "URL:${APP_NAME}"
  WriteRegStr HKCU "Software\Classes\${SCHEME}" "URL Protocol" ""
  WriteRegStr HKCU "Software\Classes\${SCHEME}\shell\open\command" "" '"$INSTDIR\olzi-media-helper.exe" ${FROM_PAGE}'
  CreateShortCut "$SMPROGRAMS\${APP_NAME}.lnk" "$INSTDIR\olzi-media-helper.exe" "${LAUNCH}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayIcon" "$INSTDIR\olzi-media-helper.exe"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayName" "${APP_NAME}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayVersion" "${PACKAGE_VERSION}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" '$\"$INSTDIR\uninstall.exe$\"'
  FileOpen $0 "$INSTDIR\version.txt" w
  FileWrite $0 "${PACKAGE_VERSION}"
  FileClose $0
  ${If} $Automatic == 1
    Exec '"$INSTDIR\olzi-media-helper.exe" ${BACKGROUND}'
  ${ElseIfNot} ${Silent}
    ExecWait '"$INSTDIR\olzi-media-helper.exe" ${SETTINGS}'
  ${EndIf}
SectionEnd

Section Uninstall
  SetShellVarContext current
  waitForClose:
  IfFileExists "$INSTDIR\olzi-media-helper.exe" 0 removeFiles
  ClearErrors
  FileOpen $0 "$INSTDIR\olzi-media-helper.exe" a
  IfErrors stillRunning
  FileClose $0
  Goto removeFiles
  stillRunning:
    MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "$(Busy)" /SD IDCANCEL IDRETRY waitForClose
    SetErrorLevel 1
    Abort
  removeFiles:
  DeleteRegKey HKCU "Software\Classes\${SCHEME}"
  DeleteRegKey HKCU "${UNINSTALL_KEY}"
  DeleteRegKey HKCU "${PREFS}"
  DeleteRegValue HKCU "${RUN_KEY}" "${APP_NAME}"
  Delete "$SMPROGRAMS\${APP_NAME}.lnk"
  Delete "$SMPROGRAMS\${APP_NAME} - Préférences du compagnon.lnk"
  Delete "$SMPROGRAMS\${APP_NAME} - Companion preferences.lnk"
  Delete "$INSTDIR\engines\yt-dlp.exe"
  Delete "$INSTDIR\engines\deno.exe"
  Delete "$INSTDIR\engines\ffmpeg.exe"
  Delete "$INSTDIR\engines\ffprobe.exe"
  RMDir "$INSTDIR\engines"
  Delete "$INSTDIR\runtime-lock.json"
  Delete "$INSTDIR\version.txt"
  Delete "$INSTDIR\olzi-media-settings.exe"
  Delete "$INSTDIR\olzi-media-helper.exe"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
SectionEnd
