//! Shadings that are painted by themselves and not as the colour of a shape. hayro paints a box of the
//! whole page with them.

use crate::support::File;
use difftych_hayro::Pdf;
use difftych_model::{Content, Paint, Rect, Shading};

const FUNCTION: &str = "/Function << /FunctionType 2 /Domain [0 1] /C0 [1 1 1] /C1 [0 0 1] /N 1 >>";

/// What is painted by a form that paints a shading in a box of 20 pt by 20 pt, or without a box, put at a
/// place 100 pt above the lower edge of the page and further up.
fn painted(shading: &File, bounds: &str, up: f32) -> (Rect, Rect, Shading) {
    let mut file = shading.clone();
    file.add(
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] /Contents 5 0 R
         /Resources << /XObject << /Fm 6 0 R >> >> >>",
    );
    file.stream("", format!("q 1 0 0 1 50 {} cm /Fm Do Q", 100.0 + up).as_bytes());
    let form = format!("/Type /XObject /Subtype /Form {bounds} /Resources << /Shading << /Sh 3 0 R >> >>");
    file.stream(&form, b"/Sh sh");
    let page = Pdf::open(file.bytes()).unwrap().read(&[0], 1).remove(0).unwrap();
    let [element] = &page.drawing.elements[..] else { panic!("{:?}", page.drawing.elements) };
    let (Content::Path { shape, .. }, Some(Paint::Shading(shading))) = (&element.content, &element.paint)
    else {
        panic!("{element:?}")
    };
    (shape.as_rect().unwrap(), element.ink, Shading::clone(shading))
}

fn file(shading: impl FnOnce(&mut File)) -> File {
    let mut file = File::default();
    file.add("<< /Type /Catalog /Pages 2 0 R >>");
    file.add("<< /Type /Pages /Kids [4 0 R] /Count 1 >>");
    shading(&mut file);
    file
}

fn assert_moves(shading: &File, bounds: &str, expected: Rect) {
    let (old, new) = (painted(shading, bounds, 0.0), painted(shading, bounds, 13.4));
    let moved = Rect::new(expected.left, expected.top - 13.4, expected.right, expected.bottom - 13.4);
    let near = |a: &Rect, b: &Rect| a.contains(b, 0.001) && b.contains(a, 0.001);
    for (found, expected) in [(&old, expected), (&new, moved)] {
        assert!(near(&found.0, &expected) && near(&found.1, &expected), "{found:?} {expected:?}");
    }
    assert_eq!(old.2.digest, new.2.digest);
    assert!((old.2.origin.y - new.2.origin.y - 13.4).abs() < 0.001);
}

#[test]
fn a_ball_moves_with_the_form_that_draws_it() {
    let coords = "/Coords [7 13 0 10 10 10] /Extend [true false]";
    let ball = file(|file| {
        file.add(format!("<< /ShadingType 3 /ColorSpace /DeviceRGB {coords} {FUNCTION} >>"));
    });
    assert_moves(&ball, "/BBox [0 0 20 20]", Rect::new(50.0, 80.0, 70.0, 100.0));
}

#[test]
fn a_mesh_reaches_as_far_as_its_corners() {
    // Three corners at (0, 0), (30, 0) and (0, 40.5): a flag, two places and a colour each.
    let corners = [0, 0, 0, 0, 0, 255, 0, 128, 0, 0, 255, 255];
    let mesh = file(|file| {
        file.stream(
            &format!(
                "/ShadingType 4 /ColorSpace /DeviceRGB /BitsPerCoordinate 8 /BitsPerComponent 8
                 /BitsPerFlag 8 /Decode [0 30 0 40.5 0 1] {FUNCTION}"
            ),
            &corners,
        );
    });
    assert_moves(&mesh, "/BBox [-100 -100 200 200]", Rect::new(50.0, 59.5, 80.0, 100.0));
}
