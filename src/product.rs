//! Product identity is selected by the executable, never inferred from installed tools.
use image::{DynamicImage, Rgba, RgbaImage};
use serde::{Deserialize, Serialize};
use std::{env, path::PathBuf, sync::OnceLock};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Product {
    Dfacm,
    Reader,
    Codex,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Integration {
    Dfacm,
    Github,
    Codex,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Integrations {
    pub dfacm: bool,
    pub github: bool,
    pub codex: bool,
}

impl Integrations {
    pub fn enabled(&self, product: Product, integration: Integration) -> bool {
        product.owns(integration)
            || match integration {
                Integration::Dfacm => self.dfacm,
                Integration::Github => self.github,
                Integration::Codex => self.codex,
            }
    }
    pub fn set(&mut self, integration: Integration, enabled: bool) {
        *match integration {
            Integration::Dfacm => &mut self.dfacm,
            Integration::Github => &mut self.github,
            Integration::Codex => &mut self.codex,
        } = enabled;
    }
    pub fn pages(&self, product: Product) -> Vec<&'static str> {
        let mut pages = vec![product.home()];
        for (name, integration) in [
            ("tasks", Integration::Dfacm),
            ("calendar", Integration::Dfacm),
            ("github", Integration::Github),
            ("codex", Integration::Codex),
        ] {
            if self.enabled(product, integration) && !pages.contains(&name) {
                pages.push(name);
            }
        }
        pages
    }
}

static CURRENT: OnceLock<Product> = OnceLock::new();
pub(crate) fn initialize(product: Product) {
    let _ = CURRENT.set(product);
}
pub fn current() -> Product {
    *CURRENT.get().unwrap_or(&Product::Dfacm)
}

impl Product {
    pub const fn title(self) -> &'static str {
        match self {
            Self::Dfacm => "DFACM 待办",
            Self::Reader => "Patchlyra",
            Self::Codex => "Codex 进度",
        }
    }
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Dfacm => "dfacm",
            Self::Reader => "reader",
            Self::Codex => "codex",
        }
    }
    pub const fn home(self) -> &'static str {
        match self {
            Self::Dfacm => "tasks",
            Self::Reader => "github",
            Self::Codex => "codex",
        }
    }
    pub const fn identity(self) -> &'static str {
        // Keep legacy identities, storage and startup keys across the brand rename.
        match self {
            Self::Dfacm => "DFACM.Reminders",
            Self::Reader => "PRReader.Desktop",
            Self::Codex => "Codex.Progress",
        }
    }
    pub const fn binary(self) -> &'static str {
        match self {
            Self::Dfacm => "dfacm-reminders.exe",
            Self::Reader => "patchlyra-desktop.exe",
            Self::Codex => "codex-progress.exe",
        }
    }
    pub const fn filename(self) -> &'static str {
        match self {
            Self::Dfacm => "DFACM-Reminders-x64.exe",
            Self::Reader => "Patchlyra-x64.exe",
            Self::Codex => "Codex-Progress-x64.exe",
        }
    }
    pub const fn widget_class(self) -> &'static str {
        match self {
            Self::Dfacm => "DFACM.Reminders.Widget.1",
            Self::Reader => "PRReader.Desktop.Widget.1",
            Self::Codex => "Codex.Progress.Widget.1",
        }
    }
    pub const fn window_class(self) -> &'static str {
        match self {
            Self::Dfacm => "DFACM.Reminders.Main.1",
            Self::Reader => "PRReader.Desktop.Main.1",
            Self::Codex => "Codex.Progress.Main.1",
        }
    }
    pub const fn startup_name(self) -> &'static str {
        match self {
            Self::Dfacm => "DFACM Reminders",
            Self::Reader => "PR Reader Desktop",
            Self::Codex => "Codex Progress",
        }
    }
    pub const fn preferences_key(self) -> &'static str {
        match self {
            Self::Dfacm => r"Software\DFACM\Reminders",
            Self::Reader => r"Software\PRReader\Desktop",
            Self::Codex => r"Software\CodexProgress",
        }
    }
    pub const fn data_env(self) -> &'static str {
        match self {
            Self::Dfacm => "DFACM_REMINDERS_DATA",
            Self::Reader => "PR_READER_DESKTOP_DATA",
            Self::Codex => "CODEX_PROGRESS_DATA",
        }
    }
    pub const fn relative_directory(self) -> &'static str {
        match self {
            Self::Dfacm => "DFACM/Reminders",
            Self::Reader => "PRReader/Desktop",
            Self::Codex => "CodexProgress",
        }
    }
    pub fn data_path(self) -> Option<PathBuf> {
        env::var_os(self.data_env())
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .or_else(|| {
                env::var_os("LOCALAPPDATA").map(|v| {
                    PathBuf::from(v)
                        .join(self.relative_directory())
                        .join(if self == Self::Dfacm {
                            "tasks.json"
                        } else {
                            "settings.json"
                        })
                })
            })
    }
    pub fn owns(self, integration: Integration) -> bool {
        matches!(
            (self, integration),
            (Self::Dfacm, Integration::Dfacm)
                | (Self::Reader, Integration::Github)
                | (Self::Codex, Integration::Codex)
        )
    }
    pub fn mutex(self, sample: bool, demo: bool) -> String {
        format!(
            r"Local\{}.{mode}",
            self.identity(),
            mode = if sample {
                "Preview"
            } else if demo {
                "Demo"
            } else {
                "App"
            }
        )
    }
    pub fn icon(self) -> DynamicImage {
        if self == Self::Dfacm {
            return image::load_from_memory(include_bytes!("brand.png")).expect("local icon");
        }
        let mut image = RgbaImage::new(256, 256);
        let color = if self == Self::Reader {
            [91, 89, 207, 255]
        } else {
            [29, 123, 128, 255]
        };
        for y in 0..256u32 {
            for x in 0..256u32 {
                let dx = (x as i32 - 128).abs();
                let dy = (y as i32 - 128).abs();
                if dx <= 82 || dy <= 82 || (dx - 82).pow(2) + (dy - 82).pow(2) <= 42 * 42 {
                    image.put_pixel(x, y, Rgba(color));
                }
            }
        }
        let mut line = |x1: i32, y1: i32, x2: i32, y2: i32| {
            let steps = (x2 - x1).abs().max((y2 - y1).abs()).max(1);
            for n in 0..=steps {
                let x = x1 + (x2 - x1) * n / steps;
                let y = y1 + (y2 - y1) * n / steps;
                for dy in -7..=7 {
                    for dx in -7..=7 {
                        if dx * dx + dy * dy <= 49
                            && (0..256).contains(&(x + dx))
                            && (0..256).contains(&(y + dy))
                        {
                            image.put_pixel(
                                (x + dx) as u32,
                                (y + dy) as u32,
                                Rgba([255, 255, 255, 255]),
                            );
                        }
                    }
                }
            }
        };
        if self == Self::Reader {
            line(80, 76, 80, 180);
            line(174, 176, 174, 111);
            line(174, 111, 151, 88);
            line(151, 88, 117, 88);
            line(131, 73, 116, 88);
            line(116, 88, 131, 103);
            for (x, y) in [(80, 76), (80, 180), (174, 176)] {
                line(x - 10, y, x + 10, y);
                line(x, y - 10, x, y + 10);
            }
        } else {
            line(71, 89, 109, 127);
            line(109, 127, 71, 165);
            line(140, 170, 190, 170);
        }
        DynamicImage::ImageRgba8(image)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fresh_products_have_only_their_own_pages() {
        let prefs = Integrations::default();
        assert_eq!(prefs.pages(Product::Dfacm), ["tasks", "calendar"]);
        assert_eq!(prefs.pages(Product::Reader), ["github"]);
        assert_eq!(prefs.pages(Product::Codex), ["codex"]);
    }
    #[test]
    fn optional_integration_can_be_revoked_without_disabling_the_product() {
        let mut prefs = Integrations::default();
        prefs.set(Integration::Github, true);
        assert!(prefs.pages(Product::Dfacm).contains(&"github"));
        prefs.set(Integration::Github, false);
        assert!(!prefs.pages(Product::Dfacm).contains(&"github"));
        assert!(prefs.enabled(Product::Reader, Integration::Github));
    }
    #[test]
    fn identities_and_storage_are_disjoint() {
        let products = [Product::Dfacm, Product::Reader, Product::Codex];
        for (n, a) in products.iter().enumerate() {
            for b in &products[n + 1..] {
                assert_ne!(a.mutex(false, false), b.mutex(false, false));
                assert_ne!(a.relative_directory(), b.relative_directory());
                assert_ne!(a.widget_class(), b.widget_class());
                assert_ne!(a.startup_name(), b.startup_name());
                assert_ne!(a.preferences_key(), b.preferences_key());
            }
        }
        assert_eq!(
            Product::Dfacm.mutex(false, false),
            r"Local\DFACM.Reminders.App"
        );
    }
    #[test]
    fn patchlyra_preserves_reader_data_startup_and_single_instance() {
        let reader = Product::Reader;
        assert_eq!(reader.title(), "Patchlyra");
        assert_eq!(reader.filename(), "Patchlyra-x64.exe");
        assert_eq!(reader.relative_directory(), "PRReader/Desktop");
        assert_eq!(reader.preferences_key(), r"Software\PRReader\Desktop");
        assert_eq!(reader.startup_name(), "PR Reader Desktop");
        assert_eq!(reader.data_env(), "PR_READER_DESKTOP_DATA");
        assert_eq!(reader.mutex(false, false), r"Local\PRReader.Desktop.App");
        assert_eq!(reader.window_class(), "PRReader.Desktop.Main.1");
        assert_eq!(reader.widget_class(), "PRReader.Desktop.Widget.1");
    }
}
