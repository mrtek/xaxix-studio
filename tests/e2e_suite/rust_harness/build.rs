use std::fs;
use std::path::Path;

fn read_or_empty(path: &Path) -> String {
    if path.exists() {
        println!("cargo:rerun-if-changed={}", path.display());
        fs::read_to_string(path).unwrap_or_default()
    } else {
        String::new()
    }
}

fn fn_signature_block(src: &str, fn_marker: &str) -> String {
    if let Some(start) = src.find(fn_marker) {
        let rest = &src[start..];
        let end = rest.find('{').unwrap_or_else(|| rest.len().min(600));
        return rest[..end].to_string();
    }
    String::new()
}

fn main() {
    let src_dir = Path::new("../../../src-tauri/src");
    println!("cargo:rerun-if-changed={}", src_dir.display());

    let cfgs = [
        "has_explain_failure",
        "has_mmproj_images",
        "has_skills_module",
        "has_plist",
        "has_characters_module",
        "has_sheetsage2",
        "has_music_analysis_split",
    ];
    for cfg in cfgs {
        println!("cargo:rustc-check-cfg=cfg({cfg})");
    }

    let lib_rs = read_or_empty(&src_dir.join("lib.rs"));
    let commands_rs = read_or_empty(&src_dir.join("commands.rs"));
    let llama_rs = read_or_empty(&src_dir.join("llama.rs"));
    let prompt_agent_rs = read_or_empty(&src_dir.join("prompt_agent.rs"));
    let director_rs = read_or_empty(&src_dir.join("director.rs"));
    let downloader_rs = read_or_empty(&src_dir.join("downloader.rs"));
    let characters_rs = read_or_empty(&src_dir.join("characters.rs"));

    // M1: explain_failure in llama.rs
    if llama_rs.contains("pub fn explain_failure(") {
        println!("cargo:rustc-cfg=has_explain_failure");
    }

    // M2: multimodal images field on EnhancePromptRequest in prompt_agent.rs
    if prompt_agent_rs.contains("pub images:") {
        println!("cargo:rustc-cfg=has_mmproj_images");
    }

    // M3: dynamic skills API (check exact public functions before enabling)
    if prompt_agent_rs.contains("pub fn list_ai_skills(")
        && prompt_agent_rs.contains("pub fn set_ai_skill_mode(")
        && prompt_agent_rs.contains("pub fn import_ai_skill(")
        && prompt_agent_rs.contains("pub fn delete_ai_skill(")
    {
        println!("cargo:rustc-cfg=has_skills_module");
    }

    // M4: plist frame series support
    if prompt_agent_rs.contains("pub struct PromptListItem") && prompt_agent_rs.contains("pub prompts:") {
        println!("cargo:rustc-cfg=has_plist");
    }

    // M4: characters.rs module + CRUD
    if lib_rs.contains("pub mod characters;")
        && characters_rs.contains("pub fn list_characters(")
        && characters_rs.contains("pub fn save_character(")
        && characters_rs.contains("pub fn delete_character(")
    {
        println!("cargo:rustc-cfg=has_characters_module");
    }

    // M5: SheetSage2 audio analysis
    let _ = &downloader_rs;
    if director_rs.contains("pub struct MusicAnalysis")
        && director_rs.contains("pub fn analyze_director_audio(")
    {
        println!("cargo:rustc-cfg=has_sheetsage2");
    }

    // M5: 6-arg split_director_script accepting music_analysis
    let split_sig = fn_signature_block(&prompt_agent_rs, "pub async fn split_director_script(");
    if split_sig.contains("music_analysis") {
        println!("cargo:rustc-cfg=has_music_analysis_split");
    }

    let _ = &commands_rs;
}
