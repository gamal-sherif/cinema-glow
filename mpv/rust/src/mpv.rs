use std::ffi::{c_char, c_void, CStr, CString};
use std::ptr;
use std::slice;

const STRING: i32 = 1;
pub const FLAG: i32 = 3;
pub const INT64: i32 = 4;
pub const NODE: i32 = 6;
const MAP: i32 = 8;
const BYTES: i32 = 9;

#[repr(C)]
union Value {
    string: *mut c_char,
    integer: i64,
    list: *mut NodeList,
    bytes: *mut ByteArray,
}

#[repr(C)]
struct Node {
    value: Value,
    format: i32,
}

#[repr(C)]
struct NodeList {
    count: i32,
    values: *mut Node,
    keys: *mut *mut c_char,
}

#[repr(C)]
struct ByteArray {
    data: *mut c_void,
    size: usize,
}

#[repr(C)]
struct RawEvent {
    id: i32,
    error: i32,
    userdata: u64,
    data: *mut c_void,
}

type WaitEvent = unsafe extern "C" fn(*mut c_void, f64) -> *mut RawEvent;
type GetProperty = unsafe extern "C" fn(*mut c_void, *const c_char, i32, *mut c_void) -> i32;
type Observe = unsafe extern "C" fn(*mut c_void, u64, *const c_char, i32) -> i32;
type Command = unsafe extern "C" fn(*mut c_void, *const *const c_char, *mut Node) -> i32;
type AsyncCommand = unsafe extern "C" fn(*mut c_void, u64, *const *const c_char) -> i32;
type FreeNode = unsafe extern "C" fn(*mut Node);

// mpv fills these exported Windows plugin slots before calling mpv_open_cplugin.
#[cfg(windows)]
#[no_mangle]
static mut pfn_mpv_wait_event: Option<WaitEvent> = None;
#[cfg(windows)]
#[no_mangle]
static mut pfn_mpv_get_property: Option<GetProperty> = None;
#[cfg(windows)]
#[no_mangle]
static mut pfn_mpv_observe_property: Option<Observe> = None;
#[cfg(windows)]
#[no_mangle]
static mut pfn_mpv_command_ret: Option<Command> = None;
#[cfg(windows)]
#[no_mangle]
static mut pfn_mpv_command_async: Option<AsyncCommand> = None;
#[cfg(windows)]
#[no_mangle]
static mut pfn_mpv_free_node_contents: Option<FreeNode> = None;

#[cfg(not(windows))]
extern "C" {
    fn mpv_wait_event(handle: *mut c_void, timeout: f64) -> *mut RawEvent;
    fn mpv_get_property(handle: *mut c_void, name: *const c_char, format: i32, value: *mut c_void) -> i32;
    fn mpv_observe_property(handle: *mut c_void, id: u64, name: *const c_char, format: i32) -> i32;
    fn mpv_command_ret(handle: *mut c_void, args: *const *const c_char, result: *mut Node) -> i32;
    fn mpv_command_async(handle: *mut c_void, id: u64, args: *const *const c_char) -> i32;
    fn mpv_free_node_contents(result: *mut Node);
}

pub struct Mpv {
    handle: *mut c_void,
    wait: WaitEvent,
    get: GetProperty,
    observe: Observe,
    command: Command,
    queue: AsyncCommand,
    free: FreeNode,
}

impl Mpv {
    // The host populates the slots and owns the handle for the entry point's lifetime.
    #[cfg(windows)]
    pub unsafe fn from_host(handle: *mut c_void) -> Option<Self> {
        if handle.is_null() { return None; }
        Some(Self {
            handle,
            wait: pfn_mpv_wait_event?,
            get: pfn_mpv_get_property?,
            observe: pfn_mpv_observe_property?,
            command: pfn_mpv_command_ret?,
            queue: pfn_mpv_command_async?,
            free: pfn_mpv_free_node_contents?,
        })
    }

    #[cfg(not(windows))]
    pub unsafe fn from_host(handle: *mut c_void) -> Option<Self> {
        if handle.is_null() { return None; }
        Some(Self {
            handle, wait: mpv_wait_event, get: mpv_get_property,
            observe: mpv_observe_property, command: mpv_command_ret,
            queue: mpv_command_async, free: mpv_free_node_contents,
        })
    }

    pub fn observe(&self, id: u64, name: &str, format: i32) {
        let name = CString::new(name).expect("static property name");
        unsafe { (self.observe)(self.handle, id, name.as_ptr(), format); }
    }

    pub fn event(&self, timeout: f64) -> Option<Event<'_>> {
        unsafe { (self.wait)(self.handle, timeout).as_ref().map(Event) }
    }

    pub fn command_async(&self, id: u64, args: &[&str]) -> bool {
        let Ok(args) = args.iter().map(|arg| CString::new(*arg)).collect::<Result<Vec<_>, _>>() else { return false };
        let mut argv: Vec<_> = args.iter().map(|arg| arg.as_ptr()).collect();
        argv.push(ptr::null());
        unsafe { (self.queue)(self.handle, id, argv.as_ptr()) >= 0 }
    }

    pub fn flag(&self, name: &str, default: bool) -> bool {
        let name = CString::new(name).expect("static property name");
        let mut value: i32 = 0;
        let status = unsafe { (self.get)(self.handle, name.as_ptr(), FLAG, ptr::from_mut(&mut value).cast()) };
        if status < 0 { default } else { value != 0 }
    }

    pub fn integer(&self, name: &str) -> Option<i64> {
        let name = CString::new(name).ok()?;
        let mut value: i64 = 0;
        let status = unsafe { (self.get)(self.handle, name.as_ptr(), INT64, ptr::from_mut(&mut value).cast()) };
        (status >= 0).then_some(value)
    }

    pub fn property(&self, name: &str) -> Option<OwnedNode> {
        let name = CString::new(name).ok()?;
        let mut node = empty_node();
        let status = unsafe { (self.get)(self.handle, name.as_ptr(), NODE, ptr::from_mut(&mut node).cast()) };
        (status >= 0).then(|| OwnedNode(node, self.free))
    }

    pub fn command(&self, args: &[&str]) -> Option<OwnedNode> {
        let args: Vec<_> = args.iter().map(|arg| CString::new(*arg)).collect::<Result<_, _>>().ok()?;
        let mut argv: Vec<_> = args.iter().map(|arg| arg.as_ptr()).collect();
        argv.push(ptr::null());
        let mut node = empty_node();
        let status = unsafe { (self.command)(self.handle, argv.as_ptr(), &mut node) };
        (status >= 0).then(|| OwnedNode(node, self.free))
    }
}

fn empty_node() -> Node {
    Node { value: Value { integer: 0 }, format: 0 }
}

pub struct OwnedNode(Node, FreeNode);

impl OwnedNode {
    pub fn value(&self) -> NodeRef<'_> {
        NodeRef(&self.0)
    }
}

impl Drop for OwnedNode {
    fn drop(&mut self) {
        unsafe { (self.1)(&mut self.0) }
    }
}

pub struct Event<'a>(&'a RawEvent);

impl<'a> Event<'a> {
    pub fn id(&self) -> i32 { self.0.id }
    pub fn userdata(&self) -> u64 { self.0.userdata }

    pub fn command_result(&self) -> Option<NodeRef<'a>> {
        if self.0.id != 5 || self.0.error < 0 { return None; }
        // The layout of mpv_event_command is a single mpv_node result.
        unsafe { self.0.data.cast::<Node>().as_ref().map(NodeRef) }
    }
}

#[derive(Clone, Copy)]
pub struct NodeRef<'a>(&'a Node);

impl<'a> NodeRef<'a> {
    pub fn field(self, name: &str) -> Option<Self> {
        if self.0.format != MAP { return None; }
        unsafe {
            let list = self.0.value.list.as_ref()?;
            let count = usize::try_from(list.count).ok()?;
            if count == 0 || list.keys.is_null() || list.values.is_null() { return None; }
            let keys = slice::from_raw_parts(list.keys, count);
            let index = keys.iter().position(|&key| {
                !key.is_null() && CStr::from_ptr(key).to_bytes() == name.as_bytes()
            })?;
            Some(Self(&*list.values.add(index)))
        }
    }

    pub fn integer(self) -> Option<i64> {
        (self.0.format == INT64).then(|| unsafe { self.0.value.integer })
    }

    pub fn text(self) -> Option<&'a str> {
        if self.0.format != STRING { return None; }
        unsafe {
            let value = self.0.value.string;
            if value.is_null() { return None; }
            CStr::from_ptr(value).to_str().ok()
        }
    }

    pub fn bytes(self) -> Option<&'a [u8]> {
        if self.0.format != BYTES { return None; }
        unsafe {
            let bytes = self.0.value.bytes.as_ref()?;
            if bytes.data.is_null() || bytes.size > isize::MAX as usize { return None; }
            Some(slice::from_raw_parts(bytes.data.cast(), bytes.size))
        }
    }
}
