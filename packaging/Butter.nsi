Unicode true
!include "LogicLib.nsh"
!include "x64.nsh"
Name "Butter"
OutFile "../dist/Butter-Setup.exe"
RequestExecutionLevel user
InstallDir "$LOCALAPPDATA\Programs\Butter"
Icon "../src-tauri/icons/icon.ico"
UninstallIcon "../src-tauri/icons/icon.ico"
SetCompressor /SOLID lzma
AutoCloseWindow true
Page instfiles
UninstPage uninstConfirm
UninstPage instfiles
!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\Butter"
!define RUNTIME_KEY "Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"

Function CheckRuntime
  SetRegView 32
  ReadRegStr $0 HKLM "${RUNTIME_KEY}" "pv"
  ${If} $0 == ""
  ${OrIf} $0 == "0.0.0.0"
    ReadRegStr $0 HKCU "${RUNTIME_KEY}" "pv"
  ${EndIf}
FunctionEnd

; Check every existing file before extracting any part of an update.
; OPEN_EXISTING requests write access without truncating the file.
Function CheckWritable
  IfFileExists "$INSTDIR\$0" 0 done
  System::Call 'kernel32::CreateFileW(w "$INSTDIR\$0", i 0x40000000, i 0, p 0, i 3, i 0, p 0) p.r1'
  ${If} $1 == -1
    MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "Setup cannot replace $0.$\r$\n$\r$\nOpen the ^ menu by the Windows clock, right-click Butter and choose Quit Butter. Then click Retry.$\r$\n$\r$\nIf Butter is already closed, check that you can write to $INSTDIR." IDRETRY retry
    Quit
    retry:
    SetErrors
    Return
  ${EndIf}
  System::Call 'kernel32::CloseHandle(p r1)'
  done:
  ClearErrors
FunctionEnd

Section
  ${Unless} ${RunningX64}
    MessageBox MB_OK|MB_ICONSTOP "Butter requires 64-bit Windows."
    Abort
  ${EndUnless}
  Call CheckRuntime
  ${If} $0 == ""
  ${OrIf} $0 == "0.0.0.0"
    DetailPrint "Installing Microsoft Edge WebView2..."
    InitPluginsDir
    File "/oname=$PLUGINSDIR\MicrosoftEdgeWebview2Setup.exe" "../.build-tools/MicrosoftEdgeWebview2Setup.exe"
    ExecWait '"$PLUGINSDIR\MicrosoftEdgeWebview2Setup.exe" /silent /install' $1
    Call CheckRuntime
    ${If} $0 == ""
    ${OrIf} $0 == "0.0.0.0"
      MessageBox MB_OK|MB_ICONSTOP "Butter needs Microsoft Edge WebView2. Connect to the internet and run setup again."
      Abort
    ${EndIf}
  ${EndIf}
  check_files:
  StrCpy $0 "Butter.exe"
  Call CheckWritable
  IfErrors check_files
  StrCpy $0 "WebView2Loader.dll"
  Call CheckWritable
  IfErrors check_files
  StrCpy $0 "Uninstall.exe"
  Call CheckWritable
  IfErrors check_files
  SetOutPath "$INSTDIR"
  File "../.build-tools/portable/Butter.exe"
  File "../.build-tools/portable/WebView2Loader.dll"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortcut "$DESKTOP\Butter.lnk" "$INSTDIR\Butter.exe"
  CreateShortcut "$SMPROGRAMS\Butter.lnk" "$INSTDIR\Butter.exe"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayName" "Butter"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayIcon" "$INSTDIR\Butter.exe"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  Exec '"$INSTDIR\Butter.exe"'
SectionEnd

Section "Uninstall"
  ClearErrors
  Delete "$INSTDIR\Butter.exe"
  IfErrors 0 +3
    MessageBox MB_OK "Choose Quit Butter from the tray icon by the clock, then uninstall again."
    Abort
  Delete "$INSTDIR\WebView2Loader.dll"
  Delete "$DESKTOP\Butter.lnk"
  Delete "$SMPROGRAMS\Butter.lnk"
  ReadRegStr $0 HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Butter"
  ${If} $0 == '"$INSTDIR\Butter.exe" --background'
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Butter"
  ${EndIf}
  DeleteRegKey HKCU "${UNINSTALL_KEY}"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
SectionEnd
