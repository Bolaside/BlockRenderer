use std::path::Path;
use std::process::exit;

use glam::Mat2;
use glam::Vec2;
use image::DynamicImage;
use image::GenericImageView;
use image::ImageBuffer;
use image::RgbaImage;
use inquire::Select;
use inquire::ui::Color;
use inquire::ui::RenderConfig;
use inquire::ui::StyleSheet;
use inquire::ui::Styled;
use walkdir::WalkDir;

/// Texture directory from project root directory
const TEXTURE_DIR: &str = "textures";

/// Render directory from project root directory
const RENDER_DIR: &str = "renders";

/// Image padding coefficient
///
/// Value range: `[0; 1)`
const IMAGE_PADDING: f32 = 0.05;

fn main() {
    if !Path::new(TEXTURE_DIR).exists() {
        eprintln!("Error: `./textures/` path doesn't exist");
        return;
    }

    let mut options: Vec<String> = WalkDir::new(TEXTURE_DIR)
        .into_iter()
        .filter_map(|entry| entry.ok())
        .filter(|entry| {
            entry
                .path()
                .extension()
                .map_or(false, |extension| extension == "png")
        })
        .map(|entry| entry.file_name().to_string_lossy().to_string())
        .collect();
    if options.is_empty() {
        eprintln!("Error: `./textures/` doesn't contain any valid `.png` files");
        return;
    }
    options.sort();

    inquire::set_global_render_config(get_render_config());

    let texture_name = Select::new("Select a texture:", options)
        .prompt()
        .unwrap_or_else(|_| exit(0));

    let sizes: Vec<u32> = vec![32, 64, 128, 256, 512];
    let size = Select::new("Select output resolution:", sizes)
        .prompt()
        .unwrap_or_else(|_| exit(0));
    let size_str = format!("{}x{}", size, size);

    let texture_path = Path::new(TEXTURE_DIR).join(&texture_name);
    let image_file = image::open(&texture_path).expect("Failed to open image");

    println!("Rendering {} at {}...", texture_name, size_str);

    let output = render_block(&image_file, size);
    let output_filename = format!("{}/render_{}_{}", RENDER_DIR, size_str, texture_name);
    output
        .save(&output_filename)
        .expect("Failed to save rendered image");

    println!("Successfully saved to `./{}`", output_filename);
}

fn render_block(texture: &DynamicImage, output_size: u32) -> RgbaImage {
    let mut canvas = ImageBuffer::new(output_size, output_size);
    let junction = Vec2::new(output_size as f32 / 2.0, output_size as f32 / 2.0);
    let scale = (output_size as f32 * (0.5 - IMAGE_PADDING / 2.0)).floor();

    // to get an even, non-stretched cube, we use cos(30°) for width and sin(30°)
    // for height
    let angle = (30.0 as f32).to_radians();
    let iso_width = scale * angle.cos();
    let iso_height = scale * angle.sin();

    // IMPORTANT: +X is right, +Y is down!!!!!!!!!!!!!!!! the
    let vec_up_left = Vec2::new(-iso_width, -iso_height);
    let vec_up_right = Vec2::new(iso_width, -iso_height);
    // let vec_down_left = Vec2::new(-iso_width, iso_height);
    let vec_down_right = Vec2::new(iso_width, iso_height);
    let vec_vertical = Vec2::new(0.0, scale);

    let top_origin = junction + vec_up_left;
    let top_u = vec_up_right; // top-left → top-right
    let top_v = vec_down_right; // top-left → junction
    draw_face(&mut canvas, texture, top_origin, top_u, top_v, 1.0);

    let left_origin = top_origin;
    let left_u = vec_down_right; // down-right → junction
    let left_v = vec_vertical; // straight down
    draw_face(&mut canvas, texture, left_origin, left_u, left_v, 0.6);

    let right_origin = junction;
    let right_u = vec_up_right; // up-right → far right corner
    let right_v = vec_vertical; // the central ceam. straight down
    draw_face(&mut canvas, texture, right_origin, right_u, right_v, 0.4);

    canvas
}

fn draw_face(
    canvas: &mut RgbaImage,
    texture: &DynamicImage,
    origin: Vec2,
    u_vec: Vec2,
    v_vec: Vec2,
    brightness: f32,
) {
    let (texture_width, texture_height) = texture.dimensions();
    let (canvas_width, canvas_height) = canvas.dimensions();

    let inverse_matrix = Mat2::from_cols(u_vec, v_vec).inverse();

    // calculate bounding box
    let p0 = origin;
    let p1 = origin + u_vec;
    let p2 = origin + v_vec;
    let p3 = origin + u_vec + v_vec;

    let min_x = p0.x.min(p1.x).min(p2.x).min(p3.x).floor() as i32;
    let max_x = p0.x.max(p1.x).max(p2.x).max(p3.x).ceil() as i32;
    let min_y = p0.y.min(p1.y).min(p2.y).min(p3.y).floor() as i32;
    let max_y = p0.y.max(p1.y).max(p2.y).max(p3.y).ceil() as i32;

    for y in min_y..max_y {
        for x in min_x..max_x {
            if x < 0 || x >= canvas_width as i32 || y < 0 || y >= canvas_height as i32 {
                continue;
            }

            let uv = inverse_matrix * (Vec2::new(x as f32, y as f32) - origin);

            if !(uv.x >= 0.0 && uv.x < 1.0 && uv.y >= 0.0 && uv.y < 1.0) {
                continue;
            }

            // nearest neighbor sampling
            // subtracting 0.01 prevents floating point errors hitting index == width
            let texture_x = (uv.x * texture_width as f32 - 0.01).max(0.0) as u32;
            let texture_y = (uv.y * texture_height as f32 - 0.01).max(0.0) as u32;

            if texture_x >= texture_width || texture_y >= texture_height {
                continue;
            }

            let mut pixel = texture.get_pixel(texture_x, texture_y);

            if pixel[3] > 0 {
                for i in 0..3 {
                    pixel[i] = (pixel[i] as f32 * brightness).clamp(0.0, 255.0) as u8;
                }

                canvas.put_pixel(x as u32, y as u32, pixel);
            }
        }
    }
}

fn get_render_config() -> RenderConfig<'static> {
    let mut render_config = RenderConfig::default_colored();
    let gray = Color::rgb(160, 160, 160);

    // this is overkill lmao
    macro_rules! recolor {
        ($prop:ident, $color:expr) => {
            render_config.$prop = render_config.$prop.with_fg($color);
        };
    }

    recolor!(prompt_prefix, gray);
    recolor!(answered_prompt_prefix, gray);
    recolor!(help_message, gray);
    recolor!(answer, gray);
    recolor!(highlighted_option_prefix, gray);
    render_config.selected_option = Some(StyleSheet::new().with_fg(gray));

    render_config.scroll_up_prefix = Styled::new("↑");
    render_config.scroll_down_prefix = Styled::new("↓");

    render_config
}
