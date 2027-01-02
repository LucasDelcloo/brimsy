//! Contenido personalizable del notch cerrado: widgets extra (reloj,
//! Wi-Fi/cable, contador de avisos sin leer, volumen e icono decorativo).
//! Lógica pura en `core`, sin llamadas a Windows.

use crate::todo::lenient;
use serde::{Deserialize, Serialize};

fn or_bool<'de, D: serde::Deserializer<'de>, const V: bool>(d: D) -> Result<bool, D::Error> {
    let v = serde_json::Value::deserialize(d)?;
    Ok(v.as_bool().unwrap_or(V))
}

/// Icono decorativo opcional que el usuario puede fijar en el notch cerrado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CustomIcon {
    #[default]
    None,
    Sparkle,
    Coffee,
    Leaf,
    Shield,
    Terminal,
    Activity,
    Music,
    Calendar,
}

impl CustomIcon {
    pub const ALL: [CustomIcon; 9] = [
        CustomIcon::None,
        CustomIcon::Sparkle,
        CustomIcon::Coffee,
        CustomIcon::Leaf,
        CustomIcon::Shield,
        CustomIcon::Terminal,
        CustomIcon::Activity,
        CustomIcon::Music,
        CustomIcon::Calendar,
    ];
}

/// Qué elementos adicionales aparecen en el notch cerrado (sin abrir ni en
/// modo minimalista). De fábrica todos los nuevos están apagados y el reloj
/// encendido, manteniendo el aspecto exacto de hoy.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ClosedWidgets {
    #[serde(deserialize_with = "or_bool::<_, true>")]
    pub show_clock: bool,
    #[serde(deserialize_with = "or_bool::<_, false>")]
    pub show_wifi: bool,
    #[serde(deserialize_with = "or_bool::<_, false>")]
    pub show_notifications: bool,
    #[serde(deserialize_with = "or_bool::<_, false>")]
    pub show_volume: bool,
    #[serde(deserialize_with = "lenient")]
    pub custom_icon: CustomIcon,
}

impl Default for ClosedWidgets {
    fn default() -> Self {
        Self {
            show_clock: true,
            show_wifi: false,
            show_notifications: false,
            show_volume: false,
            custom_icon: CustomIcon::None,
        }
    }
}

/// Configuración agrupada para el notch cerrado.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ClosedNotchSettings {
    #[serde(deserialize_with = "lenient")]
    pub widgets: ClosedWidgets,
}

impl ClosedNotchSettings {
    pub fn sanitized(self) -> Self {
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_preserve_stock_closed_notch() {
        let cfg = ClosedNotchSettings::default();
        assert!(cfg.widgets.show_clock);
        assert!(!cfg.widgets.show_wifi);
        assert!(!cfg.widgets.show_notifications);
        assert!(!cfg.widgets.show_volume);
        assert_eq!(cfg.widgets.custom_icon, CustomIcon::None);
    }

    #[test]
    fn bad_json_fields_fall_back_leniently() {
        let json = r#"{
            "widgets": { "show_clock": "nope", "show_wifi": true, "custom_icon": "Unknown" }
        }"#;
        let cfg: ClosedNotchSettings = serde_json::from_str(json).unwrap();
        assert!(cfg.widgets.show_clock);
        assert!(cfg.widgets.show_wifi);
        assert_eq!(cfg.widgets.custom_icon, CustomIcon::None);
    }
}
