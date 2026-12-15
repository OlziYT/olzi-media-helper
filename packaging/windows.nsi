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
  !define SETTINGS "--settings-preview"
  !define PREFS "Software\olzi\MediaHelperPreview"
!else
  !define APP_NAME "olzi Media Helper"
  !define SCHEME "olzi-media"
  !define LAUNCH "--desktop"
  !define FROM_PAGE "--from-page"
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
Var Login
Var AutoUpdate
Var BetaUpdates
Var McpEnabled
Var PreviousMcp
Var McpBox
Var LoginBox
Var UpdateBox
Var ChannelList
Var ChannelInfo
Var Confirmed
Var SetupLock
Var KeepLegacy

Page custom PreferencesPage PreferencesLeave
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN
!define MUI_FINISHPAGE_RUN_FUNCTION LaunchHelper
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

LangString Working ${LANG_ENGLISH} "The companion is busy. Wait for the download or processing to finish. If saving in the browser, save the file and quit the companion. Then click Retry."
LangString Working ${LANG_FRENCH} "Le compagnon est actif. Attendez la fin du téléchargement ou du traitement. Si vous enregistrez avec le navigateur, sauvegardez le fichier et quittez le compagnon. Cliquez ensuite sur Réessayer."
LangString Working ${LANG_SPANISH} "El asistente está ocupado. Espera a que termine la descarga o el procesamiento. Si usas el navegador, guarda el archivo y cierra el asistente. Después pulsa Reintentar."
LangString Working ${LANG_PORTUGUESE} "O assistente está ocupado. Aguarda o fim da transferência ou do processamento. Se usares o navegador, guarda o ficheiro e fecha o assistente. Depois tenta novamente."
LangString Working ${LANG_INDONESIAN} "Aplikasi sedang aktif. Tunggu hingga pengunduhan atau pemrosesan selesai. Jika menggunakan peramban, simpan berkas dan tutup aplikasi. Lalu klik Coba lagi."
LangString Working ${LANG_ITALIAN} "L’assistente è occupato. Attendi la fine del download o dell’elaborazione. Se usi il browser, salva il file e chiudi l’assistente. Poi fai clic su Riprova."
LangString Working ${LANG_GERMAN} "Der Helfer ist beschäftigt. Warte, bis der Download oder die Verarbeitung abgeschlossen ist. Wenn du im Browser speicherst, speichere die Datei und beende den Helfer. Klicke dann auf Wiederholen."

LangString InUse ${LANG_ENGLISH} "The companion is still in use. Wait for transfers to finish, close Settings and disconnect any MCP clients. If necessary, quit the companion from the notification area, then click Retry."
LangString InUse ${LANG_FRENCH} "Le compagnon est encore utilisé. Attendez la fin des transferts, fermez les paramètres et déconnectez les clients MCP. Si nécessaire, quittez le compagnon près de l’horloge, puis cliquez sur Réessayer."
LangString InUse ${LANG_SPANISH} "El asistente sigue en uso. Espera a que terminen las transferencias, cierra los ajustes y desconecta los clientes MCP. Si es necesario, cierra el asistente desde el área de notificación y pulsa Reintentar."
LangString InUse ${LANG_PORTUGUESE} "O assistente ainda está em uso. Aguarda o fim das transferências, fecha as definições e desliga os clientes MCP. Se necessário, fecha o assistente na área de notificação e tenta novamente."
LangString InUse ${LANG_INDONESIAN} "Aplikasi masih digunakan. Tunggu hingga transfer selesai, tutup pengaturan dan putuskan koneksi klien MCP. Jika perlu, tutup aplikasi dari area notifikasi, lalu klik Coba lagi."
LangString InUse ${LANG_ITALIAN} "L’assistente è ancora in uso. Attendi la fine dei trasferimenti, chiudi le impostazioni e disconnetti i client MCP. Se necessario, chiudi l’assistente dall’area di notifica, poi fai clic su Riprova."
LangString InUse ${LANG_GERMAN} "Der Helfer wird noch verwendet. Warte, bis alle Übertragungen abgeschlossen sind, schließe die Einstellungen und trenne die MCP-Clients. Beende bei Bedarf den Helfer im Infobereich und klicke auf Wiederholen."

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
  StrCpy $McpEnabled 0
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
    ReadRegDWORD $0 HKCU "${PREFS}" "McpEnabled"
    ${If} $0 == "1"
      StrCpy $McpEnabled 1
    ${EndIf}
  ${EndIf}
  ReadRegDWORD $0 HKCU "${PREFS}" "AutoUpdate"
  StrCpy $PreviousMcp $McpEnabled
  ${If} $0 == "0"
  ${OrIf} $0 == "1"
    StrCpy $AutoUpdate $0
  ${EndIf}
  ReadRegDWORD $0 HKCU "${PREFS}" "BetaUpdates"
  ${If} $0 == "1"
    StrCpy $BetaUpdates 1
  ${EndIf}
  ClearErrors

  ${NSD_CreateCheckbox} 0 0u 100% 12u "$(Setup_login)"
  Pop $LoginBox
  ${NSD_SetState} $LoginBox $Login
  ${NSD_CreateLabel} 12u 12u 94% 21u "$(Setup_loginHint)"
  Pop $0
  ${NSD_CreateCheckbox} 0 34u 100% 12u "$(Setup_update)"
  Pop $UpdateBox
  !ifdef SIGNED_UPDATES
    ${NSD_SetState} $UpdateBox $AutoUpdate
    ${NSD_CreateLabel} 12u 46u 94% 21u "$(Setup_updateHint)"
  !else
    EnableWindow $UpdateBox 0
    ${NSD_CreateLabel} 12u 46u 94% 21u "$(Setup_unavailable)"
  !endif
  Pop $0

  ${NSD_CreateLabel} 0 70u 58% 12u "$(Setup_channel)"
  Pop $0
  ${NSD_CreateDropList} 60% 68u 40% 48u ""
  Pop $ChannelList
  ${NSD_CB_AddString} $ChannelList "$(Setup_stable)"
  ${NSD_CB_AddString} $ChannelList "$(Setup_beta)"
  SendMessage $ChannelList ${CB_SETCURSEL} $BetaUpdates 0
  ${NSD_CreateLabel} 0 84u 100% 21u ""
  Pop $ChannelInfo
  ${NSD_OnChange} $ChannelList ChannelChanged
  Push $ChannelList
  Call ChannelChanged
  ${NSD_CreateCheckbox} 0 105u 100% 12u "$(Setup_mcp)"
  Pop $McpBox
  ${NSD_SetState} $McpBox $McpEnabled
  ${NSD_CreateLabel} 12u 117u 94% 22u "$(Setup_mcpHint)"
  Pop $0
  nsDialogs::Show
FunctionEnd

Function PreferencesLeave
  ${NSD_GetState} $LoginBox $Login
  ${NSD_GetState} $McpBox $McpEnabled
  ${NSD_GetState} $UpdateBox $AutoUpdate
  SendMessage $ChannelList ${CB_GETCURSEL} 0 0 $BetaUpdates
  ${If} $BetaUpdates != 0
  ${AndIf} $BetaUpdates != 1
    Abort
  ${EndIf}
  ; Resolve a running installation before showing the progress page.
  Call CheckCompanion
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
  WriteRegDWORD HKCU "${PREFS}" "McpEnabled" $McpEnabled
  !ifdef SIGNED_UPDATES
    WriteRegDWORD HKCU "${PREFS}" "AutoUpdate" $AutoUpdate
  !endif
FunctionEnd

Function .onInit
  StrCpy $Confirmed 0
  StrCpy $KeepLegacy 0
  StrCpy $Automatic 0
  ${GetParameters} $Params
  ClearErrors
  ${GetOptions} $Params "/UPDATE" $0
  ${IfNot} ${Errors}
    StrCpy $Automatic 1
  ${EndIf}
  ClearErrors
FunctionEnd

Function ExtractHelper
  InitPluginsDir
  IfFileExists "$PLUGINSDIR\olzi-media-helper.exe" done
  File "/oname=$PLUGINSDIR\olzi-media-helper.exe" "${PACKAGE_PAYLOAD}\olzi-media-helper.exe"
  done:
FunctionEnd

Function CheckCompanion
  retry:
    StrCpy $2 0
    StrCpy $1 0
    ; Give the parent time to exit, then check for any reconnected MCP client.
    ${If} $Automatic == 1
      StrCpy $1 15
    ${EndIf}
  probe:
    IfFileExists "$INSTDIR\olzi-media-helper.exe" 0 unlocked
    ClearErrors
    FileOpen $0 "$INSTDIR\olzi-media-helper.exe" a
    IfErrors locked
    FileClose $0
    Goto unlocked
  locked:
    ${If} $1 > 0
      Sleep 100
      IntOp $1 $1 - 1
      Goto probe
    ${EndIf}
    IntOp $2 $2 + 1
    ${If} $2 > 2
      Goto inUse
    ${EndIf}
    ; Run the bundled helper only. Never execute an unknown installed file.
    Call ExtractHelper
    ClearErrors
    ExecWait '"$PLUGINSDIR\olzi-media-helper.exe" --prepare-install "$INSTDIR\olzi-media-helper.exe" ${BACKGROUND}' $0
    IfErrors inUse
    ${If} $0 == 0
      ; Cooperative shutdown accepted. Other processes may still hold the file.
      StrCpy $1 25
      Goto probe
    ${ElseIf} $0 == 10
      MessageBox MB_RETRYCANCEL|MB_ICONINFORMATION "$(Working)" /SD IDCANCEL IDRETRY retry
      Goto cancel
    ${ElseIf} $0 == 12
      MessageBox MB_RETRYCANCEL|MB_ICONINFORMATION "$(Setup_updateMcp)" /SD IDCANCEL IDRETRY retry
      Goto cancel
    !ifdef LOCAL_PREVIEW
    ${ElseIf} $0 == 13
    ${AndIf} $Automatic == 0
    ${AndIf} $PreviousMcp == 1
    ${AndIf} $McpEnabled == 1
      ; An older preview cannot report activity. Only reuse verified engines.
      ReadRegDWORD $3 HKCU "${UNINSTALL_KEY}" "McpActivityProtocol"
      StrCmp $3 1 inUse
      StrCpy $KeepLegacy 1
      Goto unlocked
    !endif
    ${EndIf}
  inUse:
    MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "$(InUse)" /SD IDCANCEL IDRETRY retry
  cancel:
    SetErrorLevel 1
    Quit
  unlocked:
    ClearErrors
FunctionEnd

; Only the replacement phase prevents clients from reopening the old binary.
; DELETE_ON_CLOSE also releases this sentinel if setup is cancelled or crashes.
Function BeginReplacement
  CreateDirectory "$INSTDIR"
  System::Call 'kernel32::CreateFileW(w "$INSTDIR\.olzi-setup.lock", i 0x10000, i 0, p 0, i 1, i 0x04000100, p 0) p .r0'
  ${If} $0 == -1
    SetErrorLevel 1
    Abort "$(InUse)"
  ${EndIf}
  StrCpy $SetupLock $0
FunctionEnd

!ifdef LOCAL_PREVIEW
Function PreserveLegacySession
  ; Stage the complete replacement in the same directory before renaming.
  ; The old process continues using the exact same, already verified engines.
  IfFileExists "$INSTDIR\olzi-media-helper.previous.exe" failed
  IfFileExists "$INSTDIR\olzi-media-helper.next" failed
  File "/oname=$INSTDIR\olzi-media-helper.next" "${PACKAGE_PAYLOAD}\olzi-media-helper.exe"
  ClearErrors
  Rename "$INSTDIR\olzi-media-helper.exe" "$INSTDIR\olzi-media-helper.previous.exe"
  IfErrors cleanup
  Rename "$INSTDIR\olzi-media-helper.next" "$INSTDIR\olzi-media-helper.exe"
  IfErrors 0 done
  Rename "$INSTDIR\olzi-media-helper.previous.exe" "$INSTDIR\olzi-media-helper.exe"
  cleanup:
    Delete "$INSTDIR\olzi-media-helper.next"
  failed:
    SetErrorLevel 1
    Abort "$(InUse)"
  done:
FunctionEnd
!endif

Section
  SetShellVarContext current
  ; Silent installs skip PreferencesLeave.
  ${If} $Confirmed != 1
    Call CheckCompanion
  ${EndIf}
  !ifdef ONLINE_SETUP
  ${If} $KeepLegacy != 1
  Call ExtractHelper
  SetOutPath "$PLUGINSDIR"
  DetailPrint "$(Fetching)"
  ClearErrors
  ExecWait '"$PLUGINSDIR\olzi-media-helper.exe" --prepare-engines' $0
  ${If} ${Errors}
  ${OrIf} $0 != 0
    SetErrorLevel 1
    Abort "$(Failed)"
  ${EndIf}
  ${EndIf}
  !endif
  ; The companion may have been reopened while the engines were downloading.
  Call BeginReplacement
  Call CheckCompanion
  SetOutPath "$INSTDIR"
  !ifdef ONLINE_SETUP
  File "${PACKAGE_PAYLOAD}\THIRD-PARTY.txt"
  File "${PACKAGE_PAYLOAD}\LICENSE"
  !endif
  !ifdef LOCAL_PREVIEW
  ${If} $KeepLegacy == 1
    Call PreserveLegacySession
    Goto installed
  ${EndIf}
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
  !ifdef LOCAL_PREVIEW
  installed:
    Delete "$INSTDIR\olzi-media-helper.previous.exe"
    ClearErrors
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
  !ifdef LOCAL_PREVIEW
    WriteRegDWORD HKCU "${UNINSTALL_KEY}" "McpActivityProtocol" 1
  !endif
  WriteRegStr HKCU "${UNINSTALL_KEY}" "Publisher" "OlziYT"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "QuietUninstallString" '$\"$INSTDIR\uninstall.exe$\" /S'
  WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" '$\"$INSTDIR\uninstall.exe$\"'
  FileOpen $0 "$INSTDIR\version.txt" w
  FileWrite $0 "${PACKAGE_VERSION}"
  FileClose $0
  Call SavePreferences
  StrCpy $0 $SetupLock
  System::Call 'kernel32::CloseHandle(p r0)'
  ${If} $Automatic == 1
    Exec '"$INSTDIR\olzi-media-helper.exe" ${BACKGROUND}'
  ${EndIf}
SectionEnd

Function LaunchHelper
  Exec '"$INSTDIR\olzi-media-helper.exe" ${BACKGROUND}'
  ${If} $Confirmed == 1
  ${AndIf} $Automatic != 1
  ${AndIf} $PreviousMcp == 0
  ${AndIf} $McpEnabled == 1
    Exec '"$INSTDIR\olzi-media-helper.exe" ${SETTINGS} --mcp-setup'
  ${EndIf}
FunctionEnd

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
  !ifdef LOCAL_PREVIEW
    Delete "$INSTDIR\olzi-media-helper.previous.exe"
  !endif
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
SectionEnd
