Unicode true
RequestExecutionLevel user
!include "MUI2.nsh"
!include "x64.nsh"
Name "RunnerAuto"
OutFile "RunnerAuto-setup-x64.exe"
InstallDir "$LOCALAPPDATA\RunnerAuto"
SetCompressor /SOLID lzma
SetDateSave off
CRCCheck force
VIProductVersion "@VERSION@.0"
VIAddVersionKey ProductName "RunnerAuto"
VIAddVersionKey ProductVersion "@VERSION@"
VIAddVersionKey FileVersion "@VERSION@"
VIAddVersionKey FileDescription "RunnerAuto Setup"
VIAddVersionKey CompanyName "RunnerAuto"
VIAddVersionKey LegalCopyright "RunnerAuto contributors, MIT"
!define MUI_ICON "runnerauto.ico"
!define MUI_UNICON "runnerauto.ico"
!insertmacro MUI_PAGE_LICENSE "LICENSE"
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "PortugueseBR"
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "Spanish"
!define UNKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\RunnerAuto"

Function .onInit
  ${IfNot} ${RunningX64}
    Abort
  ${EndIf}
FunctionEnd

Section "RunnerAuto"
  SetShellVarContext current
  SetRegView 64
  StrCpy $INSTDIR "$LOCALAPPDATA\RunnerAuto"
  SetOutPath "$INSTDIR"
  File /oname=runnerauto.exe "RunnerAuto-portable.exe"
  File "LICENSE"
  File "README.md"
  File "CHANGELOG.md"
  File "SECURITY.md"
  File "PRIVACY.md"
  SetOutPath "$INSTDIR\LICENSES"
  File /r "LICENSES\*"
  SetOutPath "$INSTDIR"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  CreateShortcut "$SMPROGRAMS\RunnerAuto.lnk" "$INSTDIR\runnerauto.exe"
  WriteRegStr HKCU "${UNKEY}" "DisplayName" "RunnerAuto"
  WriteRegStr HKCU "${UNKEY}" "DisplayVersion" "@VERSION@"
  WriteRegStr HKCU "${UNKEY}" "Publisher" "RunnerAuto"
  WriteRegStr HKCU "${UNKEY}" "DisplayIcon" "$INSTDIR\runnerauto.exe"
  WriteRegStr HKCU "${UNKEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNKEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegDWORD HKCU "${UNKEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNKEY}" "NoRepair" 1
SectionEnd

Section "Uninstall"
  SetShellVarContext current
  SetRegView 64
  StrCpy $INSTDIR "$LOCALAPPDATA\RunnerAuto"
  Delete "$SMPROGRAMS\RunnerAuto.lnk"
  Delete "$INSTDIR\runnerauto.exe"
  Delete "$INSTDIR\uninstall.exe"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\README.md"
  Delete "$INSTDIR\CHANGELOG.md"
  Delete "$INSTDIR\SECURITY.md"
  Delete "$INSTDIR\PRIVACY.md"
  !include "remove-licenses.nsh"
  RMDir "$INSTDIR\LICENSES"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "${UNKEY}"
SectionEnd
