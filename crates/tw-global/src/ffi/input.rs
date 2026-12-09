const INPUT_KEYBOARD: u32 = 1;

#[repr(C)]
#[derive(Clone, Copy)]
struct KeybdInput {
    w_vk: u16,
    w_scan: u16,
    dw_flags: u32,
    time: u32,
    dw_extra_info: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct MouseInput {
    dx: i32,
    dy: i32,
    mouse_data: u32,
    dw_flags: u32,
    time: u32,
    dw_extra_info: usize,
}

#[repr(C)]
union InputUnion {
    ki: KeybdInput,
    _mi: MouseInput,
}

#[repr(C)]
struct Input {
    input_type: u32,
    data: InputUnion,
}

#[link(name = "user32")]
extern "system" {
    fn SendInput(c_inputs: u32, p_inputs: *const Input, cb_size: i32) -> u32;
    fn GetAsyncKeyState(vk: i32) -> i16;
}

pub fn is_key_down(vk: i32) -> bool {
    // SAFETY: GetAsyncKeyState đọc trạng thái phím thực tế xuyên thread (host ẩn không giữ focus).
    let state = unsafe { GetAsyncKeyState(vk) };
    (state as u16 & 0x8000) != 0
}

pub fn send_key_inputs(events: &[(u16, u16, u32)]) -> bool {
    if events.is_empty() {
        return true;
    }
    let inputs: Vec<Input> = events
        .iter()
        .map(|&(vk, scan, flags)| Input {
            input_type: INPUT_KEYBOARD,
            data: InputUnion {
                ki: KeybdInput {
                    w_vk: vk,
                    w_scan: scan,
                    dw_flags: flags,
                    time: 0,
                    dw_extra_info: 0,
                },
            },
        })
        .collect();
    let count = u32::try_from(inputs.len()).unwrap_or(0);
    let item_size = std::mem::size_of::<Input>() as i32;
    // SAFETY: inputs chứa đúng count phần tử Input hợp lệ có kích thước item_size.
    unsafe { SendInput(count, inputs.as_ptr(), item_size) == count }
}
