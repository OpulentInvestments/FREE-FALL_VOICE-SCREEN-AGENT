; The installer. The Tauri command line fills in what stands in double braces, see "template" in tauri.windows.conf.json.
;
; The one that Tauri brings along ends every program with the same file name, asks to remove the old version before the new one, and leaves a sign on
; the desktop. This one asks the app to close itself, puts the new version in its place and keeps everything that the user has set.
;
;   Xenode Ease_0.1.0_x64-setup.exe
;     /S          asks nothing
;     /AGAIN      starts the app afterwards, as after an update
;     /D=folder   where to. The last word, and without quotation marks
;   uninstall.exe
;     /S          asks nothing, and keeps what the app knows about the user
;     /FORGET     throws that away as well

Unicode true
ManifestDPIAware true
ManifestDPIAwareness PerMonitorV2
ManifestSupportedOS Win10
RequestExecutionLevel user
CRCCheck force
SetCompressor /SOLID lzma
SetCompressorDictSize 64

!include LogicLib.nsh
!include MUI2.nsh
!include nsDialogs.nsh
!include FileFunc.nsh
!include WordFunc.nsh
!include WinVer.nsh
!include x64.nsh

!define NAME "{{product_name}}"
!define VERSION "{{version}}"
!define MAKER "{{manufacturer}}"
!define PROGRAM "${NAME}.exe"
!define ENTRY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${NAME}"
!define SIGN "$SMPROGRAMS\${NAME}.lnk"
; Seconds until a program that was asked to close has to be gone, in quarters
!define PATIENCE 80

Name "${NAME}"
Caption "${NAME} ${VERSION}"
UninstallCaption "Remove ${NAME}"
BrandingText "${MAKER}"
OutFile "{{out_file}}"
InstallDir "$LOCALAPPDATA\Programs\${NAME}"
InstallDirRegKey HKCU "${ENTRY}" "InstallLocation"
ShowInstDetails nevershow
ShowUninstDetails nevershow

VIProductVersion "{{version_with_build}}"
VIAddVersionKey "ProductName" "${NAME}"
VIAddVersionKey "FileDescription" "${NAME} ${VERSION}"
VIAddVersionKey "CompanyName" "${MAKER}"
VIAddVersionKey "LegalCopyright" "{{copyright}}"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"

!if "{{uninstaller_sign_cmd}}" != ""
  !uninstfinalize '{{uninstaller_sign_cmd}}'
!endif

Var First     ; 1: there was none before
Var Tries
Var Forget
Var Box
Var List

!define MUI_ICON "{{installer_icon}}"
!define MUI_UNICON "{{installer_icon}}"

!define MUI_PAGE_HEADER_TEXT "${NAME} ${VERSION}"
!define MUI_PAGE_HEADER_SUBTEXT "It is installed for you alone. Nobody has to be an administrator for that."
!define MUI_DIRECTORYPAGE_TEXT_TOP "When ${NAME} is on this PC already, it closes, and the new version takes its place. Your settings, your memory and your passwords stay."
!insertmacro MUI_PAGE_DIRECTORY

!insertmacro MUI_PAGE_INSTFILES

!define MUI_FINISHPAGE_TITLE "${NAME} is ready"
!define MUI_FINISHPAGE_TEXT "You find it in the Start menu. It opens when you say what it should do, or press Ctrl, Alt and F."
!define MUI_FINISHPAGE_RUN "$INSTDIR\${PROGRAM}"
!define MUI_FINISHPAGE_RUN_TEXT "Start ${NAME} now"
!insertmacro MUI_PAGE_FINISH

UninstPage custom un.Ask un.Answered
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"

; ---- a program that is in the way

; The old program is taken away, as soon as Windows lets go of it.
!macro TakeAway un
Function ${un}TakeAway
  StrCpy $Tries 0
  ${Do}
    Delete "$INSTDIR\${PROGRAM}"
    ${IfNot} ${FileExists} "$INSTDIR\${PROGRAM}"
      ${ExitDo}
    ${EndIf}
    Sleep 250
    IntOp $Tries $Tries + 1
    ${If} $Tries > ${PATIENCE}
      MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "${NAME} is still running. Please close it and try again." /SD IDCANCEL IDRETRY again
      SetErrorLevel 3
      Abort
      again:
      StrCpy $Tries 0
    ${EndIf}
  ${Loop}
FunctionEnd
!macroend
!insertmacro TakeAway ""
!insertmacro TakeAway "un."

; ---- installing

Function .onInit
  ${IfNot} ${AtLeastWin10}
  ${OrIfNot} ${RunningX64}
    MessageBox MB_OK|MB_ICONSTOP "${NAME} needs a 64-bit Windows 10 or 11." /SD IDOK
    SetErrorLevel 4
    Quit
  ${EndIf}
  ; Only one of these at a time
  System::Call 'kernel32::CreateMutex(p 0, i 0, t "${NAME} setup") p .r1 ?e'
  Pop $0
  ${If} $0 <> 0
    SetErrorLevel 5
    Quit
  ${EndIf}
FunctionEnd

Section
  ; A folder of its own, so that nothing of somebody else's is ever taken away with it
  ${IfNot} ${FileExists} "$INSTDIR\${PROGRAM}"
    ${If} ${FileExists} "$INSTDIR\*.*"
      ${DirState} "$INSTDIR" $0
      ${If} $0 = 1
        StrCpy $INSTDIR "$INSTDIR\${NAME}"
      ${EndIf}
    ${EndIf}
  ${EndIf}
  ReadRegStr $0 HKCU "${ENTRY}" "InstallLocation"
  ${If} $0 == ""
    StrCpy $First 1
  ${EndIf}

  SetOutPath "$INSTDIR"
  ; The new one is there as a whole before the old one goes. When the PC goes off meanwhile, one of them can still be started
  File "/oname=${PROGRAM}.new" "{{main_binary_path}}"
  ${If} ${FileExists} "$INSTDIR\${PROGRAM}"
    DetailPrint "Closing ${NAME}"
    ExecWait '"$INSTDIR\${PROGRAM}" --quit' $0
  ${EndIf}
  {{#each resources_dirs}}
  CreateDirectory "$INSTDIR\\{{this}}"
  {{/each}}
  {{#each resources}}
  File /a "/oname={{this.[1]}}" "{{no-escape @key}}"
  {{/each}}
  Call TakeAway
  Rename "$INSTDIR\${PROGRAM}.new" "$INSTDIR\${PROGRAM}"
  WriteUninstaller "$INSTDIR\uninstall.exe"

  WriteRegStr HKCU "${ENTRY}" "DisplayName" "${NAME}"
  WriteRegStr HKCU "${ENTRY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${ENTRY}" "DisplayIcon" "$INSTDIR\${PROGRAM}"
  WriteRegStr HKCU "${ENTRY}" "Publisher" "${MAKER}"
  WriteRegStr HKCU "${ENTRY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${ENTRY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "${ENTRY}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKCU "${ENTRY}" "NoModify" 1
  WriteRegDWORD HKCU "${ENTRY}" "NoRepair" 1
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  WriteRegDWORD HKCU "${ENTRY}" "EstimatedSize" $0

  ; Whoever has taken it out of the Start menu does not get it again with each update
  ${If} $First = 1
  ${OrIf} ${FileExists} "${SIGN}"
    CreateShortcut "${SIGN}" "$INSTDIR\${PROGRAM}"
  ${EndIf}
SectionEnd

; The app is started when that was asked for, also when nothing came of the new version: somebody without hands cannot do it
!macro Again
  ${GetParameters} $0
  ClearErrors
  ${GetOptions} $0 "/AGAIN" $1
  ${IfNot} ${Errors}
  ${AndIf} ${FileExists} "$INSTDIR\${PROGRAM}"
    Exec '"$INSTDIR\${PROGRAM}"'
  ${EndIf}
!macroend

Function .onInstSuccess
  ${If} ${Silent}
    !insertmacro Again
  ${EndIf}
FunctionEnd

Function .onInstFailed
  Delete "$INSTDIR\${PROGRAM}.new"
  !insertmacro Again
FunctionEnd

; ---- removing

Function un.onInit
  ${GetParameters} $0
  ClearErrors
  ${GetOptions} $0 "/FORGET" $1
  ${IfNot} ${Errors}
    StrCpy $Forget 1
  ${EndIf}
FunctionEnd

Function un.Ask
  !insertmacro MUI_HEADER_TEXT "Remove ${NAME}" "It closes, and is taken off this PC."
  nsDialogs::Create 1018
  Pop $0
  ${NSD_CreateLabel} 0 0 100% 24u "${NAME} lies in $INSTDIR."
  Pop $0
  ${NSD_CreateCheckbox} 0 36u 100% 24u "Throw away everything that it knows about me as well: settings, memory, passwords, keys and logs"
  Pop $Box
  GetDlgItem $0 $HWNDPARENT 1
  SendMessage $0 ${WM_SETTEXT} 0 "STR:Remove"
  nsDialogs::Show
FunctionEnd

Function un.Answered
  ${NSD_GetState} $Box $Forget
FunctionEnd

; Takes away every file of a list, and the folders that are empty then. Each line begins with the name of a file and a tab.
Function un.Unpack
  FileOpen $1 "$INSTDIR\$List" r
  ${Do}
    ClearErrors
    FileRead $1 $2
    ${If} ${Errors}
      ${ExitDo}
    ${EndIf}
    ${WordFind} "$2" "$\t" "+1{" $3
    ${If} $3 != $2
      Delete "$INSTDIR\$3"
      ${Do}
        ${GetParent} "$3" $3
        ${If} $3 == ""
          ${ExitDo}
        ${EndIf}
        RMDir "$INSTDIR\$3"
      ${Loop}
    ${EndIf}
  ${Loop}
  FileClose $1
  Delete "$INSTDIR\$List"
FunctionEnd

Section "Uninstall"
  StrCpy $1 "--leave"
  ${If} $Forget = 1
    StrCpy $1 "--leave --forget"
  ${EndIf}
  ExecWait '"$INSTDIR\${PROGRAM}" $1' $0
  Call un.TakeAway
  Delete "$INSTDIR\${PROGRAM}.new"
  ; What came with this version, and with those before it
  FindFirst $4 $List "$INSTDIR\packed-*.txt"
  ${DoWhile} $List != ""
    Call un.Unpack
    FindNext $4 $List
  ${Loop}
  FindClose $4
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  ; Another one may have been installed in another folder since then
  ReadRegStr $0 HKCU "${ENTRY}" "InstallLocation"
  ${If} $0 == $INSTDIR
    Delete "${SIGN}"
    DeleteRegKey HKCU "${ENTRY}"
  ${EndIf}
SectionEnd
