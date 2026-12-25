fn main() {
    let home = std::env::args().nth(1).expect("a home folder").into();
    let mut reader = kavra_core::logs::Reader::new(home, "/kavra");
    reader.read(chrono::Local::now());
    println!("{}", serde_json::to_string_pretty(&reader.read(chrono::Local::now())).unwrap());
}
