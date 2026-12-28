// Local development bridge. Each request and response occupies exactly one line.
use std::io::{self, BufRead};
fn main() {
    let mut app = sitehako_core::Manager::new();
    for s in io::stdin().lock().lines().map_while(Result::ok) {
        let a: Vec<String> = s.split('\t').map(String::from).collect();
        match app.request(&a[0], &a[1..]) {
            Ok(v) if v.iter().all(|s| !s.contains(['\t', '\r', '\n'])) => println!(
                "ok{}",
                v.iter().map(|s| format!("\t{s}")).collect::<String>()
            ),
            Ok(_) => println!("error\tio"),
            Err(code) => println!("error\t{code}"),
        }
    }
}
