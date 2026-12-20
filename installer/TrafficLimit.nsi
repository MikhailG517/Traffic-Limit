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

; 1.0.1 and later handle WM_APP + 13 by saving state and leaving the
; message loop. WM_CLOSE and the title bar X intentionally hide to tray.
!define TL_EXIT 0x800D
!macro StopService
  closeApp:
    FindWindow $0 "TrafficLimit.Rust.Window"
    StrCmp $0 0 stopSvc
    System::Call 'user32::GetWindowThreadProcessId(p r0, *i .r1) i .r2'
    StrCmp $2 0 closeError
    System::Call 'kernel32::OpenProcess(i 0x101000, i 0, i r1) p .r2'
    StrCmp $2 0 closeError
    ; Check the executable and wait on the process, not on the hidden window.
    System::Call 'kernel32::QueryFullProcessImageNameW(p r2, i 0, w .r3, *i ${NSIS_MAX_STRLEN}) i .r4'
    StrCmp $4 0 closeHandleError
    StrCmp $3 "$INSTDIR\traffic_limit.exe" 0 closeHandleError
    DetailPrint "Завершение Traffic Limit и сохранение статистики…"
    System::Call 'user32::PostMessageW(p r0, i ${TL_EXIT}, p 0, p 0) i .r4'
    StrCmp $4 0 closeHandleError
    System::Call 'kernel32::WaitForSingleObject(p r2, i 15000) i .r4'
    System::Call 'kernel32::CloseHandle(p r2)'
    StrCmp $4 0 closeApp closeError
  closeHandleError:
    System::Call 'kernel32::CloseHandle(p r2)'
  closeError:
    FindWindow $0 "TrafficLimit.Rust.Window"
    StrCmp $0 0 stopSvc
    MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "Traffic Limit не удалось завершить автоматически. Проверьте приложение и повторите попытку." /SD IDCANCEL IDRETRY closeApp
    SetErrorLevel 1
    Abort
  stopSvc:
    System::Call 'advapi32::OpenSCManagerW(p 0, p 0, i 1) p .r0'
    StrCmp $0 0 serviceError
    System::Call 'advapi32::OpenServiceW(p r0, w "TrafficLimitService", i 4) p .r1 ?e'
    Pop $2
    System::Call 'advapi32::CloseServiceHandle(p r0)'
    ${If} $1 == 0
      StrCmp $2 1060 stopped serviceError
    ${EndIf}
    nsExec::Exec '"$SYSDIR\sc.exe" stop TrafficLimitService'
    Pop $0
    System::Alloc 28
    Pop $3
    StrCpy $5 100
  checkSvc:
    System::Call 'advapi32::QueryServiceStatus(p r1, p r3) i .r2'
    StrCpy $4 0
    StrCmp $2 0 finishWait
    System::Call '*$3(i, i .r4)'
    StrCmp $4 1 finishWait
    Sleep 150
    IntOp $5 $5 - 1
    IntCmp $5 0 finishWait finishWait checkSvc
  finishWait:
    System::Free $3
    System::Call 'advapi32::CloseServiceHandle(p r1)'
    StrCmp $4 1 stopped
  serviceError:
    MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "Не удалось дождаться остановки службы Traffic Limit. Повторить?" /SD IDCANCEL IDRETRY stopSvc
    SetErrorLevel 1
    Abort
  stopped:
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
  File "..\assets\fonts\MaterialIcons-LICENSE.txt"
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
  ClearErrors
  CreateShortcut "$SMPROGRAMS\Traffic Limit.lnk" "$INSTDIR\traffic_limit.exe" "--show"
  IfErrors 0 +2
    Abort "Не удалось создать ярлык Traffic Limit."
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

Function .onInit
  ${IfNot} ${IsNativeAMD64}
    MessageBox MB_ICONSTOP "Нужна Windows 11 x64."
    Abort
  ${EndIf}
  SetRegView 64
  StrCpy $INSTDIR "$PROGRAMFILES64\Traffic Limit"
  IfFileExists "$INSTDIR\unins000.exe" 0 done
    MessageBox MB_YESNO|MB_ICONQUESTION "Обнаружен Traffic Limit 1.0.0. Запустить мастер удаления прежней версии? Данные профиля будут сохранены." IDYES removeOld
    Abort
  removeOld:
    ExecWait '"$INSTDIR\unins000.exe" /NORESTART' $0
    Sleep 1000
    IfFileExists "$INSTDIR\unins000.exe" 0 done
    MessageBox MB_ICONSTOP "Прежняя версия всё ещё установлена. Завершите её удаление перед обновлением."
    Abort
  done:
    ; Preserve opt-outs on upgrade. The user can still change either choice.
    ReadRegStr $0 HKLM "${ROOT}" "DisplayVersion"
    ${If} $0 != ""
      ReadRegStr $0 HKCU "${RUN}" "TrafficLimit"
      ${If} $0 == ""
        !insertmacro UnselectSection ${Startup}
      ${EndIf}
      SetShellVarContext all
      IfFileExists "$DESKTOP\Traffic Limit.lnk" +2 0
        SectionSetFlags ${Desktop} 0
    ${EndIf}
FunctionEnd

; Ask the interactive desktop shell to open the app. The fallback shortcut
; supplies --show even when startup with Windows is disabled.
Function .onInstSuccess
  IfSilent done
  SetShellVarContext all
  ClearErrors
  ExecWait '"$INSTDIR\traffic_limit.exe" --launch-desktop' $0
  IfErrors fallback
  StrCmp $0 0 launched
  fallback:
  ClearErrors
  Exec '"$WINDIR\explorer.exe" "$SMPROGRAMS\Traffic Limit.lnk"'
  IfErrors launchError
  launched:
  StrCpy $0 100
  waitWindow:
    FindWindow $1 "TrafficLimit.Rust.Window"
    StrCmp $1 0 0 done
    Sleep 100
    IntOp $0 $0 - 1
    IntCmp $0 0 launchError launchError waitWindow
  launchError:
    MessageBox MB_ICONEXCLAMATION "Установка завершена. Открыть Traffic Limit автоматически не удалось. Используйте ярлык в меню «Пуск»."
  done:
FunctionEnd

Section "Uninstall"
  SetShellVarContext all
  SetRegView 64
  !insertmacro StopService
  IfFileExists "$INSTDIR\traffic_limit.exe" 0 cleaned
  cleanup:
    ClearErrors
    ExecWait '"$INSTDIR\traffic_limit.exe" --remove-firewall-rules' $0
    IfErrors failed
    StrCmp $0 0 cleaned
  failed:
    MessageBox MB_ABORTRETRYIGNORE|MB_ICONEXCLAMATION "Не удалось удалить сетевые правила Traffic Limit. Если продолжить, их придётся удалить вручную в брандмауэре Windows." /SD IDABORT IDRETRY cleanup IDIGNORE cleaned
    SetErrorLevel 1
    Abort
  cleaned:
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
  Delete "$INSTDIR\MaterialIcons-LICENSE.txt"
  Delete "$INSTDIR\OFL.txt"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
SectionEnd
