//! Rowowddon: a lightweight World of Warcraft addon manager.

use rowowddon::flavor::Flavor;

fn main() {
    println!("Rowowddon {}", env!("CARGO_PKG_VERSION"));
    println!("Supported flavors:");
    for flavor in Flavor::ALL {
        println!("  - {} ({})", flavor.display_name(), flavor.folder_name());
    }
}
