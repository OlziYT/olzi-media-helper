Unicode true
!include "MUI2.nsh"
!include "nsDialogs.nsh"
!include "FileFunc.nsh"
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
  !define FROM_PAGE "--desktop"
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
Var Login
Var Update
Var LoginBox
Var UpdateBox
Var Automatic
Var Params

!ifdef SETTINGS_ONLY
  AutoCloseWindow true
  Caption "${APP_NAME} · ${PACKAGE_VERSION}"
!endif
Page custom Options StoreOptions
!insertmacro MUI_PAGE_INSTFILES
!ifndef SETTINGS_ONLY
  !define MUI_FINISHPAGE_RUN "$INSTDIR\olzi-media-helper.exe"
  !define MUI_FINISHPAGE_RUN_PARAMETERS "${BACKGROUND}"
  !insertmacro MUI_PAGE_FINISH
  !insertmacro MUI_UNPAGE_CONFIRM
  !insertmacro MUI_UNPAGE_INSTFILES
!endif
!insertmacro MUI_LANGUAGE "French"
!insertmacro MUI_LANGUAGE "English"

LangString Title ${LANG_FRENCH} "Préférences du compagnon"
LangString Title ${LANG_ENGLISH} "Companion preferences"
LangString Help ${LANG_FRENCH} "Modifiez ces choix à tout moment depuis l’icône près de l’horloge."
LangString Help ${LANG_ENGLISH} "Change these options anytime from the icon near the clock."
LangString LoginLabel ${LANG_FRENCH} "Démarrer avec Windows"
LangString LoginLabel ${LANG_ENGLISH} "Start with Windows"
LangString LoginText ${LANG_FRENCH} "Le compagnon reste prêt pour la toolbox dès votre connexion, sans ouvrir de fenêtre. Sinon, lancez-le depuis la toolbox."
LangString LoginText ${LANG_ENGLISH} "The companion is ready when you sign in, without opening a window. Otherwise, start it from the toolbox."
LangString UpdateLabel ${LANG_FRENCH} "Installer automatiquement les mises à jour"
LangString UpdateLabel ${LANG_ENGLISH} "Install updates automatically"
LangString UpdateText ${LANG_FRENCH} "Le compagnon vérifie et installe les versions signées au repos pour corriger les problèmes de compatibilité et de sécurité. Aucun média n’est envoyé."
LangString UpdateText ${LANG_ENGLISH} "When idle, the companion checks for and installs signed updates with compatibility and security fixes. No media is sent."
LangString Disabled ${LANG_FRENCH} "Les mises à jour automatiques ne sont pas disponibles pour cette version."
LangString Disabled ${LANG_ENGLISH} "Automatic updates are unavailable for this build."
LangString Save ${LANG_FRENCH} "Enregistrer"
LangString Save ${LANG_ENGLISH} "Save"
LangString Busy ${LANG_FRENCH} "Quittez le compagnon depuis son icône près de l’horloge, puis réessayez."
LangString Busy ${LANG_ENGLISH} "Quit the companion from the notification area and try again."
LangString Failed ${LANG_FRENCH} "Impossible d’enregistrer les préférences."
LangString Failed ${LANG_ENGLISH} "Could not save your preferences."

Function .onInit
  StrCpy $Automatic 0
  StrCpy $Login 0
  StrCpy $Update 0
  ${GetParameters} $Params
  ClearErrors
  ${GetOptions} $Params "/UPDATE" $0
  ${IfNot} ${Errors}
    StrCpy $Automatic 1
  ${EndIf}
  ClearErrors
  ReadRegDWORD $Update HKCU "${PREFS}" "AutoUpdate"
  ${If} ${Errors}
    StrCpy $Update 0
    ${IfNot} ${Silent}
      StrCpy $Update 1
      StrCpy $Login 1
    ${EndIf}
    ClearErrors
    ${GetOptions} $Params "/STARTUP=" $0
    ${If} $0 == "1"
      StrCpy $Login 1
    ${EndIf}
    ClearErrors
    ${GetOptions} $Params "/AUTOMATIC=" $0
    ${If} $0 == "1"
      StrCpy $Update 1
    ${EndIf}
  ${Else}
    ReadRegStr $0 HKCU "${RUN_KEY}" "${APP_NAME}"
    ${If} $0 != ""
      StrCpy $Login 1
    ${EndIf}
  ${EndIf}
  !ifndef SIGNED_UPDATES
    StrCpy $Update 0
  !endif
  ClearErrors
FunctionEnd

Function Options
  !insertmacro MUI_HEADER_TEXT "$(Title)" "$(Help)"
  nsDialogs::Create 1018
  Pop $0
  ${If} $0 == error
    Abort
  ${EndIf}
  ${NSD_CreateCheckbox} 0 2u 100% 14u "$(LoginLabel)"
  Pop $LoginBox
  ${NSD_SetState} $LoginBox $Login
  ${NSD_CreateLabel} 12u 19u 95% 35u "$(LoginText)"
  Pop $0
  ${NSD_CreateCheckbox} 0 58u 100% 14u "$(UpdateLabel)"
  Pop $UpdateBox
  ${NSD_SetState} $UpdateBox $Update
  !ifdef SIGNED_UPDATES
    ${NSD_CreateLabel} 12u 75u 95% 49u "$(UpdateText)"
  !else
    EnableWindow $UpdateBox 0
    ${NSD_CreateLabel} 12u 75u 95% 49u "$(Disabled)"
  !endif
  Pop $0
  !ifdef SETTINGS_ONLY
    GetDlgItem $0 $HWNDPARENT 1
    SendMessage $0 ${WM_SETTEXT} 0 "STR:$(Save)"
  !endif
  nsDialogs::Show
FunctionEnd

Function StoreOptions
  ${NSD_GetState} $LoginBox $Login
  ${NSD_GetState} $UpdateBox $Update
FunctionEnd

Function SaveOptions
  ClearErrors
  ${If} $Login == 1
    WriteRegStr HKCU "${RUN_KEY}" "${APP_NAME}" '"$INSTDIR\olzi-media-helper.exe" ${BACKGROUND}'
  ${Else}
    DeleteRegValue HKCU "${RUN_KEY}" "${APP_NAME}"
    ClearErrors
  ${EndIf}
  WriteRegDWORD HKCU "${PREFS}" "AutoUpdate" $Update
  ${If} ${Errors}
    MessageBox MB_ICONSTOP "$(Failed)" /SD IDOK
    SetErrorLevel 1
    Abort
  ${EndIf}
FunctionEnd

Section
  SetShellVarContext current
  !ifdef SETTINGS_ONLY
    StrCpy $INSTDIR "$EXEDIR"
    Call SaveOptions
  !else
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
    File "${PACKAGE_PAYLOAD}\olzi-media-settings.exe"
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
    CreateShortCut "$SMPROGRAMS\${APP_NAME} - $(Title).lnk" "$INSTDIR\olzi-media-settings.exe"
    WriteUninstaller "$INSTDIR\uninstall.exe"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayName" "${APP_NAME}"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayVersion" "${PACKAGE_VERSION}"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" '$\"$INSTDIR\uninstall.exe$\"'
    FileOpen $0 "$INSTDIR\version.txt" w
    FileWrite $0 "${PACKAGE_VERSION}"
    FileClose $0
    ${If} $Automatic == 1
      Exec '"$INSTDIR\olzi-media-helper.exe" ${BACKGROUND}'
    ${Else}
      Call SaveOptions
    ${EndIf}
  !endif
SectionEnd

!ifndef SETTINGS_ONLY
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
!endif
