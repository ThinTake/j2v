use crate::world::MathWorld;
use typst_layout::PagedDocument;

pub struct RenderedMath {
    pub svg: String,
    pub width: f32,
    pub height: f32,
}

pub fn compile_to_svg(
    formula: &str,
    font_size: f32,
    color_rgba: u32,
    display_mode: bool,
) -> Result<RenderedMath, String> {
    let r = ((color_rgba >> 24) & 0xFF) as u8;
    let g = ((color_rgba >> 16) & 0xFF) as u8;
    let b = ((color_rgba >> 8) & 0xFF) as u8;
    let a = (color_rgba & 0xFF) as u8;
    let color_hex = format!("#{:02x}{:02x}{:02x}{:02x}", r, g, b, a);

    let trimmed = formula.trim();
    // If formula already contains enclosing `$`, strip them so we control math mode cleanly
    let math_inner = if trimmed.starts_with('$') && trimmed.ends_with('$') && trimmed.len() >= 2 {
        &trimmed[1..trimmed.len() - 1]
    } else {
        trimmed
    };

    let math_block = if display_mode {
        format!("$ {math_inner} $")
    } else {
        format!("${math_inner}$")
    };

    let source = format!(
        "#set page(width: auto, height: auto, margin: 0pt, fill: none)\n\
         #set text(fill: rgb(\"{color_hex}\"), size: {font_size}pt)\n\
         {math_block}\n"
    );

    let world = MathWorld::new(source);
    let warned = typst::compile::<PagedDocument>(&world);
    let doc = warned
        .output
        .map_err(|errs| format!("Typst compilation error: {:?}", errs))?;

    let page = doc
        .pages()
        .first()
        .ok_or_else(|| "No pages produced by Typst".to_string())?;

    let opts = typst_svg::SvgOptions::default();
    let svg = typst_svg::svg(page, &opts);
    let width = page.frame.size().x.to_pt() as f32;
    let height = page.frame.size().y.to_pt() as f32;

    Ok(RenderedMath { svg, width, height })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_compile_euler_identity() {
        let result = compile_to_svg("e^(i pi) + 1 = 0", 36.0, 0x38bdf8ff, true).expect("compile euler");
        assert!(result.width > 0.0);
        assert!(result.height > 0.0);
        assert!(result.svg.contains("<svg"));
        assert!(result.svg.contains("</svg>"));
    }

    #[test]
    fn test_compile_quadratic_formula() {
        let result = compile_to_svg("x = (-b +- sqrt(b^2 - 4 a c)) / (2 a)", 40.0, 0x34d399ff, true).expect("compile quadratic");
        assert!(result.width > 0.0);
        assert!(result.height > 0.0);
        assert!(result.svg.contains("<svg"));
    }

    #[test]
    fn test_compile_matrix() {
        let result = compile_to_svg("mat(1, 2; 3, 4)", 32.0, 0xffffffff, true).expect("compile matrix");
        assert!(result.width > 0.0);
        assert!(result.height > 0.0);
    }
}
