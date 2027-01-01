//! Colocación horizontal del notch en la pantalla: desplazamiento elegido por
//! el usuario (0..=1, donde 0.5 es el centro exacto) y esquiva lateral cuando
//! el puntero se acerca. Lógica pura en DIPs, sin llamadas a Windows.

/// Centro de la pantalla (comportamiento de fábrica).
pub const DEFAULT_OFFSET: f32 = 0.5;

/// Margen magnético alrededor del centro al arrastrar (dp).
pub const SNAP_CENTER_DP: f32 = 10.0;

/// Aire mínimo entre las orejas del notch y el borde físico del monitor (dp),
/// para que ni la oreja cóncava ni la esquina inferior se recorten en los extremos.
pub const EDGE_PAD_DP: f32 = 4.0;

/// Acota un desplazamiento guardado o arrastrado a `0.0..=1.0`, con `0.5` si no
/// es finito.
pub fn sanitize_offset(v: f32) -> f32 {
    if v.is_finite() {
        v.clamp(0.0, 1.0)
    } else {
        DEFAULT_OFFSET
    }
}

/// Centro horizontal (en DIPs desde el borde izquierdo del monitor) donde
/// descansa el notch cerrado para un `offset` en `0.0..=1.0`. Deja margen para
/// el cuerpo cerrado y sus orejas cóncavas; con `0.5` devuelve siempre el
/// centro exacto del monitor.
pub fn anchor_x(offset: f32, mon_w_dp: f32, closed_w: f32, shoulder: f32) -> f32 {
    let margin = (closed_w / 2.0 + shoulder + EDGE_PAD_DP).max(0.0);
    let span = mon_w_dp - 2.0 * margin;
    if span <= 0.0 {
        return mon_w_dp / 2.0;
    }
    let off = sanitize_offset(offset);
    if (off - DEFAULT_OFFSET).abs() < 1e-6 {
        return mon_w_dp / 2.0;
    }
    margin + off * span
}

/// Convierte una coordenada X del puntero (en DIPs desde el borde izquierdo del
/// monitor) en el `offset` normalizado `0.0..=1.0`. Con `snap_center`, cerca
/// del centro se imanta exactamente a `0.5`.
pub fn offset_from_x(x_dp: f32, mon_w_dp: f32, closed_w: f32, shoulder: f32, snap_center: bool) -> f32 {
    if snap_center && (x_dp - mon_w_dp / 2.0).abs() <= SNAP_CENTER_DP {
        return DEFAULT_OFFSET;
    }
    let margin = (closed_w / 2.0 + shoulder + EDGE_PAD_DP).max(0.0);
    let span = mon_w_dp - 2.0 * margin;
    if span <= 0.0 {
        return DEFAULT_OFFSET;
    }
    ((x_dp - margin) / span).clamp(0.0, 1.0)
}

/// Acota el centro horizontal deseado de un cuerpo de ancho `body_w` (más sus
/// orejas `shoulder` y el aire de borde) para que nunca se recorte contra el monitor.
pub fn clamped_center_x(desired_x_dp: f32, mon_w_dp: f32, body_w: f32, shoulder: f32) -> f32 {
    let margin = (body_w / 2.0 + shoulder + EDGE_PAD_DP).max(0.0);
    if mon_w_dp <= 2.0 * margin {
        return mon_w_dp / 2.0;
    }
    desired_x_dp.clamp(margin, mon_w_dp - margin)
}

/// Calcula la X en píxeles físicos de la superficie del notch (acotada al
/// monitor) y la X local `cx` en DIPs correspondiente a `anchor_x_dp`.
/// Con `anchor_x_dp` en el centro del monitor coincide exactamente con el
/// cálculo centrado tradicional.
pub fn surface_and_cx(anchor_x_dp: f32, surface_w_px: i32, mon_left_px: i32, mon_w_px: i32, scale: f32) -> (i32, f32) {
    let s = scale.max(0.01);
    let mon_mid_dp = mon_w_px as f32 / s / 2.0;
    if (anchor_x_dp - mon_mid_dp).abs() < 0.01 {
        let sx = mon_left_px + (mon_w_px - surface_w_px) / 2;
        return (sx, surface_w_px as f32 / 2.0 / s);
    }
    let desired_px = (anchor_x_dp * s).round() as i32;
    let max_rel = (mon_w_px - surface_w_px).max(0);
    let rel_x = (desired_px - surface_w_px / 2).clamp(0, max_rel);
    let sx = mon_left_px + rel_x;
    let cx = (anchor_x_dp * s - rel_x as f32) / s;
    (sx, cx)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_offset_is_exact_center() {
        assert_eq!(anchor_x(0.5, 1920.0, 150.0, 10.0), 960.0);
        assert_eq!(anchor_x(f32::NAN, 1920.0, 150.0, 10.0), 960.0);
        let (sx, cx) = surface_and_cx(960.0, 600, 0, 1920, 1.0);
        assert_eq!(sx, 660);
        assert_eq!(cx, 300.0);
    }

    #[test]
    fn offset_clamps_within_margins_and_roundtrips() {
        let left = anchor_x(0.0, 1920.0, 150.0, 10.0);
        let right = anchor_x(1.0, 1920.0, 150.0, 10.0);
        assert_eq!(left, 85.0 + EDGE_PAD_DP);
        assert_eq!(right, 1835.0 - EDGE_PAD_DP);
        let x = anchor_x(0.25, 1920.0, 150.0, 10.0);
        let back = offset_from_x(x, 1920.0, 150.0, 10.0, false);
        assert!((back - 0.25).abs() < 1e-5);
    }

    #[test]
    fn drag_snaps_to_center_within_threshold() {
        assert_eq!(offset_from_x(965.0, 1920.0, 150.0, 10.0, true), 0.5);
        assert_eq!(offset_from_x(952.0, 1920.0, 150.0, 10.0, true), 0.5);
        assert_ne!(offset_from_x(980.0, 1920.0, 150.0, 10.0, true), 0.5);
    }

    #[test]
    fn expanded_body_clamps_inside_monitor() {
        let c = clamped_center_x(89.0, 1920.0, 420.0, 22.0);
        assert_eq!(c, 232.0 + EDGE_PAD_DP);
        let c_right = clamped_center_x(1831.0, 1920.0, 420.0, 22.0);
        assert_eq!(c_right, 1688.0 - EDGE_PAD_DP);
    }

    #[test]
    fn surface_clamps_at_left_edge_while_cx_tracks_anchor() {
        let (sx, cx) = surface_and_cx(100.0, 600, 1000, 1920, 1.0);
        assert_eq!(sx, 1000);
        assert_eq!(cx, 100.0);
    }
}
