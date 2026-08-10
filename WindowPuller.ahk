#Requires AutoHotkey v2.0
#SingleInstance Force

dll := A_ScriptDir "\VirtualDesktopAccessor.dll"

if !FileExist(dll) {
    MsgBox "VirtualDesktopAccessor.dll not found.`nPlace it in the same folder as this script."
    ExitApp
}

GoToDesktopNumber := DllCall.Bind(dll "\GoToDesktopNumber", "Int")
GetCurrentDesktopNumber := DllCall.Bind(dll "\GetCurrentDesktopNumber", "Int")
GetDesktopCount := DllCall.Bind(dll "\GetDesktopCount", "Int")
MoveWindowToDesktopNumber := DllCall.Bind(dll "\MoveWindowToDesktopNumber", "Ptr", , "Int")

; ------------------------------------------------------
; Remembers the last actual active window
; ------------------------------------------------------

global LastWindow := 0

SetTimer WatchActiveWindow, 100

WatchActiveWindow() {
    global LastWindow

    hwnd := WinExist("A")
    if !hwnd
        return

    class := WinGetClass("ahk_id " hwnd)

    ; Ignores the Desktop, taskbar, and some system windows
    switch class {
        case "Progman", "WorkerW", "Shell_TrayWnd", "Windows.UI.Core.CoreWindow":
            return
    }

    LastWindow := hwnd
}

; ------------------------------------------------------
; Desktop switching (native Windows shortcut)
; ------------------------------------------------------

^#Left::Send "^#{Left}"
^#Right::Send "^#{Right}"

; ------------------------------------------------------
; Move window + follow
; ------------------------------------------------------

^#+Left::MoveWindow(-1)
^#+Right::MoveWindow(1)

MoveWindow(direction)
{
    global GetCurrentDesktopNumber
    global GetDesktopCount
    global MoveWindowToDesktopNumber
    global GoToDesktopNumber
    global LastWindow

    ; Uses the active window if possible,
    ; otherwise the last remembered window.
    hwnd := WinActive("A")
    if !hwnd
        hwnd := LastWindow

    if !hwnd
        return

    current := GetCurrentDesktopNumber()
    count := GetDesktopCount()

    target := current + direction

    if (target < 0 || target >= count)
        return

    ; Moves the window to the target desktop
    MoveWindowToDesktopNumber(hwnd, target)

    ; Lets Windows perform the desktop switch
    ; in order to keep the native animation.
    if (direction < 0)
        Send "^#{Left}"
    else
        Send "^#{Right}"

    ; Wait for the desktop switch to complete
    Sleep 500

    ; Restore focus to the moved window
    try WinActivate("ahk_id " hwnd)
}