//! Ponto de entrada do executavel nativo Windows `burn.exe`.
//!
//! Em compilacao `--release`, utiliza `windows_subsystem = "windows"` para abrir
//! diretamente a janela grafica sem exibir janela de console preta ao fundo.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use burn::ui::BurnApp;
use eframe::egui;

fn main() -> eframe::Result<()> {
    let icon = build_burn_icon();
    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(concat!("Burn v", env!("CARGO_PKG_VERSION"), " - Busca Instantanea no Windows"))
            .with_inner_size([1200.0, 740.0])
            .with_min_inner_size([820.0, 500.0])
            .with_icon(icon),
        ..Default::default()
    };

    eframe::run_native(
        "Burn",
        native_options,
        Box::new(|cc| Ok(Box::new(BurnApp::new(cc)))),
    )
}

/// Gera em memoria o icone 32x32 RGBA do Burn (chama estilizada sobre fundo escuro)
/// evitando dependencia de arquivos externos junto ao `.exe`.
fn build_burn_icon() -> egui::IconData {
    const SIZE: usize = 32;
    let mut rgba = vec![0u8; SIZE * SIZE * 4];

    for y in 0..SIZE {
        for x in 0..SIZE {
            let idx = (y * SIZE + x) * 4;
            let fx = (x as f32 - 15.5) / 15.5;
            let fy = (y as f32 - 15.5) / 15.5;
            let dist = (fx * fx + fy * fy).sqrt();

            if dist > 0.96 {
                // Transparente fora do circulo do icone
                rgba[idx..idx + 4].copy_from_slice(&[0, 0, 0, 0]);
                continue;
            }

            // Fundo circular escuro com borda laranja suave
            let mut color = if dist > 0.86 {
                [255u8, 107, 53, 255]
            } else {
                [20u8, 24, 34, 255]
            };

            // Silhueta central de chama (gradiente laranja -> amarelo)
            let flame_x = fx.abs();
            let flame_y = fy + 0.15;
            let outer_flame =
                flame_y > -0.62 && flame_y < 0.65 && flame_x < (0.48 * (1.0 - (flame_y + 0.62) / 1.35) + 0.18 * (1.0 - flame_y * flame_y).max(0.0));
            let inner_flame =
                flame_y > -0.25 && flame_y < 0.55 && flame_x < (0.24 * (1.0 - (flame_y + 0.25) / 0.95));

            if inner_flame {
                color = [255, 214, 102, 255];
            } else if outer_flame {
                color = [255, 107, 53, 255];
            }

            rgba[idx..idx + 4].copy_from_slice(&color);
        }
    }

    egui::IconData {
        rgba,
        width: SIZE as u32,
        height: SIZE as u32,
    }
}
