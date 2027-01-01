Unicode True
RequestExecutionLevel user
SetCompressor /SOLID zlib
SilentInstall silent
SilentUnInstall silent
AutoCloseWindow true
!include "LogicLib.nsh"
!include "FileFunc.nsh"
!include "xcord-shortcut.nsh"
!ifndef REGKEY
  !define REGKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\X-Cord"
!endif
!ifndef SHORTCUT_NAME
  !define SHORTCUT_NAME "X-Cord"
!endif
!ifndef APPVERSION
  !define APPVERSION "0.1.0"
!endif
!ifndef PAYLOAD
  !error "Pass /DPAYLOAD=absolute-directory"
!endif
!ifndef OUTPUT
  !error "Pass /DOUTPUT=absolute-backend-path"
!endif
Name "X-Cord"
OutFile "${OUTPUT}"
InstallDir "$LOCALAPPDATA\Programs\X-Cord"
InstallDirRegKey HKCU "${REGKEY}" "InstallLocation"
Icon "xcord.ico"
UninstallIcon "xcord.ico"

!macro ProcessGuard PREFIX
Function ${PREFIX}CheckRunning
  System::Store "s"
  StrCpy $R0 2
  System::Call 'kernel32::CreateToolhelp32Snapshot(i 2, i 0) p .r0'
  ${If} $0 != -1
    System::Alloc 556
    Pop $1
    ${If} $1 != 0
      System::Call '*$1(i 556)'
      System::Call 'kernel32::Process32FirstW(p r0, p r1) i .r2 ?e'
      Pop $3
      ${DoWhile} $2 != 0
        System::Call '*$1(&v36, &w260 .r4)'
        ${If} $4 == "x-cord.exe"
          StrCpy $R0 1
          ${Break}
        ${EndIf}
        System::Call 'kernel32::Process32NextW(p r0, p r1) i .r2 ?e'
        Pop $3
      ${Loop}
      ${If} $2 == 0
      ${AndIf} $3 == 18
        StrCpy $R0 0
      ${EndIf}
      System::Free $1
    ${EndIf}
    System::Call 'kernel32::CloseHandle(p r0)'
  ${EndIf}
  Push $R0
  System::Store "l"
  Pop $0
  ${If} $0 != 0
    SetErrorLevel 10
    Abort
  ${EndIf}
FunctionEnd
!macroend
!insertmacro ProcessGuard ""
!insertmacro ProcessGuard "un."

Function .onInit
  SetRegView 32
  Call CheckRunning
FunctionEnd
Function un.onInit
  SetRegView 32
  Call un.CheckRunning
FunctionEnd

Section "Install"
  SetShellVarContext current
  SetOutPath "$INSTDIR"
  File /r "${PAYLOAD}\*.*"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  WriteRegStr HKCU "${REGKEY}" "DisplayName" "X-Cord"
  WriteRegStr HKCU "${REGKEY}" "DisplayVersion" "${APPVERSION}"
  WriteRegStr HKCU "${REGKEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${REGKEY}" "DisplayIcon" "$INSTDIR\x-cord.exe,0"
  WriteRegStr HKCU "${REGKEY}" "UninstallString" '"$INSTDIR\X-Cord-Remove.exe"'
  WriteRegStr HKCU "${REGKEY}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKCU "${REGKEY}" "NoModify" 1
  WriteRegDWORD HKCU "${REGKEY}" "NoRepair" 1
  CreateShortcut "$SMPROGRAMS\${SHORTCUT_NAME}.lnk" "$INSTDIR\x-cord.exe" "" "$INSTDIR\x-cord.exe" 0
  Call RegisterNotificationShortcut
  Pop $0
  ReadRegDWORD $0 HKCU "${REGKEY}" "DesktopShortcut"
  ${If} $0 == 1
    Delete "$DESKTOP\${SHORTCUT_NAME}.lnk"
  ${EndIf}
  WriteRegDWORD HKCU "${REGKEY}" "DesktopShortcut" 0
  ClearErrors
  ${GetOptions} $CMDLINE "/DESKTOP=1" $0
  ${IfNot} ${Errors}
    ClearErrors
    CreateShortcut "$DESKTOP\${SHORTCUT_NAME}.lnk" "$INSTDIR\x-cord.exe" "" "$INSTDIR\x-cord.exe" 0
    ${IfNot} ${Errors}
      WriteRegDWORD HKCU "${REGKEY}" "DesktopShortcut" 1
    ${EndIf}
  ${EndIf}
  SetErrorLevel 0
SectionEnd

Section "Uninstall"
  SetShellVarContext current
  ReadRegDWORD $0 HKCU "${REGKEY}" "DesktopShortcut"
  ${If} $0 == 1
    Delete "$DESKTOP\${SHORTCUT_NAME}.lnk"
  ${EndIf}
  Delete "$SMPROGRAMS\${SHORTCUT_NAME}.lnk"
  Delete "$INSTDIR\x-cord.exe"
  Delete "$INSTDIR\Lucide-LICENSE.txt"
  Delete "$INSTDIR\Bootstrap-Icons-LICENSE.txt"
  Delete "$INSTDIR\X-Cord-Remove.exe"
  Delete "$INSTDIR\uninstall.exe"
  DeleteRegKey HKCU "${REGKEY}"
  RMDir "$INSTDIR"
  SetErrorLevel 0
SectionEnd
