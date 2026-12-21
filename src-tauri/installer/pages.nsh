; Atelier's own look for the installer and the uninstaller, as in the design's
; "11 Installer". Only the pages are ours: Tauri's script still does all the
; installing, updating and removing.
;
; Tauri's script inserts MUI_PAGE_WELCOME, MUI_PAGE_DIRECTORY and so on. This
; file replaces those macros before they're used. If a Tauri update renames
; them, the build stops with an error instead of shipping something half-done.
;
; Sizes are for 100% scaling. "At" scales them to the screen.

!include nsDialogs.nsh
!include WinMessages.nsh

!define AT_CANVAS "111214"
!define AT_RAISED "282A2F"
!define AT_LINE "747985"
!define AT_TEXT "F5F5F7"
!define AT_TEXT2 "B9BCC5"
!define AT_TEXT3 "989CA7"

!define AT_WIDTH 720
!define AT_HEIGHT 440
; The page is above, the buttons below.
!define AT_PAGE 324

Var AtDpi
Var AtX
Var AtY
Var AtW
Var AtH
Var AtPage
Var AtControl
Var AtPicture
Var AtTitleFont
Var AtBodyFont
Var AtSmallFont
Var AtTitle
Var AtBody
Var AtFolder
Var AtDesktop
Var AtDesktopBox
Var AtUpdating
Var AtBrand

!macro AtScale OUT VALUE
  IntOp ${OUT} ${VALUE} * $AtDpi
  IntOp ${OUT} ${OUT} / 96
!macroend

!macro AtPlace X Y W H
  !insertmacro AtScale $AtX ${X}
  !insertmacro AtScale $AtY ${Y}
  !insertmacro AtScale $AtW ${W}
  !insertmacro AtScale $AtH ${H}
!macroend

; A plain piece of text or color on the page. Leaves it in $AtControl.
!macro AtStatic PARENT X Y W H TEXT FONT COLOR BACKGROUND
  !insertmacro AtPlace ${X} ${Y} ${W} ${H}
  System::Call 'user32::CreateWindowExW(i 0, w "STATIC", w "${TEXT}", i ${WS_CHILD}|${WS_VISIBLE}, i $AtX, i $AtY, i $AtW, i $AtH, p ${PARENT}, p 0, p 0, p 0) p .s'
  Pop $AtControl
  SetCtlColors $AtControl ${COLOR} ${BACKGROUND}
  SendMessage $AtControl ${WM_SETFONT} ${FONT} 1
!macroend

!define /ifndef SS_ICON 0x3
!define /ifndef SS_REALSIZECONTROL 0x40
!define /ifndef STM_SETICON 0x170

!macro AtPictureAt X Y SIZE FILE
  !insertmacro AtPlace ${X} ${Y} ${SIZE} ${SIZE}
  System::Call 'user32::LoadImageW(p 0, w "$PLUGINSDIR\${FILE}", i 1, i $AtW, i $AtH, i 0x10) p .s'
  Pop $AtPicture
  System::Call 'user32::CreateWindowExW(i 0, w "STATIC", w "", i ${WS_CHILD}|${WS_VISIBLE}|${SS_ICON}|${SS_REALSIZECONTROL}, i $AtX, i $AtY, i $AtW, i $AtH, p $AtPage, p 0, p 0, p 0) p .s'
  Pop $AtControl
  SetCtlColors $AtControl "" ${AT_CANVAS}
  SendMessage $AtControl ${STM_SETICON} $AtPicture 0
!macroend

!macro AtLineTo FROM TO
  !define /math AT_LENGTH ${TO} - ${FROM}
  !insertmacro AtStatic $AtPage 47 ${FROM} 2 ${AT_LENGTH} "" 0 ${AT_LINE} ${AT_LINE}
  !undef AT_LENGTH
!macroend

; The line with a stop per page. The page you're on has the large dot.
!macro AtTrack FIRST SECOND THIRD
  !insertmacro AtStop 100 ${FIRST} 0
  !insertmacro AtStop 180 ${SECOND} AT_AFTER_FIRST
  !if ${THIRD} != none
    !insertmacro AtStop 260 ${THIRD} AT_AFTER_SECOND
    !insertmacro AtLineTo ${AT_FROM} ${AT_PAGE}
  !else
    !insertmacro AtLineTo ${AT_FROM} ${AT_PAGE}
  !endif
  !undef AT_FROM
!macroend

!macro AtStop CENTER KIND UNUSED
  !if ${KIND} == here
    !define AT_HALF 22
    !define AT_FILE stop-here.ico
  !else
    !define AT_HALF 12
    !define AT_FILE stop.ico
  !endif
  !ifndef AT_FROM
    !define AT_FROM 0
  !endif
  !define /math AT_TOP ${CENTER} - ${AT_HALF}
  !define /math AT_BOTTOM ${CENTER} + ${AT_HALF}
  !define /math AT_SIDE 2 * ${AT_HALF}
  !define /math AT_LEFT 48 - ${AT_HALF}
  !insertmacro AtLineTo ${AT_FROM} ${AT_TOP}
  !insertmacro AtPictureAt ${AT_LEFT} ${AT_TOP} ${AT_SIDE} ${AT_FILE}
  !undef AT_FROM
  !define AT_FROM ${AT_BOTTOM}
  !undef AT_TOP
  !undef AT_BOTTOM
  !undef AT_SIDE
  !undef AT_LEFT
  !undef AT_HALF
  !undef AT_FILE
!macroend

!macro AtWords TITLE BODY
  !insertmacro AtStatic $AtPage 104 74 380 44 "${TITLE}" $AtTitleFont ${AT_TEXT} ${AT_CANVAS}
  StrCpy $AtTitle $AtControl
  !insertmacro AtStatic $AtPage 104 124 370 44 "${BODY}" $AtBodyFont ${AT_TEXT2} ${AT_CANVAS}
  StrCpy $AtBody $AtControl
!macroend

!macro AtLogo
  !insertmacro AtPictureAt 504 100 160 logo.ico
!macroend

; Windows' own dark controls, where Windows has them (1903 and newer). On older
; ones the buttons are simply light.
!macro AtDark CONTROL THEME
  System::Call 'uxtheme::#133(p ${CONTROL}, i 1)'
  System::Call 'uxtheme::SetWindowTheme(p ${CONTROL}, w "${THEME}", p 0)'
!macroend

!macro AtDarkButton CONTROL
  !insertmacro AtDark ${CONTROL} "DarkMode_Explorer"
  ; What shows around its round corners.
  SetCtlColors ${CONTROL} ${AT_TEXT} ${AT_CANVAS}
!macroend

; One of the window's own buttons: 1 goes on, 2 cancels.
!macro AtButton ID X W TEXT
  GetDlgItem $AtControl $HWNDPARENT ${ID}
  !insertmacro AtPlace ${X} 340 ${W} 34
  System::Call 'user32::SetWindowPos(p $AtControl, p 0, i $AtX, i $AtY, i $AtW, i $AtH, i 0x14)'
  SendMessage $AtControl ${WM_SETTEXT} 0 "STR:${TEXT}"
  SendMessage $AtControl ${WM_SETFONT} $AtSmallFont 1
  EnableWindow $AtControl 1
  ShowWindow $AtControl ${SW_SHOW}
!macroend

!macro AtHide ID
  GetDlgItem $AtControl $HWNDPARENT ${ID}
  ShowWindow $AtControl ${SW_HIDE}
!macroend

; What the installer and the uninstaller share. UN is "un." for the second.
!macro AtFunctions UN

Function ${UN}AtWindow
  System::Call 'user32::GetDpiForWindow(p $HWNDPARENT) i .r0'
  StrCpy $AtDpi $0
  ${If} $AtDpi = 0
  ${OrIf} $AtDpi == "error"
    StrCpy $AtDpi 96
  ${EndIf}

  InitPluginsDir
  File "/oname=$PLUGINSDIR\logo.ico" "${TAURIDIR}\installer\logo.ico"
  File "/oname=$PLUGINSDIR\stop.ico" "${TAURIDIR}\installer\stop.ico"
  File "/oname=$PLUGINSDIR\stop-here.ico" "${TAURIDIR}\installer\stop-here.ico"

  CreateFont $AtTitleFont "Segoe UI Semibold" 23 600
  CreateFont $AtBodyFont "Segoe UI" 11 400
  CreateFont $AtSmallFont "Segoe UI" 10 400

  ; A dark title bar and dark buttons.
  System::Call 'uxtheme::#135(i 2)'
  System::Call 'dwmapi::DwmSetWindowAttribute(p $HWNDPARENT, i 20, *i 1, i 4)'
  ; On Windows 11 the title bar takes the page's color, also for people whose
  ; title bars have an accent color. Blue, green, red again.
  System::Call 'dwmapi::DwmSetWindowAttribute(p $HWNDPARENT, i 35, *i 0x141211, i 4)'
  System::Call 'dwmapi::DwmSetWindowAttribute(p $HWNDPARENT, i 36, *i 0xC5BCB9, i 4)'
  SetCtlColors $HWNDPARENT ${AT_TEXT} ${AT_CANVAS}

  ; The classic header, lines and small print.
  !insertmacro AtHide 1028
  !insertmacro AtHide 1034
  !insertmacro AtHide 1035
  !insertmacro AtHide 1036
  !insertmacro AtHide 1037
  !insertmacro AtHide 1038
  !insertmacro AtHide 1039
  !insertmacro AtHide 1045
  !insertmacro AtHide 1046
  !insertmacro AtHide 1256
  ; "Back" has nowhere to go. NSIS shows it again on its own, so it's also moved
  ; out of the window.
  !insertmacro AtHide 3
  System::Call 'user32::SetWindowPos(p $AtControl, p 0, i -2000, i 0, i 1, i 1, i 0x14)'

  ; The window in its new size, in the middle of its screen.
  !insertmacro AtPlace 0 0 ${AT_WIDTH} ${AT_HEIGHT}
  System::Call '*(i 0, i 0, i $AtW, i $AtH) p .r1'
  System::Call 'user32::GetWindowLongW(p $HWNDPARENT, i -16) i .r2'
  System::Call 'user32::AdjustWindowRectExForDpi(p r1, i r2, i 0, i 0, i $AtDpi)'
  System::Call '*$1(i .r3, i .r4, i .r5, i .r6)'
  System::Free $1
  IntOp $5 $5 - $3
  IntOp $6 $6 - $4
  System::Call '*(i 40, i 0, i 0, i 0, i 0, i 0, i 0, i 0, i 0, i 0) p .r1'
  System::Call 'user32::MonitorFromWindow(p $HWNDPARENT, i 2) p .r2'
  System::Call 'user32::GetMonitorInfoW(p r2, p r1)'
  System::Call '*$1(i, i, i, i, i, i .r2, i .r3, i .r4, i .r7, i)'
  System::Free $1
  IntOp $2 $2 + $4
  IntOp $2 $2 - $5
  IntOp $2 $2 / 2
  IntOp $3 $3 + $7
  IntOp $3 $3 - $6
  IntOp $3 $3 / 2
  System::Call 'user32::SetWindowPos(p $HWNDPARENT, p 0, i r2, i r3, i r5, i r6, i 0x14)'

  ; Pages fill the window down to the buttons.
  GetDlgItem $AtControl $HWNDPARENT 1018
  !insertmacro AtPlace 0 0 ${AT_WIDTH} ${AT_PAGE}
  System::Call 'user32::SetWindowPos(p $AtControl, p 0, i 0, i 0, i $AtW, i $AtH, i 0x14)'
  !define /math AT_REST ${AT_HEIGHT} - ${AT_PAGE}
  !insertmacro AtStatic $HWNDPARENT 47 ${AT_PAGE} 2 ${AT_REST} "" 0 ${AT_LINE} ${AT_LINE}
  !undef AT_REST

  GetDlgItem $AtControl $HWNDPARENT 1
  !insertmacro AtDarkButton $AtControl
  GetDlgItem $AtControl $HWNDPARENT 2
  !insertmacro AtDarkButton $AtControl
FunctionEnd

; The page with the progress bar is Windows' own dialog, dressed up.
Function ${UN}AtProgress
  FindWindow $AtPage "#32770" "" $HWNDPARENT
  !insertmacro AtPlace 0 0 ${AT_WIDTH} ${AT_PAGE}
  System::Call 'user32::SetWindowPos(p $AtPage, p 0, i 0, i 0, i $AtW, i $AtH, i 0x14)'
  SetCtlColors $AtPage ${AT_TEXT} ${AT_CANVAS}

  GetDlgItem $AtControl $AtPage 1016
  ShowWindow $AtControl ${SW_HIDE}
  GetDlgItem $AtControl $AtPage 1027
  ShowWindow $AtControl ${SW_HIDE}

  GetDlgItem $AtControl $AtPage 1004
  System::Call 'uxtheme::SetWindowTheme(p $AtControl, w "", w "")'
  !insertmacro AtPlace 104 186 360 6
  System::Call 'user32::SetWindowPos(p $AtControl, p 0, i $AtX, i $AtY, i $AtW, i $AtH, i 0x14)'
  ; No sunken border. Colors here are blue, green, red.
  System::Call 'user32::SetWindowLongW(p $AtControl, i -20, i 0)'
  SendMessage $AtControl 0x409 0 0xF7F5F5
  SendMessage $AtControl 0x2001 0 0x2F2A28

  GetDlgItem $AtControl $AtPage 1006
  !insertmacro AtPlace 104 204 360 20
  System::Call 'user32::SetWindowPos(p $AtControl, p 0, i $AtX, i $AtY, i $AtW, i $AtH, i 0x14)'
  SetCtlColors $AtControl ${AT_TEXT3} ${AT_CANVAS}
  SendMessage $AtControl ${WM_SETFONT} $AtSmallFont 1

  !insertmacro AtHide 1
  !insertmacro AtHide 2
  !insertmacro AtLogo
FunctionEnd

!macroend

!insertmacro AtFunctions ""
!insertmacro AtFunctions "un."

!define MUI_CUSTOMFUNCTION_GUIINIT AtWindow
!define MUI_CUSTOMFUNCTION_UNGUIINIT un.AtWindow

!macro AtForgetPageSettings
  !insertmacro MUI_UNSET MUI_PAGE_CUSTOMFUNCTION_PRE
  !insertmacro MUI_UNSET MUI_PAGE_CUSTOMFUNCTION_SHOW
  !insertmacro MUI_UNSET MUI_PAGE_CUSTOMFUNCTION_LEAVE
!macroend

; ---------------------------------------------------------------- 1 Install

!macroundef MUI_PAGE_WELCOME
!macro MUI_PAGE_WELCOME
  !insertmacro AtForgetPageSettings
  Page custom AtInstall AtInstallLeave

  Function AtInstall
    ${If} $PassiveMode = 1
      Abort
    ${EndIf}
    ReadRegStr $0 SHCTX "${UNINSTKEY}" "DisplayVersion"
    StrCpy $AtUpdating 0
    ${If} $0 != ""
      StrCpy $AtUpdating 1
    ${EndIf}

    nsDialogs::Create 1018
    Pop $AtPage
    SetCtlColors $AtPage ${AT_TEXT} ${AT_CANVAS}
    !insertmacro AtTrack here stop stop
    !insertmacro AtLogo

    ${If} $AtUpdating = 1
      !insertmacro AtWords "Update Atelier" "Version ${VERSION}. Your games, hours and settings stay."
      !insertmacro AtButton 1 104 92 "Update"
    ${Else}
      !insertmacro AtWords "Install Atelier" "All your games in one simple place."
      !insertmacro AtButton 1 104 92 "Install"
    ${EndIf}
    !insertmacro AtButton 2 208 92 "Cancel"

    !insertmacro AtStatic $AtPage 104 172 360 20 "Folder" $AtSmallFont ${AT_TEXT} ${AT_CANVAS}
    !insertmacro AtPlace 104 196 276 28
    ${NSD_CreateDirRequest} $AtX $AtY $AtW $AtH "$INSTDIR"
    Pop $AtFolder
    SetCtlColors $AtFolder ${AT_TEXT} ${AT_RAISED}
    SendMessage $AtFolder ${WM_SETFONT} $AtSmallFont 1
    !insertmacro AtDark $AtFolder "DarkMode_CFD"
    !insertmacro AtPlace 388 196 84 28
    ${NSD_CreateButton} $AtX $AtY $AtW $AtH "Change"
    Pop $AtControl
    SendMessage $AtControl ${WM_SETFONT} $AtSmallFont 1
    !insertmacro AtDarkButton $AtControl
    ${NSD_OnClick} $AtControl AtChangeFolder

    ; An update keeps the folder and the shortcuts as they are.
    ${If} $AtUpdating = 1
      SendMessage $AtFolder ${EM_SETREADONLY} 1 0
      EnableWindow $AtControl 0
      StrCpy $AtDesktop 0
    ${Else}
      ; Windows doesn't color a checkbox's own words, so it's only as wide as
      ; its box. Screen readers still read them.
      !insertmacro AtPlace 104 244 14 20
      ${NSD_CreateCheckbox} $AtX $AtY $AtW $AtH "Add a shortcut to the desktop"
      Pop $AtDesktopBox
      SetCtlColors $AtDesktopBox ${AT_TEXT} ${AT_CANVAS}
      !insertmacro AtDark $AtDesktopBox "DarkMode_Explorer"
      ${If} $AtDesktop != 0
        ${NSD_Check} $AtDesktopBox
      ${EndIf}
      !insertmacro AtPlace 130 244 330 20
      ${NSD_CreateLabel} $AtX $AtY $AtW $AtH "Add a shortcut to the desktop"
      Pop $AtControl
      SetCtlColors $AtControl ${AT_TEXT} ${AT_CANVAS}
      SendMessage $AtControl ${WM_SETFONT} $AtSmallFont 1
      ${NSD_OnClick} $AtControl AtDesktopWords
    ${EndIf}

    GetDlgItem $AtControl $HWNDPARENT 1
    ${NSD_SetFocus} $AtControl
    nsDialogs::Show
  FunctionEnd

  Function AtDesktopWords
    Pop $0
    SendMessage $AtDesktopBox ${BM_CLICK} 0 0
  FunctionEnd

  Function AtChangeFolder
    Pop $0
    ${NSD_GetText} $AtFolder $0
    nsDialogs::SelectFolderDialog "Where should Atelier go?" "$0"
    Pop $0
    ${If} $0 != error
      ; Never loose files in a folder with other things.
      ${GetFileName} $0 $1
      ${If} $1 != "${PRODUCTNAME}"
        StrCpy $0 "$0\${PRODUCTNAME}"
      ${EndIf}
      ${NSD_SetText} $AtFolder $0
    ${EndIf}
  FunctionEnd

  Function AtInstallLeave
    ${If} $AtUpdating = 0
      ${NSD_GetState} $AtDesktopBox $AtDesktop
      ${NSD_GetText} $AtFolder $0
      ; A full path on a drive that can be written to.
      StrCpy $1 $0 1 1
      StrCpy $2 0
      ${If} $1 == ":"
        ClearErrors
        CreateDirectory "$0"
        ${IfNot} ${Errors}
          StrCpy $2 1
        ${EndIf}
      ${EndIf}
      ${If} $2 = 0
        MessageBox MB_ICONEXCLAMATION|MB_OK "Atelier can’t be installed in this folder. Choose another one."
        Abort
      ${EndIf}
      StrCpy $INSTDIR $0
    ${EndIf}
    ; Tauri's next page asks whether to uninstall the old version first. That's
    ; never needed, so it's answered the way the automatic updater does. The
    ; page after it takes this back.
    StrCpy $AtBrand 1
    StrCpy $PassiveMode 1
    StrCpy $UpdateMode 1
  FunctionEnd
!macroend

!macroundef MUI_PAGE_DIRECTORY
!macro MUI_PAGE_DIRECTORY
  !insertmacro AtForgetPageSettings
  Page custom AtAnswered

  Function AtAnswered
    ${If} $AtBrand = 1
      StrCpy $AtBrand 0
      StrCpy $PassiveMode 0
      StrCpy $UpdateMode 0
    ${EndIf}
    Abort
  FunctionEnd
!macroend

; ------------------------------------------------------------- 2 Installing

!macroundef MUI_PAGE_INSTFILES
!macro MUI_PAGE_INSTFILES
  !insertmacro AtForgetPageSettings
  !define MUI_PAGE_CUSTOMFUNCTION_SHOW AtInstalling
  !insertmacro MUI_PAGE_INIT
  !insertmacro MUI_PAGEDECLARATION_INSTFILES
  AutoCloseWindow true

  Function AtInstalling
    Call AtProgress
    !insertmacro AtTrack stop here stop
    ${If} $AtUpdating = 1
      !insertmacro AtWords "Updating" "This only takes a moment."
    ${Else}
      !insertmacro AtWords "Installing" "This only takes a moment."
    ${EndIf}
  FunctionEnd
!macroend

; ------------------------------------------------------------------- 3 Done

!macroundef MUI_PAGE_FINISH
!macro MUI_PAGE_FINISH
  !insertmacro AtForgetPageSettings
  Page custom AtDone AtDoneLeave

  Function AtDone
    ${If} $PassiveMode = 1
      Abort
    ${EndIf}
    nsDialogs::Create 1018
    Pop $AtPage
    SetCtlColors $AtPage ${AT_TEXT} ${AT_CANVAS}
    !insertmacro AtTrack stop stop here
    !insertmacro AtLogo
    ${If} $AtUpdating = 1
      !insertmacro AtWords "You’re up to date" "Atelier is now version ${VERSION}."
    ${Else}
      !insertmacro AtWords "You’re all set" "Atelier is installed. You’ll also find it in the Start menu."
    ${EndIf}
    !insertmacro AtButton 1 104 124 "Open Atelier"
    ${NSD_SetFocus} $AtControl
    !insertmacro AtButton 2 240 92 "Close"
    nsDialogs::Show
  FunctionEnd

  Function AtDoneLeave
    Call RunMainBinary
  FunctionEnd
!macroend

; --------------------------------------------------------------- Uninstaller

!macroundef MUI_UNPAGE_CONFIRM
!macro MUI_UNPAGE_CONFIRM
  !insertmacro AtForgetPageSettings
  UninstPage custom un.AtRemove un.AtRemoveLeave

  Function un.AtRemove
    ${If} $PassiveMode = 1
      Abort
    ${EndIf}
    nsDialogs::Create 1018
    Pop $AtPage
    SetCtlColors $AtPage ${AT_TEXT} ${AT_CANVAS}
    !insertmacro AtTrack here stop none
    !insertmacro AtLogo
    !insertmacro AtWords "Remove Atelier?" "Your games stay installed. Only Atelier goes."
    !insertmacro AtPlace 104 184 14 20
    ${NSD_CreateCheckbox} $AtX $AtY $AtW $AtH "Also delete my hours and settings"
    Pop $DeleteAppDataCheckbox
    SetCtlColors $DeleteAppDataCheckbox ${AT_TEXT} ${AT_CANVAS}
    !insertmacro AtDark $DeleteAppDataCheckbox "DarkMode_Explorer"
    ${If} $DeleteAppDataCheckboxState = 1
      ${NSD_Check} $DeleteAppDataCheckbox
    ${EndIf}
    !insertmacro AtPlace 130 184 330 20
    ${NSD_CreateLabel} $AtX $AtY $AtW $AtH "Also delete my hours and settings"
    Pop $AtControl
    SetCtlColors $AtControl ${AT_TEXT} ${AT_CANVAS}
    SendMessage $AtControl ${WM_SETFONT} $AtSmallFont 1
    ${NSD_OnClick} $AtControl un.AtRemoveWords
    !insertmacro AtButton 1 104 92 "Remove"
    !insertmacro AtButton 2 208 92 "Cancel"
    ; Enter doesn't remove anything by accident.
    ${NSD_SetFocus} $AtControl
    nsDialogs::Show
  FunctionEnd

  Function un.AtRemoveWords
    Pop $0
    SendMessage $DeleteAppDataCheckbox ${BM_CLICK} 0 0
  FunctionEnd

  Function un.AtRemoveLeave
    ${NSD_GetState} $DeleteAppDataCheckbox $DeleteAppDataCheckboxState
  FunctionEnd
!macroend

!macroundef MUI_UNPAGE_INSTFILES
!macro MUI_UNPAGE_INSTFILES
  !insertmacro AtForgetPageSettings
  !define MUI_PAGE_CUSTOMFUNCTION_SHOW un.AtRemoving
  !insertmacro MUI_UNPAGE_INIT
  !insertmacro MUI_PAGEDECLARATION_INSTFILES

  Function un.AtRemoving
    Call un.AtProgress
    !insertmacro AtTrack stop here none
    !insertmacro AtWords "Removing Atelier" "This only takes a moment."
  FunctionEnd
!macroend

; Shown on the last uninstall page, which stays open.
!macro AtRemoved
  ${If} $PassiveMode <> 1
  ${AndIf} $UpdateMode <> 1
  ${AndIfNot} ${Silent}
    SetDetailsPrint none
    SendMessage $AtTitle ${WM_SETTEXT} 0 "STR:Atelier is removed"
    SendMessage $AtBody ${WM_SETTEXT} 0 "STR:Your games are still where they were."
    GetDlgItem $AtControl $AtPage 1006
    ShowWindow $AtControl ${SW_HIDE}
    GetDlgItem $AtControl $AtPage 1004
    ShowWindow $AtControl ${SW_HIDE}
    !insertmacro AtButton 1 104 92 "Close"
  ${EndIf}
!macroend
