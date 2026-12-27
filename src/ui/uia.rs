//! UI Automation for the NEST windows drawn with Direct2D (settings window,
//! GRID picker, dialogs): screen readers (Narrator, NVDA), Windows voice
//! access and test tools see each drawn control as a real element with a
//! name, a role, bounds, keyboard focus and the matching pattern.
//!
//! A window describes its controls as a flat list of [`Node`]s (recomputed
//! on demand from its own state, so the tree is never out of date) and
//! performs [`Act`]ions on them. This module turns that description into
//! UIA providers: a fragment root per window, one fragment per node.
//!
//! * Patterns: Invoke (buttons), Toggle (switches), RangeValue (sliders),
//!   SelectionItem (navigation, segmented options), Value (GRID size,
//!   colour square); list items (desktop icons, container items) have
//!   Invoke (open) and SelectionItem, with their type and position.
//! * Actions requested by a client are posted to the window and run from
//!   its message loop, never inside the UIA call (a button may close the
//!   window).
//! * Native EDIT controls stay native; [`name_native`] gives them a name.
//! * Providers are created on demand and hold only the window handle and
//!   the node key: no cache, no background thread.

// Win32 constant names (UIA_NamePropertyId, ...) used as patterns.
#![allow(non_upper_case_globals)]

use std::cell::RefCell;

use windows::core::{implement, Error, Result, BSTR, HRESULT, HSTRING, PCWSTR, VARIANT};
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::{ClientToScreen, ScreenToClient};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER, SAFEARRAY};
use windows::Win32::System::Ole::{SafeArrayCreateVector, SafeArrayPutElement};
use windows::Win32::System::Variant::VT_I4;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::{
    IsWindow, PostMessageW, CHILDID_SELF, OBJID_CLIENT, WM_APP,
};

use crate::render::design::metrics::RectF;

/// Posted to a window to run the actions requested by UIA clients.
pub const WM_UIA_ACT: u32 = WM_APP + 0x51;

const UIA_E_ELEMENTNOTENABLED: HRESULT = HRESULT(0x8004_0200_u32 as i32);
const UIA_E_ELEMENTNOTAVAILABLE: HRESULT = HRESULT(0x8004_0201_u32 as i32);
const UIA_E_INVALIDOPERATION: HRESULT = HRESULT(0x8013_1509_u32 as i32);
const E_INVALIDARG: HRESULT = HRESULT(0x8007_0057_u32 as i32);

/// Behaviour of a node, which selects its UIA pattern.
#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    /// Invoke pattern.
    Button,
    /// Toggle pattern (on/off switch).
    Toggle(bool),
    /// RangeValue pattern.
    Range {
        value: f64,
        min: f64,
        max: f64,
        small: f64,
        large: f64,
    },
    /// SelectionItem pattern (one option of a group).
    Choice { selected: bool },
    /// Value pattern (editable text value).
    Value(String),
    /// Static text (no pattern).
    Text,
    /// Element of a list (desktop icon, container item): Invoke opens it,
    /// SelectionItem selects it; type and position in the list are read
    /// by screen readers (« Dossier, 3 sur 12 »).
    Item {
        selected: bool,
        item_type: String,
        /// Scrolled out of view.
        offscreen: bool,
    },
}

/// One drawn control.
#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    /// Stable identifier inside its window (runtime id, actions).
    pub key: i32,
    /// UIA AutomationId (stable, for test tools).
    pub id: String,
    pub name: String,
    pub help: String,
    pub control: UIA_CONTROLTYPE_ID,
    /// Client-area pixels.
    pub rect: RectF,
    pub focusable: bool,
    pub focused: bool,
    pub enabled: bool,
    pub kind: Kind,
}

/// Requested by a UIA client.
#[derive(Debug, Clone, PartialEq)]
pub enum Act {
    Invoke,
    Toggle,
    Select,
    SetRange(f64),
    SetValue(String),
    Focus,
    /// SelectionItem: add to / remove from a multiple selection.
    AddToSelection,
    RemoveFromSelection,
}

/// What a window provides: its nodes, and how to act on one.
pub struct Source {
    pub nodes: fn(HWND) -> Vec<Node>,
    pub act: fn(HWND, i32, Act),
    /// Name and control type of the window itself (`None`: what the
    /// window says of itself, its title).
    pub root: Option<fn(HWND) -> (String, UIA_CONTROLTYPE_ID)>,
}

thread_local! {
    static PENDING: RefCell<Vec<(isize, i32, Act)>> = const { RefCell::new(Vec::new()) };
}

/// `WM_GETOBJECT`: hand the fragment root to UI Automation.
pub fn on_get_object(
    hwnd: HWND,
    wparam: WPARAM,
    lparam: LPARAM,
    src: &'static Source,
) -> Option<LRESULT> {
    if lparam.0 as i32 != UiaRootObjectId {
        return None;
    }
    let root: IRawElementProviderSimple = Root { hwnd, src }.into();
    Some(unsafe { UiaReturnRawElementProvider(hwnd, wparam, lparam, &root) })
}

/// `WM_DESTROY`: release the providers handed out for this window.
pub fn on_destroy(hwnd: HWND) {
    PENDING.with(|p| p.borrow_mut().retain(|(h, ..)| *h != hwnd.0 as isize));
    unsafe {
        UiaReturnRawElementProvider(hwnd, WPARAM(0), LPARAM(0), None);
    }
}

/// `WM_UIA_ACT`: run the actions queued for this window.
pub fn run_pending(hwnd: HWND, src: &Source) {
    let mine: Vec<(i32, Act)> = PENDING.with(|p| {
        let mut all = p.borrow_mut();
        let mut mine = Vec::new();
        all.retain(|(h, key, act)| {
            if *h == hwnd.0 as isize {
                mine.push((*key, act.clone()));
                false
            } else {
                true
            }
        });
        mine
    });
    for (key, act) in mine {
        (src.act)(hwnd, key, act);
    }
}

fn post(hwnd: HWND, key: i32, act: Act) {
    PENDING.with(|p| p.borrow_mut().push((hwnd.0 as isize, key, act)));
    unsafe {
        let _ = PostMessageW(hwnd, WM_UIA_ACT, WPARAM(0), LPARAM(0));
    }
}

/// Tell screen readers that the keyboard focus moved to node `key`.
pub fn focus_changed(hwnd: HWND, key: i32, src: &'static Source) {
    if !unsafe { UiaClientsAreListening() }.as_bool() {
        return;
    }
    let el: IRawElementProviderSimple = Element { hwnd, key, src }.into();
    unsafe {
        let _ = UiaRaiseAutomationEvent(&el, UIA_AutomationFocusChangedEventId);
    }
}

/// Tell screen readers that node `key` became the selected element.
pub fn selection_changed(hwnd: HWND, key: i32, src: &'static Source) {
    if !unsafe { UiaClientsAreListening() }.as_bool() {
        return;
    }
    let el: IRawElementProviderSimple = Element { hwnd, key, src }.into();
    unsafe {
        let _ = UiaRaiseAutomationEvent(&el, UIA_SelectionItem_ElementSelectedEventId);
    }
}

/// Accessible name of a native child control (e.g. an EDIT without a
/// visible label of its own), through Dynamic Annotation.
pub fn name_native(hwnd: HWND, name: &str) {
    unsafe {
        let Ok(svc) = CoCreateInstance::<_, IAccPropServices>(
            &CLSID_AccPropServices,
            None,
            CLSCTX_INPROC_SERVER,
        ) else {
            return;
        };
        let _ = svc.SetHwndPropStr(
            hwnd,
            OBJID_CLIENT.0 as u32,
            CHILDID_SELF,
            Name_Property_GUID,
            &HSTRING::from(name),
        );
    }
}

/// Remove the annotations of [`name_native`] (before the control dies).
pub fn clear_native(hwnd: HWND) {
    unsafe {
        if let Ok(svc) = CoCreateInstance::<_, IAccPropServices>(
            &CLSID_AccPropServices,
            None,
            CLSCTX_INPROC_SERVER,
        ) {
            let _ = svc.ClearHwndProps(
                hwnd,
                OBJID_CLIENT.0 as u32,
                CHILDID_SELF,
                &[Name_Property_GUID],
            );
        }
    }
}

/// `S_OK` with a null result ("no such element / pattern").
fn none<T>() -> Result<T> {
    Err(Error::empty())
}

fn alive(hwnd: HWND) -> Result<()> {
    if unsafe { IsWindow(hwnd) }.as_bool() {
        Ok(())
    } else {
        Err(UIA_E_ELEMENTNOTAVAILABLE.into())
    }
}

fn to_screen(hwnd: HWND, x: f32, y: f32) -> (f64, f64) {
    let mut p = POINT { x: 0, y: 0 };
    unsafe {
        let _ = ClientToScreen(hwnd, &mut p);
    }
    (p.x as f64 + x as f64, p.y as f64 + y as f64)
}

// --- fragment root (the window) ------------------------------------------------

#[implement(
    IRawElementProviderSimple,
    IRawElementProviderFragment,
    IRawElementProviderFragmentRoot
)]
struct Root {
    hwnd: HWND,
    src: &'static Source,
}

impl Root {
    fn element(&self, key: i32) -> IRawElementProviderFragment {
        Element {
            hwnd: self.hwnd,
            key,
            src: self.src,
        }
        .into()
    }
}

impl IRawElementProviderSimple_Impl for Root_Impl {
    fn ProviderOptions(&self) -> Result<ProviderOptions> {
        // COM threading: the UI thread is an STA (OLE drag and drop), so
        // every call is marshalled back to the window's own thread, where its
        // state lives.
        Ok(ProviderOptions(
            ProviderOptions_ServerSideProvider.0 | ProviderOptions_UseComThreading.0,
        ))
    }
    fn GetPatternProvider(&self, _: UIA_PATTERN_ID) -> Result<windows::core::IUnknown> {
        none()
    }
    fn GetPropertyValue(&self, property: UIA_PROPERTY_ID) -> Result<VARIANT> {
        // Bounds come from the window itself (host provider); name and role
        // too, unless the source gives its own.
        let Some(root) = self.src.root else {
            return Ok(VARIANT::default());
        };
        alive(self.hwnd)?;
        let (name, control) = root(self.hwnd);
        Ok(match property {
            UIA_NamePropertyId => VARIANT::from(name.as_str()),
            UIA_ControlTypePropertyId => VARIANT::from(control.0),
            UIA_FrameworkIdPropertyId => VARIANT::from("NEST"),
            _ => VARIANT::default(),
        })
    }
    fn HostRawElementProvider(&self) -> Result<IRawElementProviderSimple> {
        unsafe { UiaHostProviderFromHwnd(self.hwnd) }
    }
}

impl IRawElementProviderFragment_Impl for Root_Impl {
    fn Navigate(&self, direction: NavigateDirection) -> Result<IRawElementProviderFragment> {
        alive(self.hwnd)?;
        let nodes = (self.src.nodes)(self.hwnd);
        let node = match direction {
            NavigateDirection_FirstChild => nodes.first(),
            NavigateDirection_LastChild => nodes.last(),
            _ => None,
        };
        match node {
            Some(n) => Ok(self.element(n.key)),
            None => none(),
        }
    }
    fn GetRuntimeId(&self) -> Result<*mut SAFEARRAY> {
        Ok(std::ptr::null_mut())
    }
    fn BoundingRectangle(&self) -> Result<UiaRect> {
        Ok(UiaRect::default())
    }
    fn GetEmbeddedFragmentRoots(&self) -> Result<*mut SAFEARRAY> {
        Ok(std::ptr::null_mut())
    }
    fn SetFocus(&self) -> Result<()> {
        Ok(())
    }
    fn FragmentRoot(&self) -> Result<IRawElementProviderFragmentRoot> {
        Ok(Root {
            hwnd: self.hwnd,
            src: self.src,
        }
        .into())
    }
}

impl IRawElementProviderFragmentRoot_Impl for Root_Impl {
    fn ElementProviderFromPoint(&self, x: f64, y: f64) -> Result<IRawElementProviderFragment> {
        alive(self.hwnd)?;
        let mut p = POINT {
            x: x.round() as i32,
            y: y.round() as i32,
        };
        unsafe {
            let _ = ScreenToClient(self.hwnd, &mut p);
        }
        let nodes = (self.src.nodes)(self.hwnd);
        match nodes
            .iter()
            .rev()
            .find(|n| n.rect.contains(p.x as f32, p.y as f32))
        {
            Some(n) => Ok(self.element(n.key)),
            None => none(),
        }
    }
    fn GetFocus(&self) -> Result<IRawElementProviderFragment> {
        alive(self.hwnd)?;
        match (self.src.nodes)(self.hwnd).iter().find(|n| n.focused) {
            Some(n) => Ok(self.element(n.key)),
            None => none(),
        }
    }
}

// --- one drawn control --------------------------------------------------------

#[implement(
    IRawElementProviderSimple,
    IRawElementProviderFragment,
    IInvokeProvider,
    IToggleProvider,
    IRangeValueProvider,
    ISelectionItemProvider,
    IValueProvider
)]
struct Element {
    hwnd: HWND,
    key: i32,
    src: &'static Source,
}

impl Element {
    fn node(&self) -> Result<Node> {
        alive(self.hwnd)?;
        (self.src.nodes)(self.hwnd)
            .into_iter()
            .find(|n| n.key == self.key)
            .ok_or_else(|| UIA_E_ELEMENTNOTAVAILABLE.into())
    }

    fn enabled_node(&self) -> Result<Node> {
        let n = self.node()?;
        if n.enabled {
            Ok(n)
        } else {
            Err(UIA_E_ELEMENTNOTENABLED.into())
        }
    }

    fn twin(&self) -> Element {
        Element {
            hwnd: self.hwnd,
            key: self.key,
            src: self.src,
        }
    }

    fn range(&self) -> Result<(f64, f64, f64, f64, f64)> {
        match self.node()?.kind {
            Kind::Range {
                value,
                min,
                max,
                small,
                large,
            } => Ok((value, min, max, small, large)),
            _ => Err(UIA_E_INVALIDOPERATION.into()),
        }
    }
}

impl IRawElementProviderSimple_Impl for Element_Impl {
    fn ProviderOptions(&self) -> Result<ProviderOptions> {
        // COM threading: the UI thread is an STA (OLE drag and drop), so
        // every call is marshalled back to the window's own thread, where its
        // state lives.
        Ok(ProviderOptions(
            ProviderOptions_ServerSideProvider.0 | ProviderOptions_UseComThreading.0,
        ))
    }
    fn GetPatternProvider(&self, pattern: UIA_PATTERN_ID) -> Result<windows::core::IUnknown> {
        let n = self.node()?;
        let supported = matches!(
            (&n.kind, pattern),
            (Kind::Button, UIA_InvokePatternId)
                | (Kind::Toggle(_), UIA_TogglePatternId)
                | (Kind::Range { .. }, UIA_RangeValuePatternId)
                | (Kind::Choice { .. }, UIA_SelectionItemPatternId)
                | (Kind::Value(_), UIA_ValuePatternId)
                | (Kind::Item { .. }, UIA_InvokePatternId)
                | (Kind::Item { .. }, UIA_SelectionItemPatternId)
        );
        if supported {
            let el: IRawElementProviderSimple = self.twin().into();
            Ok(el.into())
        } else {
            none()
        }
    }
    fn GetPropertyValue(&self, property: UIA_PROPERTY_ID) -> Result<VARIANT> {
        let n = self.node()?;
        Ok(match property {
            UIA_NamePropertyId => VARIANT::from(n.name.as_str()),
            UIA_AutomationIdPropertyId => VARIANT::from(n.id.as_str()),
            UIA_HelpTextPropertyId if !n.help.is_empty() => VARIANT::from(n.help.as_str()),
            UIA_ControlTypePropertyId => VARIANT::from(n.control.0),
            UIA_IsKeyboardFocusablePropertyId => VARIANT::from(n.focusable && n.enabled),
            UIA_HasKeyboardFocusPropertyId => VARIANT::from(n.focused),
            UIA_IsEnabledPropertyId => VARIANT::from(n.enabled),
            UIA_FrameworkIdPropertyId => VARIANT::from("NEST"),
            UIA_ItemTypePropertyId => match &n.kind {
                Kind::Item { item_type, .. } => VARIANT::from(item_type.as_str()),
                _ => VARIANT::default(),
            },
            UIA_IsOffscreenPropertyId => match &n.kind {
                Kind::Item { offscreen, .. } => VARIANT::from(*offscreen),
                _ => VARIANT::default(),
            },
            UIA_PositionInSetPropertyId | UIA_SizeOfSetPropertyId
                if matches!(n.kind, Kind::Item { .. }) =>
            {
                // Position among the list elements of the window (1-based).
                let items: Vec<i32> = (self.src.nodes)(self.hwnd)
                    .into_iter()
                    .filter(|m| matches!(m.kind, Kind::Item { .. }))
                    .map(|m| m.key)
                    .collect();
                if property == UIA_SizeOfSetPropertyId {
                    VARIANT::from(items.len() as i32)
                } else {
                    let at = items.iter().position(|k| *k == n.key).unwrap_or(0);
                    VARIANT::from(at as i32 + 1)
                }
            }
            _ => VARIANT::default(),
        })
    }
    fn HostRawElementProvider(&self) -> Result<IRawElementProviderSimple> {
        none()
    }
}

impl IRawElementProviderFragment_Impl for Element_Impl {
    fn Navigate(&self, direction: NavigateDirection) -> Result<IRawElementProviderFragment> {
        alive(self.hwnd)?;
        if direction == NavigateDirection_Parent {
            return Ok(Root {
                hwnd: self.hwnd,
                src: self.src,
            }
            .into());
        }
        let nodes = (self.src.nodes)(self.hwnd);
        let Some(i) = nodes.iter().position(|n| n.key == self.key) else {
            return Err(UIA_E_ELEMENTNOTAVAILABLE.into());
        };
        let sibling = match direction {
            NavigateDirection_NextSibling => nodes.get(i + 1),
            NavigateDirection_PreviousSibling => i.checked_sub(1).and_then(|j| nodes.get(j)),
            _ => None,
        };
        match sibling {
            Some(n) => Ok(Element {
                hwnd: self.hwnd,
                key: n.key,
                src: self.src,
            }
            .into()),
            None => none(),
        }
    }
    fn GetRuntimeId(&self) -> Result<*mut SAFEARRAY> {
        unsafe {
            let sa = SafeArrayCreateVector(VT_I4, 0, 2);
            if sa.is_null() {
                return Err(E_INVALIDARG.into());
            }
            for (i, v) in [UiaAppendRuntimeId as i32, self.key].iter().enumerate() {
                let index = i as i32;
                SafeArrayPutElement(sa, &index, v as *const i32 as *const _)?;
            }
            Ok(sa)
        }
    }
    fn BoundingRectangle(&self) -> Result<UiaRect> {
        let n = self.node()?;
        let (left, top) = to_screen(self.hwnd, n.rect.left, n.rect.top);
        Ok(UiaRect {
            left,
            top,
            width: n.rect.width() as f64,
            height: n.rect.height() as f64,
        })
    }
    fn GetEmbeddedFragmentRoots(&self) -> Result<*mut SAFEARRAY> {
        Ok(std::ptr::null_mut())
    }
    fn SetFocus(&self) -> Result<()> {
        let n = self.enabled_node()?;
        if !n.focusable {
            return Err(UIA_E_INVALIDOPERATION.into());
        }
        (self.src.act)(self.hwnd, self.key, Act::Focus);
        Ok(())
    }
    fn FragmentRoot(&self) -> Result<IRawElementProviderFragmentRoot> {
        Ok(Root {
            hwnd: self.hwnd,
            src: self.src,
        }
        .into())
    }
}

impl IInvokeProvider_Impl for Element_Impl {
    fn Invoke(&self) -> Result<()> {
        self.enabled_node()?;
        post(self.hwnd, self.key, Act::Invoke);
        Ok(())
    }
}

impl IToggleProvider_Impl for Element_Impl {
    fn Toggle(&self) -> Result<()> {
        self.enabled_node()?;
        post(self.hwnd, self.key, Act::Toggle);
        Ok(())
    }
    fn ToggleState(&self) -> Result<ToggleState> {
        match self.node()?.kind {
            Kind::Toggle(true) => Ok(ToggleState_On),
            Kind::Toggle(false) => Ok(ToggleState_Off),
            _ => Err(UIA_E_INVALIDOPERATION.into()),
        }
    }
}

impl IRangeValueProvider_Impl for Element_Impl {
    fn SetValue(&self, val: f64) -> Result<()> {
        self.enabled_node()?;
        let (_, min, max, ..) = self.range()?;
        if !(min..=max).contains(&val) {
            return Err(E_INVALIDARG.into());
        }
        post(self.hwnd, self.key, Act::SetRange(val));
        Ok(())
    }
    fn Value(&self) -> Result<f64> {
        Ok(self.range()?.0)
    }
    fn IsReadOnly(&self) -> Result<BOOL> {
        Ok(BOOL::from(!self.node()?.enabled))
    }
    fn Maximum(&self) -> Result<f64> {
        Ok(self.range()?.2)
    }
    fn Minimum(&self) -> Result<f64> {
        Ok(self.range()?.1)
    }
    fn LargeChange(&self) -> Result<f64> {
        Ok(self.range()?.4)
    }
    fn SmallChange(&self) -> Result<f64> {
        Ok(self.range()?.3)
    }
}

impl ISelectionItemProvider_Impl for Element_Impl {
    fn Select(&self) -> Result<()> {
        self.enabled_node()?;
        post(self.hwnd, self.key, Act::Select);
        Ok(())
    }
    fn AddToSelection(&self) -> Result<()> {
        match self.enabled_node()?.kind {
            Kind::Item { .. } => {
                post(self.hwnd, self.key, Act::AddToSelection);
                Ok(())
            }
            _ => Err(UIA_E_INVALIDOPERATION.into()),
        }
    }
    fn RemoveFromSelection(&self) -> Result<()> {
        match self.enabled_node()?.kind {
            Kind::Item { .. } => {
                post(self.hwnd, self.key, Act::RemoveFromSelection);
                Ok(())
            }
            _ => Err(UIA_E_INVALIDOPERATION.into()),
        }
    }
    fn IsSelected(&self) -> Result<BOOL> {
        match self.node()?.kind {
            Kind::Choice { selected } | Kind::Item { selected, .. } => Ok(BOOL::from(selected)),
            _ => Err(UIA_E_INVALIDOPERATION.into()),
        }
    }
    fn SelectionContainer(&self) -> Result<IRawElementProviderSimple> {
        match self.node()?.kind {
            Kind::Item { .. } => Ok(Root {
                hwnd: self.hwnd,
                src: self.src,
            }
            .into()),
            _ => none(),
        }
    }
}

impl IValueProvider_Impl for Element_Impl {
    fn SetValue(&self, val: &PCWSTR) -> Result<()> {
        self.enabled_node()?;
        let text = unsafe { val.to_string() }.map_err(|_| Error::from(E_INVALIDARG))?;
        post(self.hwnd, self.key, Act::SetValue(text));
        Ok(())
    }
    fn Value(&self) -> Result<BSTR> {
        match self.node()?.kind {
            Kind::Value(v) => Ok(BSTR::from(v)),
            _ => Err(UIA_E_INVALIDOPERATION.into()),
        }
    }
    fn IsReadOnly(&self) -> Result<BOOL> {
        Ok(BOOL::from(!self.node()?.enabled))
    }
}
