fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    let mut ico = vec![0, 0, 1, 0, 4, 0];
    let mut data = Vec::new();
    for n in [16i32, 32, 64, 128] {
        let mask = n * ((n + 31) / 32) * 4;
        ico.extend([n as u8, n as u8, 0, 0, 1, 0, 32, 0]);
        ico.extend((40 + n * n * 4 + mask).to_le_bytes());
        ico.extend((70 + data.len() as i32).to_le_bytes());
        for val in [40, n, 2 * n, 0x200001, 0, n * n * 4, 0, 0, 0, 0] {
            data.extend(val.to_le_bytes());
        }
        for y in (0..n).rev() {
            for x in 0..n {
                let x = (x as f32 + 0.5) / n as f32;
                let y = (y as f32 + 0.5) / n as f32;
                let mut color =
                    if (x - x.clamp(0.24, 0.76)).powi(2) + (y - y.clamp(0.24, 0.76)).powi(2) > 0.04
                    {
                        0u32
                    } else if (0.15..0.85).contains(&x) && (0.39..0.86).contains(&y) {
                        0xff48484a
                    } else {
                        0xff202124
                    };
                for (i, c) in [0xff2997ff, 0xffbf78ff, 0xffff9f0a, 0xff40c8be]
                    .iter()
                    .enumerate()
                {
                    if (x - 0.215 - 0.19 * i as f32).powi(2) + (y - 0.24).powi(2) < 0.005 {
                        color = *c
                    }
                }
                data.extend(color.to_le_bytes())
            }
        }
        data.resize(data.len() + mask as usize, 0);
    }
    ico.extend(data);
    let path = out.join("AgentBar.ico");
    std::fs::write(&path, ico).unwrap();
    let rc = out.join("agentbar.rc");
    std::fs::write(
        &rc,
        format!(
            "1 ICON \"{}\"",
            path.display().to_string().replace('\\', "/")
        ),
    )
    .unwrap();
    embed_resource::compile(&rc, embed_resource::NONE)
        .manifest_required()
        .unwrap();
}
