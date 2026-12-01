//! Debug tool: prints the active onboard profile's files as hex. Read-only.
//! cargo run --example dump_files [--wired]   (sets host mode while reading, then back)
//! With --wired it reads the mouse on its cable (1b1c:2b1c, target 0).

use std::time::{Duration, Instant};

fn main() {
    let wired = std::env::args().any(|a| a == "--wired");
    // The cable uses 512-byte reports, the receiver 64 (capture 17).
    let (pid, t, size) = if wired { (0x2b1c, 0u8, 512usize) } else { (0x2b1b, 1u8, 64usize) };
    let api = hidapi::HidApi::new().expect("hidapi");
    let info = api
        .device_list()
        .find(|d| d.vendor_id() == 0x1b1c && d.product_id() == pid && d.usage_page() == 0xff42 && d.usage() == 1)
        .expect("device not found");
    let dev = info.open_device(&api).expect("open");
    let mut session = [0u8; 2];

    let send = |target: u8, cmd: u8, args: &[u8], session: &mut [u8; 2]| -> Vec<u8> {
        for attempt in 0..2 {
            let mut out = vec![0u8; size + 1];
            out[1] = target;
            out[2] = 1;
            out[3] = if cmd == 0x1b { 0 } else { session[target as usize] };
            out[4] = cmd;
            out[5..5 + args.len()].copy_from_slice(args);
            dev.write(&out).unwrap();
            let deadline = Instant::now() + Duration::from_millis(800);
            let mut buf = vec![0u8; size];
            while Instant::now() < deadline {
                let n = dev.read_timeout(&mut buf, 100).unwrap();
                if n >= 5 && buf[0] == target && buf[3] == cmd {
                    if buf[4] == 3 && cmd != 0x1b && attempt == 0 {
                        break; // fall through to re-handshake
                    }
                    if cmd == 0x1b {
                        session[target as usize] = buf[9];
                    }
                    return buf.to_vec();
                }
            }
            if cmd == 0x1b {
                panic!("no handshake reply");
            }
            let mut out = vec![0u8; size + 1];
            out[1] = target;
            out[2] = 1;
            out[4] = 0x1b;
            out[5..10].copy_from_slice(&[1, 0x11, 0x22, 0x33, 0x44]);
            dev.write(&out).unwrap();
            let deadline = Instant::now() + Duration::from_millis(800);
            while Instant::now() < deadline {
                let n = dev.read_timeout(&mut buf, 100).unwrap();
                if n >= 10 && buf[0] == target && buf[3] == 0x1b {
                    session[target as usize] = buf[9];
                    break;
                }
            }
        }
        panic!("no reply to {cmd:02x}");
    };

    let hex = |b: &[u8]| b.iter().map(|x| format!("{x:02x}")).collect::<Vec<_>>().join(" ");
    let read = |res: u16, session: &mut [u8; 2]| -> Vec<u8> {
        let [lo, hi] = res.to_le_bytes();
        let open = send(t, 0x0d, &[0, lo, hi], session);
        if open[4] != 0 {
            println!("  open {res:04x} -> status {:02x}", open[4]);
            return vec![];
        }
        let reply = send(t, 0x09, &[0], session);
        let len = u16::from_le_bytes([reply[7], reply[8]]) as usize;
        let mut data = vec![];
        while data.len() < len {
            let c = send(t, 0x08, &[0], session);
            let take = (len - data.len()).min(size - 5);
            data.extend_from_slice(&c[5..5 + take]);
        }
        send(t, 0x05, &[1, 0], session);
        data
    };

    send(t, 0x1b, &[1, 0x11, 0x22, 0x33, 0x44], &mut session);
    let m = send(t, 0x01, &[0x03, 0, 2, 0, 0, 0], &mut session);
    println!("host mode reply status {:02x}", m[4]);
    let slot = send(t, 0x02, &[0x6e], &mut session);
    println!("prop 6e reply: {}", hex(&slot[..9]));
    for (prop, name) in [(0x0fu8, "battery, per mille"), (0x10, "battery state"), (0x13, "firmware")] {
        let r = send(t, 0x02, &[prop], &mut session);
        println!("prop {prop:02x} ({name}): status {:02x}, value {}", r[4], u32::from_le_bytes([r[5], r[6], r[7], r[8]]));
    }
    let mode = send(t, 0x02, &[0x03], &mut session);
    println!("prop 03 (mode) reply: {}", hex(&mode[..9]));
    let list = read(0x6eee, &mut session);
    println!("6eee: {}", hex(&list));
    if list.is_empty() {
        // No list to follow: read the ids profiles usually have, to tell an
        // emptied list apart from a mouse that returns nothing at all.
        for id in 0x6d60u16..=0x6d80 {
            let f = read(id, &mut session);
            if !f.is_empty() {
                println!("{id:04x}: {}", hex(&f));
            }
        }
    }
    let mut i = 0;
    while i + 4 <= list.len() {
        let id = u16::from_le_bytes([list[i], list[i + 1]]);
        if id == 0 {
            break;
        }
        let count = u16::from_le_bytes([list[i + 2], list[i + 3]]) as usize;
        let h = read(id, &mut session);
        println!("\nheader {id:04x}: {}", hex(&h));
        for off in [6usize, 8, 10, 12, 14] {
            if off + 2 <= h.len() {
                let f = u16::from_le_bytes([h[off], h[off + 1]]);
                if f != 0 {
                    println!("  file at {off} = {f:04x}: {}", hex(&read(f, &mut session)));
                }
            }
        }
        i += 4 + 2 * count;
    }
    send(t, 0x01, &[0x03, 0, 1, 0, 0, 0], &mut session);
    println!("back to onboard mode");
}

