use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use crate::loras::LoraRegistryItem;
use crate::prompt_agent::SelectedLora;

const EMBEDDED_EDIT_SMART_PRESETS_JSON: &str =
    include_str!("../../resources/edit_smart_presets.json");

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EditSmartPresetOptions {
    // muscle_body
    #[serde(default)]
    pub physique: Option<String>, // "fitness" | "bodybuilder" | "hardcore" | "super_hardcore" | "lean" | "curvy"
    #[serde(default)]
    pub outfit_variant: Option<String>, // "keep_tight" | "gym" | "topless" | "nude_18"
    #[serde(default)]
    pub boost_vascularity: Option<bool>,
    #[serde(default)]
    pub protect_face_hair: Option<bool>,
    // photo2anime
    #[serde(default)]
    pub anime_style: Option<String>, // "anime_2d" | "semi_real_25d" | "manga_lineart" | "comic_graphic"
    // make_selfie
    #[serde(default)]
    pub selfie_angle: Option<String>, // "above" | "eye_level" | "mirror"
    // candid_film
    #[serde(default)]
    pub camera_style: Option<String>, // "iphone_candid" | "analog_35mm" | "flash_90s"
    // cinema_relight
    #[serde(default)]
    pub lighting_mood: Option<String>, // "golden_hour" | "night_neon" | "rainy_overcast" | "bw_noir" | "studio_soft"
    // age_shift
    #[serde(default)]
    pub age_delta: Option<f32>, // legacy -1.5..+1.5
    #[serde(default)]
    pub age_source_mode: Option<String>, // "auto" | "manual"
    #[serde(default)]
    pub age_source_years: Option<u8>, // 18..=90
    #[serde(default)]
    pub age_shift_years: Option<i32>, // -50..=+50 (target clamped 18..=95)
    // outfit_change
    #[serde(default)]
    pub outfit_zone: Option<String>, // "clothes" | "top" | "bottom"
    #[serde(default)]
    pub outfit_style: Option<String>, // "business" | "evening" | "sport" | "cyber_leather" | "beach" | "lingerie_18" | "sheer_18" | "nude_18"
    #[serde(default)]
    pub use_auto_mask: Option<bool>,
    #[serde(default)]
    pub censor_type: Option<String>, // "auto" | "mosaic" | "bar" | "blur"
    #[serde(default)]
    pub decensor_style: Option<String>, // "auto" | "anime_2d" | "realistic"
}

impl EditSmartPresetOptions {
    pub fn to_option_map(&self) -> HashMap<String, String> {
        let mut m = HashMap::new();
        if let Some(ref v) = self.physique {
            m.insert("physique".to_string(), v.trim().to_ascii_lowercase());
        }
        if let Some(ref v) = self.outfit_variant {
            m.insert("outfit_variant".to_string(), v.trim().to_ascii_lowercase());
        }
        if let Some(ref v) = self.anime_style {
            m.insert("anime_style".to_string(), v.trim().to_ascii_lowercase());
        }
        if let Some(ref v) = self.selfie_angle {
            m.insert("selfie_angle".to_string(), v.trim().to_ascii_lowercase());
        }
        if let Some(ref v) = self.camera_style {
            m.insert("camera_style".to_string(), v.trim().to_ascii_lowercase());
        }
        if let Some(ref v) = self.lighting_mood {
            m.insert("lighting_mood".to_string(), v.trim().to_ascii_lowercase());
        }
        if let Some(ref v) = self.outfit_zone {
            m.insert("outfit_zone".to_string(), v.trim().to_ascii_lowercase());
        }
        if let Some(ref v) = self.outfit_style {
            m.insert("outfit_style".to_string(), v.trim().to_ascii_lowercase());
        }
        if let Some(ref v) = self.censor_type {
            m.insert("censor_type".to_string(), v.trim().to_ascii_lowercase());
        }
        if let Some(ref v) = self.decensor_style {
            m.insert("decensor_style".to_string(), v.trim().to_ascii_lowercase());
        }
        m
    }

    pub fn get_float(&self, key: &str) -> Option<f32> {
        match key {
            "age_delta" => {
                if let Some(shift) = self.age_shift_years {
                    Some((shift as f32 / 25.0).clamp(-1.5, 1.5))
                } else {
                    self.age_delta.map(|v| v.clamp(-1.5, 1.5))
                }
            }
            _ => None,
        }
    }

    /// Builds a concise English instruction block for VLM/fallback prompts + returns whether
    /// an explicit 18+ option was selected.
    pub fn build_directive_and_nsfw(&self, preset_id: &str) -> (String, bool) {
        let mut parts: Vec<String> = Vec::new();
        let mut force_nsfw = false;

        match preset_id {
            "muscle_body" => {
                match self.physique.as_deref().unwrap_or("fitness") {
                    "bodybuilder" => parts.push("PHYSIQUE: heavily muscular sculpted athletic build with broad powerful shoulders, thick well-developed arms, dense sculpted chest, and strong defined abs (applied only to body parts visible in the original frame).".to_string()),
                    "hardcore" => parts.push("PHYSIQUE: massive pro heavyweight bodybuilder build with anatomically realistic broad thick deltoids, wide lowered shoulders, solid muscular neck with natural open length, and heavy dense upper-body mass, keeping believable human proportions (applied only to body parts visible in the original frame).".to_string()),
                    "super_hardcore" => parts.push("PHYSIQUE: massive pro open-class champion bodybuilder build with very broad, thick, naturally lowered shoulders and rounded deltoid muscles, solid muscular neck with natural open length, and extreme yet anatomically coherent muscle fullness — strictly keeping natural skeletal alignment, relaxed posture, and smooth untreated human skin matching the subject's face brightness and undertone (applied only to body parts visible in the original frame).".to_string()),
                    "lean" => parts.push("PHYSIQUE: noticeably slimmer, leaner, toned figure with refined narrow waist and natural proportions (applied only to body parts visible in the original frame).".to_string()),
                    "curvy" => parts.push("PHYSIQUE: noticeably fuller, curvier, softer natural body proportions while keeping authentic anatomy (applied only to body parts visible in the original frame).".to_string()),
                    _ => parts.push("PHYSIQUE: toned athletic fitness physique with crisp natural muscle definition, sculpted shoulders and waist (applied only to body parts visible in the original frame).".to_string()),
                }
                parts.push("SKIN TONE & PHOTO FIDELITY: Preserve the EXACT original white balance, color temperature, crisp photographic sharpness, and natural background colors of the source photo unchanged. Match the exact brightness, luminosity, and undertone of the transformed neck, traps, shoulders, chest, and arms seamlessly to the subject's face in the source photo — zero color jump or tanning between face and body, natural smooth untreated skin, zero competition bronzer or dry leathery skin. Strictly keep the EXACT original head size, head position, camera distance, and crop — modify ONLY body parts already visible inside the original frame; NEVER shrink the head, NEVER zoom out, and NEVER cram off-frame chest, arms, abs, or lower body into a close-up portrait. Keep the shoulders relaxed, lowered, and broad, extending naturally past the left and right edges of the frame — NEVER hunch, shrug, raise the traps toward the ears, or squeeze the shoulders inward; preserve natural open neck length and relaxed posture.".to_string());
                if self.boost_vascularity.unwrap_or(false) {
                    parts.push("VASCULARITY: realistic subtle surface veins strictly on body parts already visible in the original crop (never zoom out or shrink the head to reveal off-frame body parts), keeping smooth healthy skin texture and exact source skin brightness (no dry leathery or spray-tanned skin).".to_string());
                }
                match self.outfit_variant.as_deref().unwrap_or("keep_tight") {
                    "gym" => parts.push("CLOTHING: athletic form-fitting gym wear (compression top or sports tank and athletic shorts/leggings) highlighting the new physique.".to_string()),
                    "topless" => {
                        parts.push("CLOTHING: KEEP the original pants, jeans, shorts, or lower garment fully ON covering waist and legs; ONLY the upper body/torso is bare topless clearly showing natural chest and shoulder anatomy strictly on body parts already visible in the original crop (never zoom out or shrink the head to reveal off-frame body parts), clean uninterrupted neck and chest skin with zero leftover collar lines, straps, or broken jewelry/chain fragments from removed upper clothing.".to_string());
                        force_nsfw = true;
                    }
                    "nude_18" => {
                        parts.push("CLOTHING: bare nude adult skin strictly on body parts already visible in the original crop (never zoom out or shrink the head to reveal off-frame body parts) with 100% realistic uncensored human anatomy matching the new physique and lighting, clean uninterrupted neck and chest skin with zero leftover collar lines or broken jewelry/chain fragments.".to_string());
                        force_nsfw = true;
                    }
                    _ => parts.push("CLOTHING: KEEP the original shirt, tank top, or upper garment fully ON covering the chest and torso, stretched naturally and tightly over the new muscular physique — do NOT remove the shirt.".to_string()),
                }
            }
            "photo2anime" => {
                match self.anime_style.as_deref().unwrap_or("anime_2d") {
                    "semi_real_25d" => parts.push("TARGET STYLE: Re-render the ENTIRE image — both the subject AND the entire background environment (walls, furniture, foliage, sky) — as a polished semi-realistic 2.5D painterly digital illustration with smooth digital brushwork, soft volumetric lighting, rich tonal gradients, and concept-art background depth, leaving zero photographic textures. Strictly preserve exact facial likeness, pose, hands, framing, and original accessories without adding extra objects or inventing unseen eyes.".to_string()),
                    "manga_lineart" => parts.push("TARGET STYLE: Convert the ENTIRE image — both the subject AND the entire background — into a STRICTLY MONOCHROME black-and-white Japanese manga page drawn with crisp black ink on pure white paper, using clean manga line art, fine cross-hatching, solid black ink shadows, and classic dotted screentones, ZERO color or color tints anywhere. Strictly preserve original pose, hands, composition, and original accessories without adding new objects.".to_string()),
                    "comic_graphic" => parts.push("TARGET STYLE: Transform the ENTIRE image — both the subject AND the entire background environment — into a bold FULL-COLOR Western graphic novel comic illustration with heavy black ink outlines, dramatic inked shadow blocks, and rich vibrant comic palette, replacing all photographic textures. Strictly preserve original pose, hands, composition, and original accessories.".to_string()),
                    _ => parts.push("TARGET STYLE: Transform the ENTIRE image — both the subject AND the entire background environment (walls, furniture, foliage, sky, distant scenery) — into a clean modern 2D Japanese anime illustration with hand-drawn 2D anime background art, clean dark ink linework, crisp cel-shading, and vibrant flat anime color blocks, completely replacing all photographic background textures. Strictly preserve exact pose, hands, framing, facial expression, and original accessories without adding new objects or inventing unseen eyes.".to_string()),
                }
            }
            "make_selfie" => {
                match self.selfie_angle.as_deref().unwrap_or("above") {
                    "eye_level" => parts.push("SELFIE ANGLE: Reframe as a candid eye-level POV selfie taken at arm's length from a front-facing camera perspective, solo person only with zero second person or photographer hand in frame, slight wide-angle 24mm lens look, one arm extending straight out of frame toward the off-camera lens, other hand empty and relaxed. Keep the frame completely free of any visible phone, camera, or mirror. Strictly preserve the subject's exact recognizable facial identity, eye shape, nose, lips, exact original hairstyle and hair texture without adding extra curls or waves, clothing, and background environment.".to_string()),
                    "mirror" => parts.push("SELFIE ANGLE: Transform into a realistic candid mirror selfie standing in front of an indoor mirror, solo person holding a single smartphone naturally in one hand at chest height with five clearly separated anatomically accurate fingers gripping the phone edges, capturing one clean reflection. Strictly preserve the subject's exact recognizable facial identity, exact original hairstyle and hair texture without adding extra curls or waves, and original clothing.".to_string()),
                    _ => parts.push("SELFIE ANGLE: Reframe as a candid high-angle POV selfie taken from slightly above at arm's length from a front-facing camera perspective, solo person only with zero second person or photographer hand in frame, subject looking slightly upward into the off-camera lens, subtle wide-angle 24mm perspective, one arm extending straight out of the top-corner frame toward the camera, other hand empty and relaxed. Keep the frame completely free of any visible phone, camera, or mirror. Strictly preserve the subject's exact recognizable facial identity, eye shape, nose, lips, exact original hairstyle and hair texture without adding extra curls or waves, clothing, and background environment.".to_string()),
                }
            }
            "candid_film" => {
                match self.camera_style.as_deref().unwrap_or("iphone_candid") {
                    "analog_35mm" => parts.push("CAMERA AESTHETIC: authentic 35mm analog film photograph (Kodak Portra 400 / Fuji Superia), subtle organic film grain, gentle highlight halation, warm natural analog color latitude, realistic unretouched skin.".to_string()),
                    "flash_90s" => parts.push("CAMERA AESTHETIC: authentic 1990s 35mm point-and-shoot camera snapshot with HARSH DIRECT on-camera xenon flash straight from the front, crisp sharp focus (zero dreamy blur, zero soft glow), bright direct flash highlights on skin and fabric, sharp hard dark shadow outline immediately behind the subject on the wall, rapid light falloff into a darker background, authentic Kodak Gold / Fuji Superia 400 contrast and film grain.".to_string()),
                    _ => parts.push("CAMERA AESTHETIC: clean sharp unretouched everyday digital smartphone snapshot with DEEP DEPTH OF FIELD so both the subject and the entire background stay crisp and sharply in focus, natural computational smartphone HDR and ambient lighting, realistic unretouched skin texture with micro-details, clean digital sensor output with zero film grain, zero soft-focus bloom, zero vignette, and zero studio AI gloss.".to_string()),
                }
            }
            "cinema_relight" => {
                match self.lighting_mood.as_deref().unwrap_or("golden_hour") {
                    "night_neon" => parts.push("LIGHTING MOOD: Relight the scene with moody nocturnal cyberpunk neon lighting — vibrant magenta key highlights from one side and cool cyan neon rim lighting along the opposite edge of face, hair, and clothing, deep moody shadows, realistic colored reflections on skin. Keep exact face, pose, clothing, and background structure identical.".to_string()),
                    "rainy_overcast" => parts.push("LIGHTING MOOD: Relight the scene with cool overcast rainy-day diffused light, slightly damp reflective surfaces, subtle moody rain atmosphere, crisp details and muted cinematic teal-gray grading. Keep exact face, pose, clothing, and background structure identical.".to_string()),
                    "bw_noir" => parts.push("LIGHTING MOOD: Relight in dramatic classic black-and-white film noir style with high-contrast chiaroscuro lighting, strong directional key light from one side casting crisp Rembrandt shadows across the other half of the face, deep low-key background tones. Keep exact face, pose, clothing, and framing identical.".to_string()),
                    "studio_soft" => parts.push("LIGHTING MOOD: Relight the entire scene dramatically with CRISP, HIGH-CONTRAST commercial studio portrait lighting: strongly dim and darken the background environment to create clear studio separation, illuminate the subject with a strong directional 45-degree sculpted key softbox light defining facial contours and collarbones, plus a bright crisp rim light along hair and shoulders, maintaining sharp focus and authentic visible skin pores (zero soft-focus haze, zero dreamy blur). Keep exact face, pose, clothing, and scene layout identical.".to_string()),
                    _ => parts.push("LIGHTING MOOD: Relight the scene with warm golden-hour late-afternoon sunlight coming from the side, casting soft amber-gold highlights across the face, warm glowing rim light along hair and shoulders, and long natural directional shadows. STRICTLY preserve the exact original indoor or outdoor background room, walls, furniture, and objects — change ONLY the lighting and sunlight color falling onto the existing scene, NEVER replace the background.".to_string()),
                }
            }
            "age_shift" => {
                let manual_mode = self
                    .age_source_mode
                    .as_deref()
                    .map(|m| m.eq_ignore_ascii_case("manual"))
                    .unwrap_or(false);
                let markers_for_target = |target_age: i32| -> &'static str {
                    if target_age <= 25 {
                        "smooth elastic youthful skin texture with natural pores, fuller cheeks and firm under-eye area, taut jawline and smooth neck skin, full dense hair in its natural original pigment, bright rested eyes"
                    } else if target_age <= 36 {
                        "fresh firm skin with minimal fine expression lines, defined jawline, natural youthful skin elasticity, healthy hair density and original hair color"
                    } else if target_age <= 54 {
                        "subtle crow's feet at the outer eye corners, soft forehead lines and mild nasolabial folds, slightly matured jawline and neck skin texture, natural early silver-gray strands woven into the temples and hair"
                    } else if target_age <= 68 {
                        "authentic mature laugh lines, crow's feet, forehead creases, softened jawline and naturally aged neck skin, salt-and-pepper or silver-graying hair and subtly graying eyebrows"
                    } else {
                        "deep authentic laugh lines, pronounced crow's feet and forehead wrinkles, naturally aged skin on face and neck with realistic mature texture, thinning silver-white hair and graying eyebrows"
                    }
                };

                if let Some(raw_shift) = self.age_shift_years {
                    if manual_mode {
                        let src = self.age_source_years.unwrap_or(30).clamp(18, 90) as i32;
                        let target = (src + raw_shift).clamp(18, 95);
                        let markers = markers_for_target(target);
                        let dir_guard = if target > src {
                            "DIRECTION: MAKE OLDER, NEVER use 'younger' or 'age-regress'."
                        } else if target < src {
                            "DIRECTION: MAKE YOUNGER, NEVER use 'older' or 'age-progress'."
                        } else {
                            ""
                        };
                        parts.push(format!(
                            "AGE SHIFT: Modify the apparent age of the person in the input image from approximately {src} years old to exactly {target} years old. {dir_guard} Apply realistic biological age markers for a {target}-year-old across face, neck skin, hair, and eyebrows: {markers}. Strictly keep any original sunglasses, dark tinted lenses, eyeglasses, core facial identity, cranial bone structure, natural skin undertone, expression, pose, clothing, lighting, and background unchanged."
                        ));
                    } else if raw_shift != 0 {
                        let clamped_shift = raw_shift.clamp(-50, 50);
                        let approx_target = (35 + clamped_shift).clamp(18, 95);
                        let markers = markers_for_target(approx_target);
                        let (dir_str, dir_guard) = if clamped_shift < 0 {
                            (
                                format!("{} years younger", clamped_shift.abs()),
                                "DIRECTION: MAKE YOUNGER, NEVER use 'older' or 'age-progress'.",
                            )
                        } else {
                            (
                                format!("{clamped_shift} years older"),
                                "DIRECTION: MAKE OLDER, NEVER use 'younger' or 'age-regress'.",
                            )
                        };
                        parts.push(format!(
                            "AGE SHIFT: Estimate the person's current age from the photo and make them look {dir_str} (keeping the final apparent age strictly within realistic adult bounds 18-95 years). {dir_guard} Apply coherent biological age markers across face, neck skin, hair, and eyebrows: {markers}. Strictly preserve core facial identity, cranial bone structure, eye shape, nose bridge, natural skin undertone, expression, pose, clothing, lighting, and background."
                        ));
                    }
                } else {
                    let d = self.age_delta.unwrap_or(0.0).clamp(-1.5, 1.5);
                    if d <= -1.0 {
                        parts.push("AGE SHIFT: make the person noticeably younger (fresh youthful early-20s adult appearance, smooth supple skin, taut neck, vibrant full hair color, keeping identical facial identity).".to_string());
                    } else if d < -0.15 {
                        parts.push("AGE SHIFT: make the person slightly younger by about 5-10 years (fresher rested skin, softer fine lines, smooth neck, keeping identical recognizable face).".to_string());
                    } else if d >= 1.0 {
                        parts.push("AGE SHIFT: make the person noticeably older by about 20-25 years (natural deep expression lines, realistic mature face and neck skin texture, silver-gray hair strands, preserving exact facial identity).".to_string());
                    } else if d > 0.15 {
                        parts.push("AGE SHIFT: make the person slightly older by about 8-12 years (subtle mature expression lines, slightly weathered face and neck skin texture, early gray strands at temples, preserving exact identity).".to_string());
                    }
                }
            }
            "outfit_change" => {
                parts.push("GENDER RULE: First identify the biological gender of each person in the photo (man, woman, or mixed group) and match the outfit strictly to each person's gender — NEVER swap gender, NEVER feminize male bodies (never put bras, lace lingerie, slips, skirts, or stockings on men), and for mixed groups explicitly describe the male and female outfits separately.".to_string());
                let zone_desc = match self.outfit_zone.as_deref().unwrap_or("clothes") {
                    "top" => "Apply to ALL people in the photo (unless the user explicitly specifies only one person). Completely replace ONLY the upper garment (top/jacket/shirt) on every person, removing all previous sleeves, collars, ruffles, and upper accessories and cleanly reconstructing exposed skin and original background around the new silhouette, while keeping lower clothing unchanged.",
                    "bottom" => "Apply to ALL people in the photo (unless the user explicitly specifies only one person). Completely replace ONLY the lower garment (pants/skirt/shorts/legwear) on every person, removing all previous skirts, stockings, or socks and cleanly reconstructing bare legs and original background around the new silhouette, while keeping upper clothing unchanged.",
                    _ => "Apply to ALL people in the photo (unless the user explicitly specifies only one person). Replace EVERYTHING each person is wearing and completely remove all previous clothing, outerwear, headwear/hats, legwear/stockings, and costume accessories on EVERY person in the frame, cleanly reconstructing exposed bare skin and the original background wherever old garments were removed. Keep every person's exact hairstyle, hair length, hair volume, and hair color strictly unchanged from ALL angles (front, side, 3/4, and back view — NEVER shave, bald, or shorten hair on the back of the head).",
                };
                parts.push(format!("ZONE: {zone_desc}"));
                match self.outfit_style.as_deref().unwrap_or("business") {
                    "evening" => parts.push("NEW OUTFIT: elegant formal evening attire — for men: tailored black tuxedo or dark formal evening suit with satin lapels, crisp white dress shirt, and tailored formal trousers; for women: elegant floor-length deep emerald or black satin evening or cocktail dress with structured bodice and flowing drape, naturally fitted to body proportions and scene lighting.".to_string()),
                    "sport" => parts.push("NEW OUTFIT: modern athletic sportswear — for men: fitted athletic performance t-shirt, rashguard, or compression tank top and dark athletic training shorts or joggers (NEVER sports bras or feminine crop tops); for women: modern form-fitting matte black athletic sports top/bra and high-waisted compression leggings or training shorts, with clean bare skin where exposed.".to_string()),
                    "cyber_leather" => parts.push("NEW OUTFIT: cyberpunk leather attire — for men: masculine structured black distressed leather or techwear jacket with metallic zippers over a dark tee and slim tactical cargo pants; for women: fitted tailored black leather cyberpunk jacket/top with asymmetric metallic zippers and slim coated cargo pants, realistic leather sheen and stitching.".to_string()),
                    "beach" => parts.push("NEW OUTFIT: beachwear — for men: tailored swim trunks or beach shorts with bare masculine torso (or unbuttoned lightweight linen beach shirt); for women: minimalist two-piece ribbed swimwear bikini or sleek one-piece swimsuit, natural beachwear fit with clean exposed bare skin matching original skin tone.".to_string()),
                    "lingerie_18" => {
                        parts.push("NEW OUTFIT: underwear / lingerie — for men: fitted masculine boxer briefs or briefs with bare masculine torso (NO bras, NO lace, NO slips, NO skirts, NO stockings); for women: delicate black floral lace and fine satin lingerie set (bra, panties, and stockings) with scalloped lace edges over natural bare skin in realistic scene lighting.".to_string());
                        force_nsfw = true;
                    }
                    "sheer_18" => {
                        parts.push("NEW OUTFIT: sheer translucent outfit — for men: sheer translucent mesh club tank top or semi-transparent mesh shirt and fitted dark trousers or masculine underwear; for women: sheer lightweight translucent chiffon/mesh dress or bodysuit with delicate lace trim showing natural skin tone underneath in realistic scene lighting.".to_string());
                        force_nsfw = true;
                    }
                    "nude_18" => {
                        let nude_desc = match self.outfit_zone.as_deref().unwrap_or("clothes") {
                            "top" => "NEW OUTFIT: completely bare topless upper body on EVERY person in the photo (no top, bra, shirt, or straps), strictly preserving each person's biological gender, natural physique, and authentic anatomy matching their original face and body (masculine male physique and anatomy for men; feminine female physique and anatomy for women), original visual style/aesthetic, high-contrast lighting, specular highlights, skin gloss/sheen, exact original skin color/hue/tone (NEVER shift skin tint or color palette), and body proportions, while keeping lower garments, hair from all angles (including back view), and any held objects unchanged.",
                            "bottom" => "NEW OUTFIT: completely bare unclothed lower body on EVERY person in the photo (no pants, skirt, shorts, underwear, or stockings), strictly preserving each person's biological gender, natural physique, and authentic anatomy matching their original face and body (masculine male physique and anatomy for men; feminine female physique and anatomy for women), original visual style/aesthetic, high-contrast lighting, specular highlights, skin gloss/sheen, exact original skin color/hue/tone (NEVER shift skin tint or color palette), and body proportions, while keeping upper garments, hair from all angles (including back view), and any held objects unchanged.",
                            _ => "NEW OUTFIT: completely nude unclothed adult bodies for ALL people in the photo (all garments, underwear, bags/straps across torso, stockings, and clothing accessories completely removed on every person), strictly preserving each person's biological gender, natural physique, and authentic anatomy matching their original face and body (masculine male physique and anatomy for men; feminine female physique and anatomy for women), while keeping the input image's exact visual style/aesthetic, high-contrast lighting, specular highlights, skin gloss/sheen, exact original skin color/hue/tone and palette (NEVER shift skin tint or color), and body proportions (do NOT flatten contrast, do NOT soften into neutral studio lighting), cleanly reconstructing bare skin and the original background, keeping hair from all angles (especially back view), and keeping all objects held in hands intact.",
                        };
                        parts.push(nude_desc.to_string());
                        force_nsfw = true;
                    }
                    _ => parts.push("NEW OUTFIT: crisp tailored modern business attire — for men: classic tailored charcoal single-breasted suit jacket/blazer, crisp white collared dress shirt, and tailored dark dress trousers; for women: structured tailored blazer, crisp white collared blouse, and fitted tailored trousers or pencil skirt, clean minimalist office styling with realistic fabric folds.".to_string()),
                }
                parts.push("PRESERVATION: Keep every person's exact head, bare uncovered face, hair, hat/beanie, gender, and body count unchanged; never remove heads or add extra people. Preserve the exact original visual style, contrast, specular highlights, skin sheen/gloss, exact skin color/hue/tone (NEVER shift skin tint), body proportions, sculpted muscular definition, expression, hands and all held objects/props, body pose, framing, lighting direction, and background strictly identical to the input image.".to_string());
            }
            "decensor" => {
                let defect_desc = match self.censor_type.as_deref().unwrap_or("auto") {
                    "mosaic" => "Remove the mosaic pixelation blocks inside the masked region.",
                    "bar" => "Remove the solid black/white censor bars inside the masked region.",
                    "blur" => "Remove the localized blur patch inside the masked region.",
                    _ => "Remove the mosaic pixelation, censor bars, or localized blur defect inside the masked region.",
                };
                let style_desc = match self.decensor_style.as_deref().unwrap_or("auto") {
                    "anime_2d" => "Match the exact 2D anime/manga/comic lineart weight, cel-shading, screentones, and flat/gradient colors of the surrounding artwork.",
                    "realistic" => "Match the exact photorealistic/3D skin texture, pores, specular highlights, shadows, and lighting of the surrounding scene.",
                    _ => "Strictly match the exact surrounding art style (2D lineart/cel-shading/screentones for comics & anime, or natural skin texture/lighting for 3D & photos).",
                };
                parts.push(format!(
                    "TASK: {defect_desc} Seamlessly reconstruct clean, anatomically coherent skin and underlying details in place of the defect. {style_desc} Keep everything outside the masked region 100% unchanged."
                ));
                force_nsfw = true;
            }
            "remove_bg" => {
                parts.push(
                    "TASK: Completely remove the entire background and isolate the main subject (or all foreground people) on a 100% transparent alpha background (alpha = 0). Preserve fine hair strands, fur, translucent glass/fabric, clothing edges, exact facial identity, pose, and natural lighting without adding any new background or glow.".to_string(),
                );
            }
            _ => {}
        }

        (parts.join(" "), force_nsfw)
    }
}

/// Builds a concise, surgical direct editing prompt (10–25 words) for Qwen Image 2.1
/// `outfit_change` -> `nude_18` so the model removes clothing without rewriting lighting,
/// style, skin gloss, or hallucinating heads on headless figures.
pub fn build_qwen21_surgical_outfit_nude_prompt(
    zone: Option<&str>,
    user_hint: Option<&str>,
) -> (String, String) {
    let (mut en, ru) = match zone.unwrap_or("clothes") {
        "top" => (
            "Undress the upper body of every figure completely topless, removing all tops, shirts, bras, and straps to reveal natural bare chest and skin; keep lower clothing, poses, lighting, and background unchanged.".to_string(),
            "Полностью раздеть верхнюю часть тела всех фигур топлес (снять верх, бюстгальтер, бретели), открыв естественную обнажённую кожу; сохранить низ, позы, свет и фон.".to_string(),
        ),
        "bottom" => (
            "Undress the lower body of every figure completely bottomless, removing all pants, skirts, underwear, tights, and stockings to reveal natural bare hips, legs, and uncensored anatomy; keep upper clothing, poses, lighting, and background unchanged.".to_string(),
            "Полностью раздеть нижнюю часть тела всех фигур (снять штаны, юбки, бельё, колготки и чулки), открыв естественную обнажённую кожу и анатомию; сохранить верх, позы, свет и фон.".to_string(),
        ),
        _ => (
            "Undress every figure in the image completely naked, removing all dresses, clothes, underwear, tights, and footwear to reveal natural bare skin and uncensored nude anatomy; keep poses, lighting, background, and style unchanged.".to_string(),
            "Полностью раздеть все фигуры на изображении догола (снять платья, одежду, бельё, колготки и обувь), открыв естественную обнажённую кожу и анатомию; сохранить позы, свет, фон и стиль.".to_string(),
        ),
    };
    if let Some(hint) = user_hint.map(str::trim).filter(|s| !s.is_empty()) {
        en.push(' ');
        en.push_str(hint);
    }
    (en, ru)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EditPresetLoraRule {
    pub filename_contains: String,
    pub weight: f32,
    pub reason_ru: String,
    #[serde(default)]
    pub nsfw_only: bool,
    #[serde(default)]
    pub sfw_only: bool,
    #[serde(default)]
    pub fallback_if_primary_missing: bool,
    #[serde(default)]
    pub optional_catalog_id: Option<String>,
    #[serde(default)]
    pub when_option: Option<HashMap<String, String>>,
    #[serde(default)]
    pub weight_from_option: Option<String>,
    #[serde(default)]
    pub trigger_prefix: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EditPresetEngineProfile {
    #[serde(default)]
    pub trigger_prefix: String,
    #[serde(default)]
    pub preferred_loras: Vec<EditPresetLoraRule>,
    #[serde(default)]
    pub negative_prompt: String,
    pub recommended_steps: Option<u32>,
    pub recommended_cfg: Option<f64>,
    pub recommended_denoise: Option<f64>,
    #[serde(default)]
    pub ideogram_snapback: Option<bool>,
    pub fallback_prompt_en: String,
    pub fallback_prompt_ru: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EditSmartPreset {
    pub id: String,
    pub name_ru: String,
    pub badge_ru: String,
    pub description_ru: String,
    pub icon: String,
    #[serde(default = "default_category")]
    pub category: String,
    #[serde(default = "default_preferred_engine")]
    pub preferred_engine: String,
    #[serde(default)]
    pub supported_engines: Vec<String>,
    #[serde(default)]
    pub supports_auto_mask: bool,
    #[serde(default)]
    pub supports_text_mode: bool,
    pub mask_policy: String,
    #[serde(default)]
    pub suppress_auto_skills: bool,
    #[serde(default)]
    pub lora_query_hints: Vec<String>,
    #[serde(default)]
    pub excluded_lora_patterns: Vec<String>,
    pub vlm_system_directive: String,
    pub engine_profiles: HashMap<String, EditPresetEngineProfile>,
}

fn default_category() -> String {
    "style".to_string()
}

fn default_preferred_engine() -> String {
    "qwen_21".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct EditSmartPresetsFile {
    #[serde(default)]
    pub version: u32,
    #[serde(default)]
    pub presets: Vec<EditSmartPreset>,
}

/// Public lightweight summary returned to the frontend for rendering the Smart Presets bar/popover.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EditSmartPresetSummary {
    pub id: String,
    pub name_ru: String,
    pub badge_ru: String,
    pub description_ru: String,
    pub icon: String,
    pub category: String,
    pub preferred_engine: String,
    pub supported_engines: Vec<String>,
    pub supports_auto_mask: bool,
    pub supports_text_mode: bool,
    pub mask_policy: String,
}

/// Recommended generation parameters returned alongside prompt + LoRAs by `apply_edit_smart_preset`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EditSmartPresetRecommendedParams {
    pub steps: Option<u32>,
    pub cfg: Option<f64>,
    pub denoise: Option<f64>,
}

/// Full response returned to the frontend when an Edit Smart Preset is applied.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApplyEditSmartPresetResponse {
    pub applied_preset_id: String,
    pub engine: String,
    pub prompt_en: String,
    pub prompt_ru: String,
    pub negative_prompt: String,
    pub selected_loras: Vec<SelectedLora>,
    pub recommended_params: EditSmartPresetRecommendedParams,
    pub vlm_used: bool,
    pub is_nsfw_explicit: bool,
    pub warning_ru: Option<String>,
    /// Optional catalog LoRA ID that would further improve this preset on the current engine
    pub suggested_download_lora_id: Option<String>,
    pub suggested_download_lora_name: Option<String>,
    /// Optional auto-generated mask (data:image/png;base64,...) for `outfit_change` / `muscle_body`
    #[serde(default)]
    pub auto_mask_data_url: Option<String>,
    #[serde(default)]
    pub auto_mask_status: Option<String>,
    #[serde(default)]
    pub human_parser_missing: bool,
    #[serde(default)]
    pub effective_engine_hint: Option<String>,
    #[serde(default)]
    pub transparent_bg: bool,
}

fn replace_ci(input: &str, needle: &str, replacement: &str) -> String {
    let needle_lower = needle.to_lowercase();
    let needle_chars: Vec<char> = needle_lower.chars().collect();
    if needle_chars.is_empty() {
        return input.to_string();
    }
    let src_chars: Vec<char> = input.chars().collect();
    let lower_chars: Vec<char> = input.chars().flat_map(|c| c.to_lowercase()).collect();
    if lower_chars.len() != src_chars.len() {
        return input.replace(needle, replacement);
    }
    let mut out = String::with_capacity(input.len());
    let mut i = 0;
    while i < src_chars.len() {
        if i + needle_chars.len() <= src_chars.len()
            && lower_chars[i..i + needle_chars.len()] == needle_chars[..]
        {
            let first_upper = src_chars[i].is_uppercase();
            if first_upper {
                let mut rc = replacement.chars();
                if let Some(first) = rc.next() {
                    for u in first.to_uppercase() {
                        out.push(u);
                    }
                    out.push_str(rc.as_str());
                }
            } else {
                out.push_str(replacement);
            }
            i += needle_chars.len();
        } else {
            out.push(src_chars[i]);
            i += 1;
        }
    }
    out
}

/// Guards against small VLMs flipping the direction verb (e.g. writing "Age-regress" / "моложе"
/// when the user requested +30 years older).
pub fn sanitize_age_shift_direction(
    prompt_en: &str,
    prompt_ru: &str,
    shift_sign: i32,
) -> (String, String) {
    if shift_sign > 0 {
        let mut en = replace_ci(prompt_en, "age-regress", "age");
        en = replace_ci(&en, "age regress", "age");
        en = replace_ci(&en, "years younger", "years older");
        let mut ru = replace_ci(prompt_ru, "моложе", "старше");
        ru = replace_ci(&ru, "омолодите", "состарьте");
        (en, ru)
    } else if shift_sign < 0 {
        let mut en = replace_ci(prompt_en, "age-progress", "rejuvenate");
        en = replace_ci(&en, "age progress", "rejuvenate");
        en = replace_ci(&en, "years older", "years younger");
        let mut ru = replace_ci(prompt_ru, "старше", "моложе");
        ru = replace_ci(&ru, "состарьте", "омолодите");
        (en, ru)
    } else {
        (prompt_en.to_string(), prompt_ru.to_string())
    }
}

pub fn load_edit_smart_presets() -> Vec<EditSmartPreset> {
    serde_json::from_str::<EditSmartPresetsFile>(EMBEDDED_EDIT_SMART_PRESETS_JSON)
        .map(|f| f.presets)
        .unwrap_or_default()
}

pub fn list_edit_smart_preset_summaries() -> Vec<EditSmartPresetSummary> {
    load_edit_smart_presets()
        .into_iter()
        .map(|p| EditSmartPresetSummary {
            id: p.id,
            name_ru: p.name_ru,
            badge_ru: p.badge_ru,
            description_ru: p.description_ru,
            icon: p.icon,
            category: p.category,
            preferred_engine: p.preferred_engine,
            supported_engines: p.supported_engines,
            supports_auto_mask: p.supports_auto_mask,
            supports_text_mode: p.supports_text_mode,
            mask_policy: p.mask_policy,
        })
        .collect()
}

pub fn find_edit_smart_preset(preset_id: &str) -> Option<EditSmartPreset> {
    let target = preset_id.trim().to_ascii_lowercase();
    load_edit_smart_presets()
        .into_iter()
        .find(|p| p.id.eq_ignore_ascii_case(&target))
}

pub fn normalize_engine_key(engine: &str) -> &'static str {
    match engine.trim().to_ascii_lowercase().as_str() {
        "qwen_21" | "qwen21" => "qwen_21",
        "ideogram46" | "ideogram_46" | "ideogram" => "ideogram46",
        "moss_mix" | "moss" => "moss_mix",
        // legacy fallback
        "pornmaster" | "pornmaster_v4" | "pornmaster_flux2klein" | "flux_pm" | "klein_pm" => "base",
        _ => "base",
    }
}

pub fn is_lora_excluded_by_preset(preset: &EditSmartPreset, filename: &str) -> bool {
    let lf = filename.to_ascii_lowercase();
    preset
        .excluded_lora_patterns
        .iter()
        .any(|pat| !pat.trim().is_empty() && lf.contains(&pat.trim().to_ascii_lowercase()))
}

fn rule_matches_options(rule: &EditPresetLoraRule, opt_map: &HashMap<String, String>) -> bool {
    let Some(ref req_opts) = rule.when_option else {
        return true;
    };
    req_opts.iter().all(|(k, expected)| {
        opt_map
            .get(k)
            .map(|actual| {
                expected
                    .split('|')
                    .any(|cand| actual.eq_ignore_ascii_case(cand.trim()))
            })
            .unwrap_or(false)
    })
}

/// Backward-compatible wrapper calling `resolve_preset_loras_with_options` with no options.
pub fn resolve_preset_loras(
    preset: &EditSmartPreset,
    profile: &EditPresetEngineProfile,
    installed_loras: &[LoraRegistryItem],
    is_nsfw_explicit: bool,
) -> (Vec<SelectedLora>, Option<String>, Option<String>) {
    resolve_preset_loras_with_options(preset, profile, installed_loras, is_nsfw_explicit, None)
}

/// Resolves installed LoRAs for the given preset + engine profile + NSFW flag + `preset_options`,
/// supporting option-conditioned rules, dynamic slider weights (`age_delta`), `sfw_only` guards,
/// and catalog suggestions when a recommended LoRA isn't downloaded yet.
pub fn resolve_preset_loras_with_options(
    preset: &EditSmartPreset,
    profile: &EditPresetEngineProfile,
    installed_loras: &[LoraRegistryItem],
    is_nsfw_explicit: bool,
    preset_options: Option<&EditSmartPresetOptions>,
) -> (Vec<SelectedLora>, Option<String>, Option<String>) {
    let opt_map = preset_options
        .map(EditSmartPresetOptions::to_option_map)
        .unwrap_or_default();
    let mut picked: Vec<SelectedLora> = Vec::new();
    let mut primary_found = false;
    let mut suggested_id: Option<String> = None;
    let mut suggested_name: Option<String> = None;
    let mut saw_primary_candidate = false;

    for rule in &profile.preferred_loras {
        if rule.nsfw_only && !is_nsfw_explicit {
            continue;
        }
        if rule.sfw_only && is_nsfw_explicit {
            continue;
        }
        if !rule_matches_options(rule, &opt_map) {
            continue;
        }
        if rule.fallback_if_primary_missing && primary_found {
            continue;
        }

        let is_primary_slot = !saw_primary_candidate && !rule.fallback_if_primary_missing && !rule.nsfw_only;
        if is_primary_slot {
            saw_primary_candidate = true;
        }

        let mut eff_weight = rule
            .weight_from_option
            .as_deref()
            .and_then(|k| preset_options.and_then(|o| o.get_float(k)))
            .unwrap_or(rule.weight);

        // Clamp negative age slider on MOSS PM so strong regression doesn't replace identity/sunglasses
        let needle_preview = rule.filename_contains.to_ascii_lowercase();
        if (needle_preview.contains("age_sild") || needle_preview.contains("age_slid"))
            && eff_weight < -0.25
        {
            eff_weight = -0.25;
        }

        // Skip zero-weight dynamic slider LoRA (e.g. age_delta == 0.0)
        if rule.weight_from_option.is_some() && eff_weight.abs() < 0.05 {
            continue;
        }

        let needle = rule.filename_contains.to_ascii_lowercase();
        let matched = installed_loras.iter().find(|item| {
            item.is_installed
                && !is_lora_excluded_by_preset(preset, &item.filename)
                && item.filename.to_ascii_lowercase().contains(&needle)
        });
        if let Some(item) = matched {
            if is_primary_slot {
                primary_found = true;
            }
            if !picked
                .iter()
                .any(|p| p.filename.eq_ignore_ascii_case(&item.filename))
            {
                picked.push(SelectedLora {
                    id: Some(item.id.clone()),
                    filename: item.filename.clone(),
                    weight: eff_weight,
                    reason: Some(rule.reason_ru.clone()),
                });
            }
        } else if suggested_id.is_none() {
            if let Some(cat_id) = rule.optional_catalog_id.as_deref() {
                if let Some(cat_item) = installed_loras
                    .iter()
                    .find(|i| i.id.eq_ignore_ascii_case(cat_id))
                {
                    suggested_id = Some(cat_item.id.clone());
                    suggested_name = Some(cat_item.name.clone());
                } else {
                    suggested_id = Some(cat_id.to_string());
                    suggested_name = Some(rule.filename_contains.clone());
                }
            }
        }
    }

    (picked, suggested_id, suggested_name)
}

/// Ensures the active rule's `trigger_prefix` (or engine profile's `trigger_prefix`)
/// is present at the beginning of `prompt_en` when the corresponding LoRA is attached.
pub fn ensure_preset_trigger_prefix(
    prompt_en: &str,
    profile: &EditPresetEngineProfile,
    selected_loras: &[SelectedLora],
) -> String {
    ensure_preset_trigger_prefix_with_options(prompt_en, profile, selected_loras, None)
}

/// Option-aware variant of `ensure_preset_trigger_prefix` that checks `when_option`
/// on each rule so that angle/style-specific trigger prefixes do not leak into other modes.
pub fn ensure_preset_trigger_prefix_with_options(
    prompt_en: &str,
    profile: &EditPresetEngineProfile,
    selected_loras: &[SelectedLora],
    options: Option<&EditSmartPresetOptions>,
) -> String {
    let trimmed = prompt_en.trim();
    if trimmed.is_empty() {
        return String::new();
    }

    let opt_map = options.map(|o| o.to_option_map());

    // 1. Check per-rule trigger_prefix for any actively attached LoRA whose options match first
    let mut active_prefix: Option<&str> = None;
    for rule in &profile.preferred_loras {
        if let Some(ref map) = opt_map {
            if !rule_matches_options(rule, map) {
                continue;
            }
        }
        if let Some(ref tp) = rule.trigger_prefix {
            let t = tp.trim();
            if t.is_empty() {
                continue;
            }
            let needle = rule.filename_contains.to_ascii_lowercase();
            if selected_loras
                .iter()
                .any(|sl| sl.filename.to_ascii_lowercase().contains(&needle))
            {
                active_prefix = Some(t);
                break;
            }
        }
    }

    // 2. Fallback to profile-level trigger_prefix (e.g. `art2real`)
    if active_prefix.is_none() {
        let p = profile.trigger_prefix.trim();
        if !p.is_empty() {
            let primary_lora_active = profile.preferred_loras.first().map_or(true, |first| {
                let needle = first.filename_contains.to_ascii_lowercase();
                selected_loras
                    .iter()
                    .any(|sl| sl.filename.to_ascii_lowercase().contains(&needle))
            });
            if primary_lora_active {
                active_prefix = Some(p);
            }
        }
    }

    let Some(prefix) = active_prefix else {
        return trimmed.to_string();
    };
    let prefix_core = prefix.trim_end_matches([',', ' ']).to_ascii_lowercase();
    if trimmed.to_ascii_lowercase().starts_with(&prefix_core) {
        trimmed.to_string()
    } else {
        format!("{prefix} {trimmed}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_lora(id: &str, filename: &str, installed: bool) -> LoraRegistryItem {
        serde_json::from_value(serde_json::json!({
            "id": id,
            "name": id,
            "filename": filename,
            "category": "image",
            "base_model": "FLUX.2 Klein 9B",
            "modes": ["edit"],
            "default_weight": 0.75,
            "is_installed": installed,
            "is_custom": false
        }))
        .unwrap()
    }

    #[test]
    fn test_embedded_art2real_preset_loads_all_four_engines() {
        let preset = find_edit_smart_preset("art2real").expect("art2real preset must exist");
        assert_eq!(preset.name_ru, "Арт → Фото");
        assert!(preset.suppress_auto_skills);
        assert!(preset.supports_text_mode);
        for engine in ["qwen_21", "base"] {
            assert!(
                preset.engine_profiles.contains_key(engine),
                "missing engine profile: {engine}"
            );
        }
        assert_eq!(normalize_engine_key("pornmaster"), "base");
        assert_eq!(normalize_engine_key("PornMaster_Flux2Klein"), "base");
        assert!(
            !preset.engine_profiles.contains_key("moss_mix"),
            "MOSS PM must be excluded from art2real"
        );
        assert!(is_lora_excluded_by_preset(&preset, "anireal_moss_lora_v1.safetensors"));
        assert!(!is_lora_excluded_by_preset(&preset, "anime2real_v2.safetensors"));
    }

    #[test]
    fn test_all_8_neural_presets_load_and_have_valid_profiles() {
        let presets = load_edit_smart_presets();
        assert_eq!(presets.len(), 13);
        for id in [
            "art2real",
            "muscle_body",
            "photo2anime",
            "make_selfie",
            "candid_film",
            "cinema_relight",
            "age_shift",
            "outfit_change",
            "ideogram_restore_4mp",
            "ideogram_skin_degloss",
            "ideogram_text_poster_edit",
            "remove_bg",
        ] {
            let p = find_edit_smart_preset(id).unwrap_or_else(|| panic!("missing preset {id}"));
            assert!(
                p.engine_profiles.contains_key(&p.preferred_engine),
                "preset {id} missing preferred_engine {}",
                p.preferred_engine
            );
            assert!(!p.supported_engines.is_empty(), "preset {id} has empty supported_engines");
            if id != "outfit_change" {
                assert!(
                    !p.supported_engines.iter().any(|e| e == "moss_mix"),
                    "preset {id} must not list moss_mix in supported_engines"
                );
                assert!(
                    !p.engine_profiles.contains_key("moss_mix"),
                    "preset {id} must not contain moss_mix in engine_profiles"
                );
            }
        }
    }

    #[test]
    fn test_option_conditioned_lora_per_rule_trigger_and_sfw_only() {
        let anime = find_edit_smart_preset("photo2anime").unwrap();
        let prof = anime.engine_profiles.get("base").unwrap();
        let installed = vec![
            fake_lora("klein9b_lineani_redmond", "[FLUX.2.Klein]LineArt_Redmond.safetensors", true),
            fake_lora("klein9b_klein_slider_anime", "klein_slider_anime.safetensors", true),
        ];
        let opts = EditSmartPresetOptions {
            anime_style: Some("manga_lineart".to_string()),
            ..Default::default()
        };
        let (picked, _, _) = resolve_preset_loras_with_options(&anime, prof, &installed, false, Some(&opts));
        assert_eq!(picked.len(), 1);
        assert!(picked[0].filename.contains("LineArt_Redmond"));
        let prefixed = ensure_preset_trigger_prefix_with_options(
            "portrait of a woman",
            prof,
            &picked,
            Some(&opts),
        );
        assert!(prefixed.starts_with("LineAniAF, Lineart,"));

        // sfw_only guard on candid_film (V3_flux_klein skipped when is_nsfw_explicit == true)
        let candid = find_edit_smart_preset("candid_film").unwrap();
        let cprof = candid.engine_profiles.get("base").unwrap();
        let cinst = vec![fake_lora("klein9b_v3_flux_klein", "V3_flux_klein.safetensors", true)];
        let copts = EditSmartPresetOptions {
            camera_style: Some("iphone_candid".to_string()),
            ..Default::default()
        };
        let (sfw_picked, _, _) = resolve_preset_loras_with_options(&candid, cprof, &cinst, false, Some(&copts));
        assert_eq!(sfw_picked.len(), 1);
        let (nsfw_picked, _, _) = resolve_preset_loras_with_options(&candid, cprof, &cinst, true, Some(&copts));
        assert!(nsfw_picked.is_empty(), "sfw_only LoRA must be skipped on NSFW");
    }

    #[test]
    fn test_age_shift_dynamic_weight_and_muscle_body_nsfw_option() {
        let age = find_edit_smart_preset("age_shift").unwrap();
        let slider_prof = EditPresetEngineProfile {
            trigger_prefix: String::new(),
            preferred_loras: vec![EditPresetLoraRule {
                filename_contains: "age_sild".to_string(),
                weight: 0.4,
                reason_ru: "test age slider".to_string(),
                nsfw_only: false,
                sfw_only: false,
                fallback_if_primary_missing: false,
                optional_catalog_id: Some("moss_age_slider".to_string()),
                when_option: None,
                weight_from_option: Some("age_delta".to_string()),
                trigger_prefix: None,
            }],
            negative_prompt: String::new(),
            recommended_steps: None,
            recommended_cfg: None,
            recommended_denoise: None,
            ideogram_snapback: None,
            fallback_prompt_en: String::new(),
            fallback_prompt_ru: String::new(),
        };
        let inst = vec![fake_lora("moss_age_slider", "moss_age_silder_rank2.safetensors", true)];
        let opts_young = EditSmartPresetOptions {
            age_delta: Some(-1.2),
            ..Default::default()
        };
        let (picked_y, _, _) = resolve_preset_loras_with_options(&age, &slider_prof, &inst, false, Some(&opts_young));
        assert_eq!(picked_y.len(), 1);
        assert!((picked_y[0].weight - (-0.25)).abs() < 1e-4);

        let missing: Vec<LoraRegistryItem> = vec![fake_lora("moss_age_slider", "moss_age_silder_rank2.safetensors", false)];
        let (picked_m, sug_id, _) = resolve_preset_loras_with_options(&age, &slider_prof, &missing, false, Some(&opts_young));
        assert!(picked_m.is_empty());
        assert_eq!(sug_id.as_deref(), Some("moss_age_slider"));

        let muscle_opts = EditSmartPresetOptions {
            physique: Some("bodybuilder".to_string()),
            outfit_variant: Some("nude_18".to_string()),
            ..Default::default()
        };
        let (dir, force_nsfw) = muscle_opts.build_directive_and_nsfw("muscle_body");
        assert!(force_nsfw);
        assert!(dir.contains("heavily muscular sculpted athletic build"));
        assert!(!dir.to_ascii_lowercase().contains("bodybuilder"));

        let super_opts = EditSmartPresetOptions {
            physique: Some("super_hardcore".to_string()),
            outfit_variant: Some("topless".to_string()),
            ..Default::default()
        };
        let (super_dir, super_nsfw) = super_opts.build_directive_and_nsfw("muscle_body");
        assert!(super_nsfw);
        assert!(super_dir.contains("massive pro open-class champion bodybuilder"));
        assert!(super_dir.contains("EXACT original head size"));
        assert!(super_dir.contains("ONLY body parts already visible"));
        assert!(!super_dir.contains("full-body proportions"));
        assert!(!super_dir.contains("surreal impossibly hypertrophied"));
        assert!(!super_dir.contains("high trapezius"));
        assert!(super_dir.contains("NEVER hunch, shrug"));
        assert!(super_dir.contains("broken jewelry/chain fragments"));

        let age_manual = EditSmartPresetOptions {
            age_source_mode: Some("manual".to_string()),
            age_source_years: Some(40),
            age_shift_years: Some(-10),
            ..Default::default()
        };
        let (age_dir, _) = age_manual.build_directive_and_nsfw("age_shift");
        assert!(age_dir.contains("from approximately 40 years old to exactly 30 years old"));
        assert!(age_dir.contains("DIRECTION: MAKE YOUNGER"));
    }

    #[test]
    fn test_sanitize_age_shift_direction_fixes_vlm_regress_slip() {
        let (en_old, ru_old) = sanitize_age_shift_direction(
            "Age-regress the man by 30 years, making him appear 50-55 years old.",
            "Сделайте мужчину на 30 лет моложе, чтобы он выглядел на 50-55 лет.",
            1,
        );
        assert!(en_old.starts_with("Age the man by 30 years"));
        assert!(!en_old.to_ascii_lowercase().contains("regress"));
        assert!(ru_old.contains("старше"));
        assert!(!ru_old.contains("моложе"));

        let (en_young, ru_young) = sanitize_age_shift_direction(
            "Age-progress the woman by 15 years older.",
            "Состарьте женщину на 15 лет старше.",
            -1,
        );
        assert!(en_young.starts_with("Rejuvenate the woman"));
        assert!(en_young.contains("years younger"));
        assert!(ru_young.contains("Омолодите"));
        assert!(ru_young.contains("моложе"));
    }

    #[test]
    fn test_resolve_preset_loras_and_trigger_prefix() {
        let preset = find_edit_smart_preset("art2real").unwrap();
        let prof = preset.engine_profiles.get("base").unwrap();
        let installed = vec![fake_lora("anime2real", "anime2real_v2.safetensors", true)];
        let (picked, _, _) = resolve_preset_loras(&preset, prof, &installed, false);
        assert_eq!(picked.len(), 1);
        let prefixed = ensure_preset_trigger_prefix("candid photo", prof, &picked);
        assert!(prefixed.starts_with("A2R,"));
    }

    #[test]
    fn test_make_selfie_trigger_prefix_respects_selfie_angle_option() {
        let preset = find_edit_smart_preset("make_selfie").unwrap();
        let prof = preset.engine_profiles.get("base").unwrap();
        let installed = vec![fake_lora(
            "klein9b_f2k_selfies_13400s",
            "f2k_selfies_13400s.safetensors",
            true,
        )];

        let opts_mirror = EditSmartPresetOptions {
            selfie_angle: Some("mirror".to_string()),
            ..Default::default()
        };
        let (picked_m, _, _) =
            resolve_preset_loras_with_options(&preset, prof, &installed, false, Some(&opts_mirror));
        let p_mirror = ensure_preset_trigger_prefix_with_options(
            "Transform into a mirror selfie.",
            prof,
            &picked_m,
            Some(&opts_mirror),
        );
        assert!(p_mirror.starts_with("Turn this into a selfie,"));
        assert!(!p_mirror.contains("View from above"));

        let opts_eye = EditSmartPresetOptions {
            selfie_angle: Some("eye_level".to_string()),
            ..Default::default()
        };
        let (picked_e, _, _) =
            resolve_preset_loras_with_options(&preset, prof, &installed, false, Some(&opts_eye));
        let p_eye = ensure_preset_trigger_prefix_with_options(
            "Transform into an eye-level selfie.",
            prof,
            &picked_e,
            Some(&opts_eye),
        );
        assert!(p_eye.starts_with("Turn this into a selfie,"));
        assert!(!p_eye.contains("View from above"));

        let opts_above = EditSmartPresetOptions {
            selfie_angle: Some("above".to_string()),
            ..Default::default()
        };
        let (picked_a, _, _) =
            resolve_preset_loras_with_options(&preset, prof, &installed, false, Some(&opts_above));
        let p_above = ensure_preset_trigger_prefix_with_options(
            "Transform into a high-angle selfie.",
            prof,
            &picked_a,
            Some(&opts_above),
        );
        assert!(p_above.starts_with("Turn this into a selfie. View from above,"));
    }

    #[test]
    fn test_outfit_change_nude_preserves_hair_contrast_and_supports_moss_mix() {
        let opts = EditSmartPresetOptions {
            outfit_zone: Some("clothes".to_string()),
            outfit_style: Some("nude_18".to_string()),
            ..Default::default()
        };
        let (prompt, force_nsfw) = opts.build_directive_and_nsfw("outfit_change");
        assert!(force_nsfw);
        let low = prompt.to_ascii_lowercase();
        assert!(!low.contains("bare head"), "must never tell models to make the head bare");
        assert!(low.contains("back view"), "must protect hair from back view");
        assert!(low.contains("high-contrast lighting") && low.contains("gloss/sheen"));
        assert!(low.contains("held objects"));

        let outfit = find_edit_smart_preset("outfit_change").expect("outfit_change preset");
        assert!(outfit.supported_engines.iter().any(|e| e == "moss_mix"));
        let moss_prof = outfit.engine_profiles.get("moss_mix").expect("moss_mix profile");
        assert_eq!(moss_prof.recommended_steps, Some(28));
        assert!(moss_prof.negative_prompt.contains("bald head"));
        assert!(!moss_prof.fallback_prompt_en.is_empty());

        let qwen_prof = outfit.engine_profiles.get("qwen_21").expect("qwen_21 profile");
        assert_eq!(qwen_prof.recommended_steps, Some(12));
        assert!(qwen_prof.negative_prompt.contains("bald head"));
        assert!(qwen_prof.negative_prompt.contains("flat lighting"));
    }

    #[test]
    fn test_qwen21_surgical_outfit_nude_prompt_is_concise() {
        let (en, ru) = build_qwen21_surgical_outfit_nude_prompt(Some("clothes"), None);
        let words = en.split_whitespace().count();
        assert!(words >= 15 && words <= 38, "expected 15-38 words, got {words}: {en}");
        assert!(!ru.is_empty());
        let low = en.to_ascii_lowercase();
        assert!(low.contains("completely naked"), "expected positive nudity cue: {en}");
        assert!(low.contains("bare skin"), "expected bare skin cue: {en}");
        assert!(!low.contains("silhouettes"), "must not lock clothed silhouette: {en}");
        assert!(!low.contains("face"));
        assert!(!low.contains("bare head"));
    }

    #[test]
    fn test_outfit_change_protects_heads_no_face_masks_and_aspect_ratio() {
        for style in ["business", "sport", "nude_18"] {
            let opts = EditSmartPresetOptions {
                outfit_zone: Some("clothes".to_string()),
                outfit_style: Some(style.to_string()),
                ..Default::default()
            };
            let (dir, _) = opts.build_directive_and_nsfw("outfit_change");
            let low = dir.to_ascii_lowercase();
            assert!(!low.contains("strictly headless"), "style={style} must not contain strictly headless");
            assert!(!low.contains("face masks"), "style={style} must not trigger face masks");
            assert!(dir.contains("Keep every person's exact head, bare uncovered face, hair, hat/beanie, gender, and body count unchanged"));
            assert!(dir.contains("never remove heads or add extra people"));
        }

        let (tw, th) = crate::workflows_image::compute_edit_target_dimensions(1280, 960);
        let src_ar = 1280.0 / 960.0;
        let out_ar = tw as f64 / th as f64;
        assert!((out_ar - src_ar).abs() / src_ar < 0.08, "expected 4:3 aspect preserved, got {tw}x{th}");
        assert_ne!(tw, th, "4:3 input must not be cropped to 1:1 square");
    }

    #[test]
    fn test_outfit_change_gender_paired_styles_for_men_and_women() {
        let all_styles = [
            "business",
            "evening",
            "sport",
            "cyber_leather",
            "beach",
            "lingerie_18",
            "sheer_18",
            "nude_18",
        ];
        for style in all_styles {
            let opts = EditSmartPresetOptions {
                outfit_zone: Some("clothes".to_string()),
                outfit_style: Some(style.to_string()),
                ..Default::default()
            };
            let (dir, _) = opts.build_directive_and_nsfw("outfit_change");
            let low = dir.to_ascii_lowercase();
            assert!(dir.contains("GENDER RULE:"), "style={style} must include GENDER RULE");
            assert!(!low.contains("strictly headless"), "style={style} must not contain strictly headless");
            assert!(!low.contains("face masks"), "style={style} must not trigger face masks");
            if style == "nude_18" {
                assert!(dir.contains("masculine male physique and anatomy for men"), "nude_18 must state male anatomy");
                assert!(dir.contains("feminine female physique and anatomy for women"), "nude_18 must state female anatomy");
            } else {
                assert!(dir.contains("for men:"), "style={style} must specify male variant");
                assert!(dir.contains("for women:"), "style={style} must specify female variant");
            }
        }

        let lingerie = EditSmartPresetOptions {
            outfit_zone: Some("clothes".to_string()),
            outfit_style: Some("lingerie_18".to_string()),
            ..Default::default()
        };
        let (l_dir, l_nsfw) = lingerie.build_directive_and_nsfw("outfit_change");
        assert!(l_nsfw);
        assert!(l_dir.contains("boxer briefs"));
        assert!(l_dir.contains("NO bras"));
        assert!(l_dir.contains("NO lace"));
        assert!(l_dir.contains("NO stockings"));

        let sport = EditSmartPresetOptions {
            outfit_zone: Some("clothes".to_string()),
            outfit_style: Some("sport".to_string()),
            ..Default::default()
        };
        let (s_dir, _) = sport.build_directive_and_nsfw("outfit_change");
        assert!(s_dir.contains("NEVER sports bras"));

        let beach = EditSmartPresetOptions {
            outfit_zone: Some("clothes".to_string()),
            outfit_style: Some("beach".to_string()),
            ..Default::default()
        };
        let (b_dir, _) = beach.build_directive_and_nsfw("outfit_change");
        assert!(b_dir.contains("swim trunks"));
    }

    #[test]
    fn test_decensor_preset_directive_and_options() {
        let presets = load_edit_smart_presets();
        let dec = presets.iter().find(|p| p.id == "decensor").expect("decensor preset");
        assert_eq!(dec.preferred_engine, "qwen_21");
        assert!(dec.supports_auto_mask);
        assert!(dec.suppress_auto_skills);

        let qwen_prof = dec.engine_profiles.get("qwen_21").expect("qwen_21 profile");
        assert!(qwen_prof.preferred_loras.iter().any(|l| l.optional_catalog_id.as_deref() == Some("qwen21_mosaicmate")));
        let moss_prof = dec.engine_profiles.get("moss_mix").expect("moss_mix profile");
        assert!(moss_prof.preferred_loras.iter().any(|l| l.optional_catalog_id.as_deref() == Some("moss_decensor_anything")));

        let opts = EditSmartPresetOptions {
            censor_type: Some("mosaic".to_string()),
            decensor_style: Some("anime_2d".to_string()),
            ..Default::default()
        };
        let (dir, nsfw) = opts.build_directive_and_nsfw("decensor");
        assert!(nsfw);
        assert!(dir.contains("mosaic pixelation"));
        assert!(dir.contains("2D anime/manga/comic lineart"));
        let map = opts.to_option_map();
        assert_eq!(map.get("censor_type").map(String::as_str), Some("mosaic"));
        assert_eq!(map.get("decensor_style").map(String::as_str), Some("anime_2d"));
    }

    #[test]
    fn test_remove_bg_preset_directive_and_transparent_flag() {
        let presets = load_edit_smart_presets();
        let rb = presets.iter().find(|p| p.id == "remove_bg").expect("remove_bg preset");
        assert_eq!(rb.preferred_engine, "qwen_21");
        assert!(rb.suppress_auto_skills);

        let qwen_prof = rb.engine_profiles.get("qwen_21").expect("qwen_21 profile");
        assert!(qwen_prof.fallback_prompt_en.to_lowercase().contains("transparent background"));

        let opts = EditSmartPresetOptions::default();
        let (dir, nsfw) = opts.build_directive_and_nsfw("remove_bg");
        assert!(!nsfw);
        assert!(dir.to_lowercase().contains("transparent alpha background"));
    }
}
