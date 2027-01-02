; Mumina desktop installer (per-user, no admin rights).
;
; makensis /DVERSION=0.5.0 /DVERSION_NUM=0.5.0 /DSRCDIR=<staging> /DOUTFILE=<setup.exe> installer.nsi
;
; <staging> holds Mumina.exe plus its resources (onnxruntime.dll, models\, ffmpeg\); see
; `resource_dirs()` in apps/desktop/src/main.rs.
;
; Command line:
;   /S        silent install (NSIS built-in)
;   /P        passive install (treated as silent)
;   /UPDATE   (or /R) start Mumina when the install finishes. The in-app updater passes
;             `/S /UPDATE`; older Tauri-based builds pass `/P /R` or `/UPDATE`.
;
; The install folder, shortcuts and uninstall key match the earlier Tauri installer, so updating
; replaces that install in place. Settings live in the user profile and are kept.

Unicode true
SetCompressor /SOLID lzma
RequestExecutionLevel user

!ifndef VERSION
  !error "pass /DVERSION=<x.y.z>"
!endif
!ifndef SRCDIR
  !error "pass /DSRCDIR=<staging dir>"
!endif
; VIProductVersion wants four numbers; pass the version without any pre-release suffix.
!ifndef VERSION_NUM
  !define VERSION_NUM "0.0.0"
!endif
!ifndef OUTFILE
  !define OUTFILE "Mumina_${VERSION}_x64-setup.exe"
!endif

!define PRODUCT "Mumina"
!define EXE "Mumina.exe"
!define UNINSTKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${PRODUCT}"

!include "MUI2.nsh"
!include "FileFunc.nsh"
!include "LogicLib.nsh"

Name "${PRODUCT}"
OutFile "${OUTFILE}"
InstallDir "$LOCALAPPDATA\${PRODUCT}"
InstallDirRegKey HKCU "${UNINSTKEY}" "InstallLocation"
BrandingText "${PRODUCT} ${VERSION}"

VIProductVersion "${VERSION_NUM}.0"
VIAddVersionKey "ProductName" "${PRODUCT}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "FileVersion" "${VERSION_NUM}"
VIAddVersionKey "FileDescription" "${PRODUCT} installer"
VIAddVersionKey "LegalCopyright" "Mumina contributors"

!define MUI_ICON "..\..\icons\icon.ico"
!define MUI_UNICON "..\..\icons\icon.ico"
!define MUI_FINISHPAGE_RUN "$INSTDIR\${EXE}"
!define MUI_FINISHPAGE_RUN_TEXT "Start ${PRODUCT}"

!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Var Relaunch

Function .onInit
  StrCpy $Relaunch 0
  ${GetParameters} $R0
  ClearErrors
  ${GetOptions} $R0 "/UPDATE" $R1
  ${IfNot} ${Errors}
    StrCpy $Relaunch 1
  ${EndIf}
  ClearErrors
  ${GetOptions} $R0 "/R" $R1
  ${IfNot} ${Errors}
    StrCpy $Relaunch 1
  ${EndIf}
  ClearErrors
  ${GetOptions} $R0 "/P" $R1
  ${IfNot} ${Errors}
    SetSilent silent
  ${EndIf}
FunctionEnd

; The updater starts us just before Mumina exits: wait (up to ~15 s) until its executable can
; be replaced.
Function WaitForExit
  StrCpy $R2 0
  ${DoWhile} $R2 < 75
    ClearErrors
    Delete "$INSTDIR\${EXE}"
    ${IfNot} ${Errors}
      ${ExitDo}
    ${EndIf}
    Sleep 200
    IntOp $R2 $R2 + 1
  ${Loop}
FunctionEnd

Section "Install"
  SetOutPath "$INSTDIR"
  Call WaitForExit
  ${If} ${FileExists} "$INSTDIR\${EXE}"
    ${IfNot} ${Silent}
      MessageBox MB_ICONSTOP|MB_OK "${PRODUCT} is still running and could not be updated. Close ${PRODUCT} and run the installer again."
    ${EndIf}
    SetErrorLevel 2
    Abort "${EXE} is still running."
  ${EndIf}

  ; Leftovers of the Tauri-based builds and of the previous version's bundled libraries.
  Delete "$INSTDIR\mumina-desktop.exe"
  ; Leftovers of an in-app update that swapped the program (apps/desktop/src/updater/install.rs).
  Delete "$INSTDIR\${EXE}.old"
  Delete "$INSTDIR\${EXE}.new"
  Delete "$INSTDIR\onnxruntime.dll"
  RMDir /r "$INSTDIR\ffmpeg"
  RMDir /r "$INSTDIR\models"
  RMDir /r "$INSTDIR\resources"

  File /r "${SRCDIR}\*.*"
  WriteUninstaller "$INSTDIR\uninstall.exe"

  CreateShortCut "$SMPROGRAMS\${PRODUCT}.lnk" "$INSTDIR\${EXE}"
  ${IfNot} ${Silent}
    CreateShortCut "$DESKTOP\${PRODUCT}.lnk" "$INSTDIR\${EXE}"
  ${EndIf}

  WriteRegStr HKCU "${UNINSTKEY}" "DisplayName" "${PRODUCT}"
  WriteRegStr HKCU "${UNINSTKEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTKEY}" "DisplayIcon" "$INSTDIR\${EXE}"
  WriteRegStr HKCU "${UNINSTKEY}" "Publisher" "${PRODUCT}"
  WriteRegStr HKCU "${UNINSTKEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTKEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "${UNINSTKEY}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKCU "${UNINSTKEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTKEY}" "NoRepair" 1
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  IntFmt $0 "0x%08X" $0
  WriteRegDWORD HKCU "${UNINSTKEY}" "EstimatedSize" "$0"

  ${If} $Relaunch == 1
    Exec '"$INSTDIR\${EXE}"'
  ${EndIf}
SectionEnd

Section "Uninstall"
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Mumina"
  Delete "$SMPROGRAMS\${PRODUCT}.lnk"
  Delete "$DESKTOP\${PRODUCT}.lnk"
  RMDir /r "$INSTDIR\ffmpeg"
  RMDir /r "$INSTDIR\models"
  Delete "$INSTDIR\${EXE}"
  Delete "$INSTDIR\${EXE}.old"
  Delete "$INSTDIR\${EXE}.new"
  Delete "$INSTDIR\onnxruntime.dll"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "${UNINSTKEY}"
SectionEnd
