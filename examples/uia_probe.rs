//! UI Automation client for tests: reads a NEST window the way a screen
//! reader does (other process, real UIA core) and drives its patterns.
//!
//! Usage: `uia_probe <hwnd> list`
//!        `uia_probe <hwnd> invoke|toggle|select|focus <AutomationId>`
//!        `uia_probe <hwnd> range <AutomationId> <value>`
//!        `uia_probe <hwnd> value <AutomationId> <text>`
//!        `uia_probe <hwnd> focused`
//! Exit code 1 on failure.

use windows::core::BSTR;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
};
use windows::Win32::UI::Accessibility::*;

fn fail(msg: impl std::fmt::Display) -> ! {
    eprintln!("error: {msg}");
    std::process::exit(1);
}

fn children(uia: &IUIAutomation, root: &IUIAutomationElement) -> Vec<IUIAutomationElement> {
    unsafe {
        let cond = uia.CreateTrueCondition().unwrap_or_else(|e| fail(e));
        let all = root
            .FindAll(TreeScope_Children, &cond)
            .unwrap_or_else(|e| fail(e));
        let n = all.Length().unwrap_or(0);
        (0..n).filter_map(|i| all.GetElement(i).ok()).collect()
    }
}

fn describe(e: &IUIAutomationElement) -> String {
    unsafe {
        let name = e.CurrentName().unwrap_or_default();
        let id = e.CurrentAutomationId().unwrap_or_default();
        let ct = e.CurrentControlType().map(|c| c.0).unwrap_or(0);
        let lct = e.CurrentLocalizedControlType().unwrap_or_default();
        let enabled = e.CurrentIsEnabled().map(|b| b.as_bool()).unwrap_or(false);
        let focus = e
            .CurrentHasKeyboardFocus()
            .map(|b| b.as_bool())
            .unwrap_or(false);
        let r = e.CurrentBoundingRectangle().unwrap_or_default();
        let mut patterns = Vec::new();
        if let Ok(p) = e.GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId) {
            patterns.push(format!(
                "toggle={}",
                p.CurrentToggleState().map(|s| s.0).unwrap_or(-1)
            ));
        }
        if let Ok(p) =
            e.GetCurrentPatternAs::<IUIAutomationRangeValuePattern>(UIA_RangeValuePatternId)
        {
            patterns.push(format!(
                "range={}[{}..{}]",
                p.CurrentValue().unwrap_or(f64::NAN),
                p.CurrentMinimum().unwrap_or(f64::NAN),
                p.CurrentMaximum().unwrap_or(f64::NAN)
            ));
        }
        if let Ok(p) =
            e.GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(UIA_SelectionItemPatternId)
        {
            patterns.push(format!(
                "selected={}",
                p.CurrentIsSelected().map(|b| b.as_bool()).unwrap_or(false)
            ));
        }
        if let Ok(p) = e.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId) {
            patterns.push(format!(
                "value={:?}",
                p.CurrentValue().unwrap_or_default().to_string()
            ));
        }
        if e.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId)
            .is_ok()
        {
            patterns.push("invoke".into());
        }
        format!(
            "[{id}] {lct} ({ct}) {name:?} enabled={enabled} focus={focus} rect={},{},{},{} {}",
            r.left,
            r.top,
            r.right - r.left,
            r.bottom - r.top,
            patterns.join(" ")
        )
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let hwnd = args
        .first()
        .and_then(|s| s.parse::<isize>().ok())
        .unwrap_or_else(|| fail("usage: uia_probe <hwnd> <command>"));
    let cmd = args.get(1).map(String::as_str).unwrap_or("list");
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let uia: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)
            .unwrap_or_else(|e| fail(e));
        let root = uia
            .ElementFromHandle(HWND(hwnd as *mut _))
            .unwrap_or_else(|e| fail(e));
        let kids = children(&uia, &root);
        let find = |id: &str| {
            kids.iter()
                .find(|e| e.CurrentAutomationId().map(|s| s == id).unwrap_or(false))
                .cloned()
                .unwrap_or_else(|| fail(format!("no element {id}")))
        };
        let arg = |i: usize| {
            args.get(i)
                .cloned()
                .unwrap_or_else(|| fail("missing argument"))
        };
        match cmd {
            "list" => {
                println!(
                    "window: {:?}",
                    root.CurrentName().unwrap_or_default().to_string()
                );
                for e in &kids {
                    println!("{}", describe(e));
                }
                println!("{} children", kids.len());
            }
            "focused" => {
                let f = uia.GetFocusedElement().unwrap_or_else(|e| fail(e));
                println!("{}", describe(&f));
            }
            "invoke" => {
                let p: IUIAutomationInvokePattern = find(&arg(2))
                    .GetCurrentPatternAs(UIA_InvokePatternId)
                    .unwrap_or_else(|e| fail(e));
                p.Invoke().unwrap_or_else(|e| fail(e));
                println!("invoked");
            }
            "toggle" => {
                let p: IUIAutomationTogglePattern = find(&arg(2))
                    .GetCurrentPatternAs(UIA_TogglePatternId)
                    .unwrap_or_else(|e| fail(e));
                p.Toggle().unwrap_or_else(|e| fail(e));
                println!("toggled");
            }
            "select" => {
                let p: IUIAutomationSelectionItemPattern = find(&arg(2))
                    .GetCurrentPatternAs(UIA_SelectionItemPatternId)
                    .unwrap_or_else(|e| fail(e));
                p.Select().unwrap_or_else(|e| fail(e));
                println!("selected");
            }
            "range" => {
                let v: f64 = arg(3).parse().unwrap_or_else(|_| fail("value"));
                let p: IUIAutomationRangeValuePattern = find(&arg(2))
                    .GetCurrentPatternAs(UIA_RangeValuePatternId)
                    .unwrap_or_else(|e| fail(e));
                p.SetValue(v).unwrap_or_else(|e| fail(e));
                println!("set");
            }
            "value" => {
                let text = args[3..].join(" ");
                let p: IUIAutomationValuePattern = find(&arg(2))
                    .GetCurrentPatternAs(UIA_ValuePatternId)
                    .unwrap_or_else(|e| fail(e));
                p.SetValue(&BSTR::from(text)).unwrap_or_else(|e| fail(e));
                println!("set");
            }
            "focus" => {
                find(&arg(2)).SetFocus().unwrap_or_else(|e| fail(e));
                println!("focused");
            }
            other => fail(format!("unknown command {other}")),
        }
    }
}
