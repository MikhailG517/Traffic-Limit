Unicode true
!include "MUI2.nsh"
!include "x64.nsh"
!include "LogicLib.nsh"
!include "Sections.nsh"
!define ROOT "Software\Microsoft\Windows\CurrentVersion\Uninstall\TrafficLimit"
!define RUN "Software\Microsoft\Windows\CurrentVersion\Run"
Name "Traffic Limit ${VERSION}"
OutFile "..\dist\TrafficLimit-Setup-${VERSION}.exe"
InstallDir "$PROGRAMFILES64\Traffic Limit"
RequestExecutionLevel admin
SetCompressor /SOLID lzma
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "Traffic Limit"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "FileDescription" "Установка Traffic Limit"
VIAddVersionKey "LegalCopyright" "Traffic Limit"
!define MUI_ICON "..\assets\traffic_limit.ico"
!define MUI_UNICON "..\assets\traffic_limit.ico"
!define MUI_ABORTWARNING
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "Russian"

Function .onInit
  ${IfNot} ${IsNativeAMD64}
    MessageBox MB_ICONSTOP "Нужна Windows 11 x64."
    Abort
  ${EndIf}
  SetRegView 64
  StrCpy $INSTDIR "$PROGRAMFILES64\Traffic Limit"
  IfFileExists "$INSTDIR\unins000.exe" 0 done
    MessageBox MB_YESNO|MB_ICONQUESTION "Обнаружен Traffic Limit 1.0.0. Завершите программу в трее. Запустить мастер удаления прежней версии? Данные профиля будут сохранены." IDYES removeOld
    Abort
  removeOld:
    ExecWait '"$INSTDIR\unins000.exe" /NORESTART' $0
    Sleep 1000
    IfFileExists "$INSTDIR\unins000.exe" 0 done
    MessageBox MB_ICONSTOP "Прежняя версия всё ещё установлена. Завершите её удаление перед обновлением."
    Abort
  done:
FunctionEnd

!macro StopService
  retry:
  FindWindow $0 "TrafficLimit.Rust.Window"
  ${If} $0 != 0
    MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "Завершите Traffic Limit через меню в трее и нажмите «Повторить»." IDRETRY retry
    Abort
  ${EndIf}
  nsExec::Exec '"$SYSDIR\sc.exe" stop TrafficLimitService'
  Pop $0
  ${If} $0 == 0
    Sleep 1800
  ${EndIf}
!macroend

Section "Traffic Limit и служба" Core
  SectionIn RO
  SetRegView 64
  SetShellVarContext all
  !insertmacro StopService
  SetOutPath "$INSTDIR"
  File "..\build\traffic_limit.exe"
  File "..\build\TrafficLimitService.exe"
  !ifdef DYNAMIC_LOADER
    File "..\build\WebView2Loader.dll"
  !endif
  File "..\third_party\WinDivert\x64\WinDivert.dll"
  ; 1.0.1 ships this same kernel driver. It may still be open while upgrading.
  SetOverwrite off
  File "..\third_party\WinDivert\x64\WinDivert64.sys"
  SetOverwrite on
  File /oname=WinDivert-LICENSE.txt "..\third_party\WinDivert\LICENSE"
  File "..\assets\fonts\OFL.txt"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  WriteRegStr HKLM "${ROOT}" "DisplayName" "Traffic Limit"
  WriteRegStr HKLM "${ROOT}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKLM "${ROOT}" "DisplayIcon" "$INSTDIR\traffic_limit.exe"
  WriteRegStr HKLM "${ROOT}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegDWORD HKLM "${ROOT}" "NoModify" 1
  WriteRegDWORD HKLM "${ROOT}" "NoRepair" 1
  nsExec::Exec '"$SYSDIR\sc.exe" create TrafficLimitService binPath= "\"$INSTDIR\TrafficLimitService.exe\"" start= auto DisplayName= "Traffic Limit Service"'
  Pop $0
  ${If} $0 == 1073
    nsExec::Exec '"$SYSDIR\sc.exe" config TrafficLimitService binPath= "\"$INSTDIR\TrafficLimitService.exe\"" start= auto'
    Pop $0
  ${EndIf}
  ${If} $0 == 0
    nsExec::Exec '"$SYSDIR\sc.exe" start TrafficLimitService'
    Pop $0
  ${EndIf}
  ${If} $0 != 0
    MessageBox MB_ICONSTOP "Не удалось запустить службу Traffic Limit. Код $0. Проверьте журнал Windows и повторите установку."
    SetErrorLevel 1
    Abort
  ${EndIf}
  CreateShortcut "$SMPROGRAMS\Traffic Limit.lnk" "$INSTDIR\traffic_limit.exe" "--show"
SectionEnd
Section "Ярлык на рабочем столе" Desktop
  SetShellVarContext all
  CreateShortcut "$DESKTOP\Traffic Limit.lnk" "$INSTDIR\traffic_limit.exe" "--show"
SectionEnd
Section "Запускать вместе с Windows" Startup
  WriteRegStr HKCU "${RUN}" "TrafficLimit" '"$INSTDIR\traffic_limit.exe" --autostart'
SectionEnd
Section -Finish
  ${IfNot} ${SectionIsSelected} ${Startup}
    DeleteRegValue HKCU "${RUN}" "TrafficLimit"
  ${EndIf}
SectionEnd

Section "Uninstall"
  SetShellVarContext all
  SetRegView 64
  !insertmacro StopService
  nsExec::Exec '"$SYSDIR\sc.exe" delete TrafficLimitService'
  Pop $0
  DeleteRegKey HKLM "${ROOT}"
  DeleteRegValue HKCU "${RUN}" "TrafficLimit"
  Delete "$SMPROGRAMS\Traffic Limit.lnk"
  Delete "$DESKTOP\Traffic Limit.lnk"
  Delete "$INSTDIR\traffic_limit.exe"
  Delete "$INSTDIR\TrafficLimitService.exe"
  Delete "$INSTDIR\WebView2Loader.dll"
  Delete "$INSTDIR\WinDivert.dll"
  Delete /REBOOTOK "$INSTDIR\WinDivert64.sys"
  Delete "$INSTDIR\WinDivert-LICENSE.txt"
  Delete "$INSTDIR\OFL.txt"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
SectionEnd
