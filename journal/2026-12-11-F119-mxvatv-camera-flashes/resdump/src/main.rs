// F119: list a .res archive's members, those holding `needle`, and print one member whole.
// cargo run --release -- <file.res> [needle] [member-to-print]
use game_sim::archive::Res;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a[1].ends_with(".PSR") {
        // resdump X.PSR <offset>...: the members holding those byte offsets.
        use std::io::Read;
        let mut front = vec![0u8; 8 << 20];
        std::fs::File::open(&a[1]).unwrap().read_exact(&mut front).unwrap();
        let psr = game_sim::archive::Psr::parse(&front).unwrap();
        if a[2] == "--aty" {
            // Every activity file's flash-group count.
            for e in psr.entries.iter().filter(|e| e.name.to_ascii_lowercase().ends_with(".aty")) {
                let mut f = std::fs::File::open(&a[1]).unwrap();
                std::io::Seek::seek(&mut f, std::io::SeekFrom::Start(e.at)).unwrap();
                let mut body = vec![0u8; e.size as usize];
                f.read_exact(&mut body).unwrap();
                let text = String::from_utf8_lossy(&body);
                let n = text.lines().find(|l| l.trim_start().starts_with("NumFlashGroups")).unwrap_or("-");
                println!("{} {}", e.name, n.trim());
            }
            return;
        }
        for name in a[2..].iter().filter(|o| o.parse::<u64>().is_err()) {
            // A name: print the (loose, unpacked) member whole.
            let e = psr.find(name).unwrap();
            let mut f = std::fs::File::open(&a[1]).unwrap();
            std::io::Seek::seek(&mut f, std::io::SeekFrom::Start(e.at)).unwrap();
            let mut body = vec![0u8; e.size as usize];
            f.read_exact(&mut body).unwrap();
            println!("== {name}\n{}", String::from_utf8_lossy(&body));
        }
        for o in a[2..].iter().filter_map(|o| o.parse::<u64>().ok()) {
            for e in psr.entries.iter().filter(|e| e.at <= o && o < e.at + e.size as u64) {
                println!("{o} {} at {} size {}", e.name, e.at, e.size);
            }
        }
        return;
    }
    let file = std::fs::read(&a[1]).unwrap();
    let res = Res::parse(&file).unwrap();
    let needle = a.get(2).cloned().unwrap_or_default();
    for e in &res.entries {
        let body = res.read(&file, e).unwrap();
        let hit = !needle.is_empty() && body.windows(needle.len()).any(|w| w == needle.as_bytes());
        if needle.is_empty() || hit {
            println!("{} {}", e.name, e.size);
        }
        if a.get(3).is_some_and(|m| e.name.eq_ignore_ascii_case(m)) {
            println!("{}", String::from_utf8_lossy(&body));
        }
    }
}
