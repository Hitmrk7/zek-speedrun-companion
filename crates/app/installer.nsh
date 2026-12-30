; Le logiciel s'appelait « Zek Speedrun Companion » jusqu'à la version 0.7.0. L'installateur range
; tout d'après le nom : sans ceci, l'ancien resterait installé à côté du nouveau.
; Les runs sont dans un dossier qui n'a pas changé de nom. Le désinstalleur ne les efface que si on
; le lui demande, ce qui n'est pas fait ici.
!define OLD_NAME "Zek Speedrun Companion"
!define OLD_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${OLD_NAME}"

; Une mise à jour ne crée pas de raccourci, et l'ancien désinstalleur efface les siens.
!macro RENAME_SHORTCUT folder
  ${If} ${FileExists} "${folder}\${OLD_NAME}.lnk"
    CreateShortcut "${folder}\${PRODUCTNAME}.lnk" "$INSTDIR\${MAINBINARYNAME}.exe"
    !insertmacro SetLnkAppUserModelId "${folder}\${PRODUCTNAME}.lnk"
  ${EndIf}
!macroend

; Le veilleur (`--watch`, voir `launch.rs`) est ce même programme : ouvert, il bloquerait le
; remplacement du fichier. Il s'arrête de lui-même quand Windows ne le lance plus.
!define WATCH_KEY "Software\Microsoft\Windows\CurrentVersion\Run"
Var Watcher

!macro STOP_WATCHER
  ReadRegStr $Watcher HKCU "${WATCH_KEY}" "${PRODUCTNAME}"
  ${If} $Watcher != ""
    DeleteRegValue HKCU "${WATCH_KEY}" "${PRODUCTNAME}"
    Sleep 3000
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREINSTALL
  !insertmacro STOP_WATCHER
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro STOP_WATCHER
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ${If} $Watcher != ""
    WriteRegStr HKCU "${WATCH_KEY}" "${PRODUCTNAME}" '"$INSTDIR\${MAINBINARYNAME}.exe" --watch'
  ${EndIf}
  ReadRegStr $R0 HKCU "${OLD_KEY}" "UninstallString"
  ${If} $R0 != ""
    !insertmacro RENAME_SHORTCUT "$SMPROGRAMS"
    !insertmacro RENAME_SHORTCUT "$DESKTOP"
    ; Sans les guillemets autour du chemin.
    StrCpy $R0 $R0 -1 1
    ${GetParent} "$R0" $R1
    ${If} $R1 == $INSTDIR
      ; Même dossier choisi à la main : ses fichiers viennent d'être remplacés.
      DeleteRegKey HKCU "${OLD_KEY}"
      Delete "$SMPROGRAMS\${OLD_NAME}.lnk"
      Delete "$DESKTOP\${OLD_NAME}.lnk"
    ${ElseIf} ${FileExists} "$R0"
      ; `_?=` : attend la vraie fin, mais le désinstalleur ne peut alors pas s'effacer lui-même.
      ExecWait '"$R0" /S _?=$R1' $R2
      ${If} $R2 = 0
        Delete "$R0"
        RMDir "$R1"
      ${EndIf}
    ${EndIf}
  ${EndIf}
!macroend