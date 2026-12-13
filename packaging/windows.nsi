Unicode true
!include "MUI2.nsh"
ManifestDPIAware true
ManifestDPIAwareness PerMonitorV2,PerMonitor
!define MUI_ICON "olzi.ico"
!define MUI_UNICON "olzi.ico"
!include "FileFunc.nsh"
!include "nsDialogs.nsh"
!ifdef LOCAL_PREVIEW
  !define APP_NAME "olzi Media Helper Preview"
  !define SCHEME "olzi-media-preview"
  !define LAUNCH "--desktop-preview"
  !define FROM_PAGE "--from-preview-page"
  !define BACKGROUND "--background-preview"
  !define PREFS "Software\olzi\MediaHelperPreview"
!else
  !define APP_NAME "olzi Media Helper"
  !define SCHEME "olzi-media"
  !define LAUNCH "--desktop"
  !define FROM_PAGE "--from-page"
  !define BACKGROUND "--background"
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
Var Login
Var AutoUpdate
Var BetaUpdates
Var LoginBox
Var UpdateBox
Var ChannelList
Var ChannelInfo
Var Confirmed

Page custom PreferencesPage PreferencesLeave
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

!include "${PACKAGE_PAYLOAD}\options.nsh"

!ifdef ONLINE_SETUP
LangString Fetching ${LANG_ENGLISH} "Downloading and verifying yt-dlp, Deno and FFmpeg..."
LangString Fetching ${LANG_FRENCH} "Téléchargement et vérification de yt-dlp, Deno et FFmpeg…"
LangString Fetching ${LANG_SPANISH} "Descargando y verificando yt-dlp, Deno y FFmpeg…"
LangString Fetching ${LANG_PORTUGUESE} "A transferir e verificar yt-dlp, Deno e FFmpeg…"
LangString Fetching ${LANG_ITALIAN} "Download e verifica di yt-dlp, Deno e FFmpeg…"
LangString Fetching ${LANG_GERMAN} "yt-dlp, Deno und FFmpeg werden heruntergeladen und geprüft…"
LangString Fetching ${LANG_INDONESIAN} "Mengunduh dan memverifikasi yt-dlp, Deno dan FFmpeg…"
LangString Failed ${LANG_ENGLISH} "Could not download or verify the media engines."
LangString Failed ${LANG_FRENCH} "Impossible de télécharger ou de vérifier les moteurs multimédias."
LangString Failed ${LANG_SPANISH} "No se pudieron descargar o verificar los motores multimedia."
LangString Failed ${LANG_PORTUGUESE} "Não foi possível transferir ou verificar os motores multimédia."
LangString Failed ${LANG_ITALIAN} "Download o verifica dei motori multimediali non riusciti."
LangString Failed ${LANG_GERMAN} "Download oder Prüfung der Medienprogramme fehlgeschlagen."
LangString Failed ${LANG_INDONESIAN} "Gagal mengunduh atau memverifikasi mesin media."
!endif

Function ChannelChanged
  Pop $0
  SendMessage $ChannelList ${CB_GETCURSEL} 0 0 $0
  ${If} $0 == 1
    ${NSD_SetText} $ChannelInfo "$(Setup_betaHint)"
  ${Else}
    ${NSD_SetText} $ChannelInfo "$(Setup_stableHint)"
  ${EndIf}
FunctionEnd

Function PreferencesPage
  ${If} $Automatic == 1
    Abort
  ${EndIf}
  !insertmacro MUI_HEADER_TEXT "$(Setup_settings)" "$(Setup_setupHint)"
  nsDialogs::Create 1018
  Pop $0
  ${If} $0 == error
    SetErrorLevel 1
    Quit
  ${EndIf}

  ; Only a fresh interactive install starts with the defaults.
  StrCpy $Login 1
  StrCpy $AutoUpdate 1
  StrCpy $BetaUpdates 0
  ReadRegStr $0 HKCU "${UNINSTALL_KEY}" "DisplayVersion"
  ReadRegStr $1 HKCU "${RUN_KEY}" "${APP_NAME}"
  ${If} $0 != ""
  ${OrIf} ${FileExists} "$INSTDIR\olzi-media-helper.exe"
    StrCpy $Login 0
    ${If} $1 == '"$INSTDIR\olzi-media-helper.exe" ${BACKGROUND}'
      StrCpy $Login 1
    ${EndIf}
    ; Existing users without a preference previously had updates off.
    StrCpy $AutoUpdate 0
  ${EndIf}
  ReadRegDWORD $0 HKCU "${PREFS}" "AutoUpdate"
  ${If} $0 == "0"
  ${OrIf} $0 == "1"
    StrCpy $AutoUpdate $0
  ${EndIf}
  ReadRegDWORD $0 HKCU "${PREFS}" "BetaUpdates"
  ${If} $0 == "1"
    StrCpy $BetaUpdates 1
  ${EndIf}
  ClearErrors

  ${NSD_CreateCheckbox} 0 2u 100% 12u "$(Setup_login)"
  Pop $LoginBox
  ${NSD_SetState} $LoginBox $Login
  ${NSD_CreateLabel} 12u 16u 94% 22u "$(Setup_loginHint)"
  Pop $0
  ${NSD_CreateCheckbox} 0 43u 100% 12u "$(Setup_update)"
  Pop $UpdateBox
  !ifdef SIGNED_UPDATES
    ${NSD_SetState} $UpdateBox $AutoUpdate
    ${NSD_CreateLabel} 12u 57u 94% 22u "$(Setup_updateHint)"
  !else
    EnableWindow $UpdateBox 0
    ${NSD_CreateLabel} 12u 57u 94% 22u "$(Setup_unavailable)"
  !endif
  Pop $0

  ${NSD_CreateLabel} 0 85u 100% 11u "$(Setup_channel)"
  Pop $0
  ${NSD_CreateDropList} 0 98u 65% 48u ""
  Pop $ChannelList
  ${NSD_CB_AddString} $ChannelList "$(Setup_stable)"
  ${NSD_CB_AddString} $ChannelList "$(Setup_beta)"
  SendMessage $ChannelList ${CB_SETCURSEL} $BetaUpdates 0
  ${NSD_CreateLabel} 0 116u 100% 22u ""
  Pop $ChannelInfo
  ${NSD_OnChange} $ChannelList ChannelChanged
  Push $ChannelList
  Call ChannelChanged
  nsDialogs::Show
FunctionEnd

Function PreferencesLeave
  ${NSD_GetState} $LoginBox $Login
  ${NSD_GetState} $UpdateBox $AutoUpdate
  SendMessage $ChannelList ${CB_GETCURSEL} 0 0 $BetaUpdates
  ${If} $BetaUpdates != 0
  ${AndIf} $BetaUpdates != 1
    Abort
  ${EndIf}
  StrCpy $Confirmed 1
FunctionEnd

Function SavePreferences
  ; Silent updates and cancellation never reapply defaults.
  ${If} $Confirmed != 1
  ${OrIf} $Automatic == 1
    Return
  ${EndIf}
  ${If} $Login == 1
    WriteRegStr HKCU "${RUN_KEY}" "${APP_NAME}" '"$INSTDIR\olzi-media-helper.exe" ${BACKGROUND}'
  ${Else}
    ReadRegStr $0 HKCU "${RUN_KEY}" "${APP_NAME}"
    ${If} $0 == '"$INSTDIR\olzi-media-helper.exe" ${BACKGROUND}'
      DeleteRegValue HKCU "${RUN_KEY}" "${APP_NAME}"
    ${EndIf}
  ${EndIf}
  WriteRegDWORD HKCU "${PREFS}" "BetaUpdates" $BetaUpdates
  !ifdef SIGNED_UPDATES
    WriteRegDWORD HKCU "${PREFS}" "AutoUpdate" $AutoUpdate
  !endif
FunctionEnd

Function .onInit
  StrCpy $Confirmed 0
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
  !ifdef ONLINE_SETUP
  InitPluginsDir
  SetOutPath "$PLUGINSDIR"
  File "${PACKAGE_PAYLOAD}\olzi-media-helper.exe"
  DetailPrint "$(Fetching)"
  ClearErrors
  ExecWait '"$PLUGINSDIR\olzi-media-helper.exe" --prepare-engines' $0
  ${If} ${Errors}
  ${OrIf} $0 != 0
    SetErrorLevel 1
    Abort "$(Failed)"
  ${EndIf}
  SetOutPath "$INSTDIR"
  File "${PACKAGE_PAYLOAD}\THIRD-PARTY.txt"
  File "${PACKAGE_PAYLOAD}\LICENSE"
  !endif
  File "${PACKAGE_PAYLOAD}\olzi-media-helper.exe"
  File "${PACKAGE_PAYLOAD}\runtime-lock.json"
  SetOutPath "$INSTDIR\engines"
  !ifdef ONLINE_SETUP
  ClearErrors
  !macro CopyEngine TOOL
    CopyFiles /SILENT "$PLUGINSDIR\engines\${TOOL}.exe" "$INSTDIR\engines"
    IfErrors 0 +3
      SetErrorLevel 1
      Abort "$(Failed)"
  !macroend
  !insertmacro CopyEngine yt-dlp
  !insertmacro CopyEngine deno
  !insertmacro CopyEngine ffmpeg
  !insertmacro CopyEngine ffprobe
  !else
  File "${PACKAGE_PAYLOAD}\engines\yt-dlp.exe"
  File "${PACKAGE_PAYLOAD}\engines\deno.exe"
  File "${PACKAGE_PAYLOAD}\engines\ffmpeg.exe"
  File "${PACKAGE_PAYLOAD}\engines\ffprobe.exe"
  !endif
  SetOutPath "$INSTDIR"
  WriteRegStr HKCU "Software\Classes\${SCHEME}" "" "URL:${APP_NAME}"
  WriteRegStr HKCU "Software\Classes\${SCHEME}" "URL Protocol" ""
  WriteRegStr HKCU "Software\Classes\${SCHEME}\shell\open\command" "" '"$INSTDIR\olzi-media-helper.exe" ${FROM_PAGE}'
  CreateShortCut "$SMPROGRAMS\${APP_NAME}.lnk" "$INSTDIR\olzi-media-helper.exe" "${LAUNCH}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayIcon" "$INSTDIR\olzi-media-helper.exe"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayName" "${APP_NAME}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayVersion" "${PACKAGE_VERSION}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "Publisher" "OlziYT"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "QuietUninstallString" '$\"$INSTDIR\uninstall.exe$\" /S'
  WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" '$\"$INSTDIR\uninstall.exe$\"'
  FileOpen $0 "$INSTDIR\version.txt" w
  FileWrite $0 "${PACKAGE_VERSION}"
  FileClose $0
  Call SavePreferences
  ${If} $Automatic == 1
    Exec '"$INSTDIR\olzi-media-helper.exe" ${BACKGROUND}'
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
  Delete "$INSTDIR\THIRD-PARTY.txt"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\version.txt"
  Delete "$INSTDIR\olzi-media-settings.exe"
  Delete "$INSTDIR\olzi-media-helper.exe"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
SectionEnd
