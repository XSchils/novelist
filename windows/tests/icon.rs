use windows::Win32::UI::Shell::ExtractIconExW;
use windows::core::HSTRING;

#[test]
fn exe_has_the_icon() {
    // With index -1 and no outputs, ExtractIconExW counts the icons the shell
    // sees in the file: the Start menu and taskbar show the first one.
    let exe = HSTRING::from(env!("CARGO_BIN_EXE_novelist"));
    assert_eq!(unsafe { ExtractIconExW(&exe, -1, None, None, 0) }, 1);
}
