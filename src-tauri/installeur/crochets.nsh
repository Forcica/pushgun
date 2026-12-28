
!define MUI_WELCOMEPAGE_TITLE "$(accueilTitre)"
!define MUI_WELCOMEPAGE_TEXT "$(accueilTexte)"
!define MUI_DIRECTORYPAGE_TEXT_TOP "$(dossierTexte)"
!define MUI_FINISHPAGE_TITLE "$(finTitre)"
!define MUI_FINISHPAGE_TEXT "$(finTexte)"
!define MUI_FINISHPAGE_RUN_TEXT "$(finOuvrir)"
!define MUI_UNCONFIRMPAGE_TEXT_TOP "$(retraitTexte)"

!define MUI_CUSTOMFUNCTION_GUIINIT ConseillerLaMiseAJour

!macro NSIS_HOOK_PREFINISHPAGE
  BrandingText "${PRODUCTNAME} ${VERSION}"
  Function ConseillerLaMiseAJour
    ReadRegStr $ExistingVersion SHCTX "${UNINSTKEY}" "DisplayVersion"
    ${If} $ExistingVersion != ""
      nsis_tauri_utils::SemverCompare "${VERSION}" $ExistingVersion
      Pop $VersionCompareResult
      ${If} $VersionCompareResult = 1
        StrCpy $ReinstallPageCheck 2
      ${EndIf}
    ${EndIf}
  FunctionEnd
!macroend

!macro LireVerrou fichier
  StrCpy $R0 0
  System::Call 'kernel32::CreateFileW(w "${fichier}", i 0xC0000000, i 7, p 0, i 3, i 0, p 0) p .R1'
  ${If} $R1 P<> -1
    System::Call '*(p 0, p 0, i 0, i 0, p 0) p .R2'
    System::Call 'kernel32::LockFileEx(p R1, i 3, i 0, i -1, i -1, p R2) i .R3'
    ${If} $R3 = 0
      StrCpy $R0 1
    ${EndIf}
    System::Free $R2
    System::Call 'kernel32::CloseHandle(p R1)'
  ${EndIf}
!macroend

!macro AttendreLOutil
  !define ICI ${__LINE__}
  StrCpy $R4 0
  attendre_${ICI}:
    StrCpy $R5 "$(outilEnvoie)"
    !insertmacro LireVerrou "$LOCALAPPDATA\${BUNDLEID}\steam\envoi.verrou"
    ${If} $R0 = 0
      StrCpy $R5 "$(outilOuvert)"
      !insertmacro LireVerrou "$LOCALAPPDATA\${BUNDLEID}\verrou"
    ${EndIf}
    ${If} $R0 = 0
      Goto libre_${ICI}
    ${EndIf}
    ${If} ${Silent}
    ${OrIf} $PassiveMode = 1
      IntOp $R4 $R4 + 1
      ${If} $R4 <= 40
        Sleep 500
        Goto attendre_${ICI}
      ${EndIf}
      SetErrorLevel 3
      ${If} ${Silent}
        !insertmacro WriteErrorToConsole "$(outilResteOuvert)$\n"
      ${Else}
        MessageBox MB_ICONSTOP "$(outilResteOuvert)"
      ${EndIf}
      Abort "$(outilResteOuvert)"
    ${EndIf}
    MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "$R5" IDRETRY attendre_${ICI}
    Abort "$(outilResteOuvert)"
  libre_${ICI}:
  !undef ICI
!macroend

!macro Ecarter fichier
  ${If} ${FileExists} "$INSTDIR\${fichier}"
    System::Call 'kernel32::GetTickCount() i .R1'
    IntFmt $R1 "%u" $R1
    Rename "$INSTDIR\${fichier}" "$INSTDIR\${fichier}.$R1.ancien"
  ${EndIf}
!macroend

!macro EffacerLesEcartes
  Delete "$INSTDIR\${MAINBINARYNAME}.exe.*.ancien"
  Delete "$INSTDIR\steam_api64.dll.*.ancien"
  Delete "$INSTDIR\WebView2Loader.dll.*.ancien"
!macroend

!macro NSIS_HOOK_PREINSTALL
  !insertmacro AttendreLOutil
  !insertmacro Ecarter "${MAINBINARYNAME}.exe"
  !insertmacro Ecarter "steam_api64.dll"
  !insertmacro Ecarter "WebView2Loader.dll"
!macroend

!macro NSIS_HOOK_POSTINSTALL
  !insertmacro EffacerLesEcartes
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro AttendreLOutil
  ${If} $UpdateMode <> 1
    ExecWait '"$INSTDIR\${MAINBINARYNAME}.exe" --retirer-l-assistant'
    !insertmacro EffacerLesEcartes
  ${EndIf}
  ${If} $DeleteAppDataCheckboxState = 1
  ${AndIf} $UpdateMode <> 1
    ${IfNot} ${Silent}
    ${AndIf} $PassiveMode <> 1
      ${If} ${Cmd} `MessageBox MB_YESNO|MB_ICONQUESTION|MB_DEFBUTTON2 "$(effacerReglages)" IDNO`
        StrCpy $DeleteAppDataCheckboxState 0
      ${EndIf}
    ${EndIf}
  ${EndIf}
  ${If} $DeleteAppDataCheckboxState = 1
  ${AndIf} $UpdateMode <> 1
    ClearErrors
    ExecWait '"$INSTDIR\${MAINBINARYNAME}.exe" --effacer-les-reglages' $R0
    ${If} ${Errors}
    ${OrIf} $R0 <> 0
      DetailPrint "$(reglagesRestent) $LOCALAPPDATA\${BUNDLEID}"
      MessageBox MB_ICONEXCLAMATION "$(reglagesRestent)$\r$\n$LOCALAPPDATA\${BUNDLEID}" /SD IDOK
    ${EndIf}
    DeleteRegKey SHCTX "${MANUPRODUCTKEY}"
    DeleteRegKey /ifempty SHCTX "${MANUKEY}"
  ${EndIf}
  StrCpy $DeleteAppDataCheckboxState 0
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    DeleteRegKey HKCU "Software\Classes\AppUserModelId\${BUNDLEID}"
  ${EndIf}
!macroend
