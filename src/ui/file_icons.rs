//! File and folder icons. Source code, config files and well-known folders
//! use Material Icon Theme (MIT, see data/icons/material/LICENSE-material-
//! icon-theme), bundled as `shift-ft-*`; documents, media and everything
//! else use the desktop's own MIME icons (Adwaita, Breeze, ...).

/// Bundled icon for a folder name.
fn folder_icon(name: &str) -> &'static str {
    match name.to_lowercase().as_str() {
        "src" | "source" => "shift-ft-folder-src",
        "node_modules" => "shift-ft-folder-node",
        ".git" => "shift-ft-folder-git",
        "dist" | "build" | "out" | "target" | "release" => "shift-ft-folder-dist",
        "public" | "www" | "htdocs" | "public_html" => "shift-ft-folder-public",
        "images" | "img" | "assets" | "static" | "media" | "pictures" | "resimler" => "shift-ft-folder-images",
        "docs" | "doc" | "documents" | "belgeler" => "shift-ft-folder-docs",
        "test" | "tests" | "__tests__" | "spec" => "shift-ft-folder-test",
        "config" | ".config" | "conf" | "settings" => "shift-ft-folder-config",
        "scripts" | "bin" => "shift-ft-folder-scripts",
        "components" => "shift-ft-folder-components",
        "lib" | "libs" | "vendor" => "shift-ft-folder-lib",
        "android" => "shift-ft-folder-android",
        "ios" => "shift-ft-folder-ios",
        ".github" => "shift-ft-folder-github",
        ".vscode" => "shift-ft-folder-vscode",
        _ => "shift-ft-folder",
    }
}

/// Bundled icon for a file name, if it is a developer/config file.
fn file_icon(name: &str) -> Option<&'static str> {
    let lower = name.to_lowercase();
    let by_name = match lower.as_str() {
        "package.json" => Some("shift-ft-nodejs"),
        "package-lock.json" | ".npmrc" => Some("shift-ft-npm"),
        "yarn.lock" | ".yarnrc" => Some("shift-ft-yarn"),
        "pnpm-lock.yaml" | "pnpm-workspace.yaml" => Some("shift-ft-pnpm"),
        "dockerfile" | "docker-compose.yml" | "docker-compose.yaml" | "compose.yml" | "compose.yaml" | ".dockerignore" => Some("shift-ft-docker"),
        ".gitignore" | ".gitattributes" | ".gitmodules" | ".gitkeep" => Some("shift-ft-git"),
        "makefile" | "gnumakefile" => Some("shift-ft-makefile"),
        "cmakelists.txt" => Some("shift-ft-cmake"),
        "build.gradle" | "settings.gradle" | "build.gradle.kts" => Some("shift-ft-gradle"),
        ".htaccess" | ".editorconfig" => Some("shift-ft-settings"),
        _ => None,
    };
    if by_name.is_some() {
        return by_name;
    }
    if lower.starts_with("license") || lower.starts_with("licence") || lower.starts_with("copying") {
        return Some("shift-ft-license");
    }
    if lower.starts_with("readme") {
        return Some("shift-ft-readme");
    }
    if lower == ".env" || lower.starts_with(".env.") {
        return Some("shift-ft-tune");
    }
    let ext = lower.rsplit_once('.').map(|(_, e)| e).unwrap_or("");
    Some(match ext {
        "js" | "mjs" | "cjs" => "shift-ft-javascript",
        "ts" | "mts" | "cts" => "shift-ft-typescript",
        "jsx" => "shift-ft-react",
        "tsx" => "shift-ft-react_ts",
        "json" | "jsonc" | "json5" => "shift-ft-json",
        "html" | "htm" | "xhtml" => "shift-ft-html",
        "css" => "shift-ft-css",
        "scss" | "sass" => "shift-ft-sass",
        "less" => "shift-ft-less",
        "py" | "pyw" | "pyi" => "shift-ft-python",
        "ipynb" => "shift-ft-jupyter",
        "rs" => "shift-ft-rust",
        "go" => "shift-ft-go",
        "java" | "class" | "jar" => "shift-ft-java",
        "kt" | "kts" => "shift-ft-kotlin",
        "c" => "shift-ft-c",
        "cpp" | "cc" | "cxx" | "c++" => "shift-ft-cpp",
        "h" => "shift-ft-h",
        "hpp" | "hh" | "hxx" => "shift-ft-hpp",
        "cs" => "shift-ft-csharp",
        "php" => "shift-ft-php",
        "rb" | "erb" | "gemspec" => "shift-ft-ruby",
        "swift" => "shift-ft-swift",
        "dart" => "shift-ft-dart",
        "vue" => "shift-ft-vue",
        "svelte" => "shift-ft-svelte",
        "md" | "mdx" | "markdown" => "shift-ft-markdown",
        "yml" | "yaml" => "shift-ft-yaml",
        "toml" => "shift-ft-toml",
        "xml" | "xsd" | "xsl" | "plist" => "shift-ft-xml",
        "sh" | "bash" | "zsh" | "fish" | "ksh" => "shift-ft-console",
        "ps1" | "psm1" => "shift-ft-powershell",
        "sql" | "db" | "sqlite" | "sqlite3" => "shift-ft-database",
        "lua" => "shift-ft-lua",
        "log" => "shift-ft-log",
        "svg" => "shift-ft-svg",
        "graphql" | "gql" => "shift-ft-graphql",
        "prisma" => "shift-ft-prisma",
        "r" | "rmd" => "shift-ft-r",
        "scala" | "sc" => "shift-ft-scala",
        "ex" | "exs" => "shift-ft-elixir",
        "erl" | "hrl" => "shift-ft-erlang",
        "hs" | "lhs" => "shift-ft-haskell",
        "pl" | "pm" => "shift-ft-perl",
        "zig" => "shift-ft-zig",
        "nix" => "shift-ft-nix",
        "vim" => "shift-ft-vim",
        "http" | "rest" => "shift-ft-http",
        "pem" | "crt" | "cer" | "csr" => "shift-ft-certificate",
        "key" | "pub" | "ppk" => "shift-ft-key",
        "ttf" | "otf" | "woff" | "woff2" | "eot" => "shift-ft-font",
        "lock" => "shift-ft-lock",
        "ini" | "cfg" | "conf" | "properties" | "env" => "shift-ft-settings",
        _ => return None,
    })
}

/// Sets `img` to the icon for an entry.
pub fn apply(img: &gtk4::Image, name: &str, is_dir: bool) {
    if !crate::settings::get().colored_icons {
        // Plain style: monochrome symbolic icons that follow the text colour.
        let icon = if is_dir { crate::ui::icons::FOLDER } else { crate::ui::icons::FILE };
        img.set_icon_name(Some(crate::ui::icons::pick(icon)));
        return;
    }
    if is_dir {
        img.set_icon_name(Some(folder_icon(name)));
        return;
    }
    if let Some(icon) = file_icon(name) {
        img.set_icon_name(Some(icon));
        return;
    }
    // Documents, media, archives...: the desktop's MIME icon.
    let (content_type, _) = gio::content_type_guess(Some(name), &[]);
    let icon = gio::content_type_get_icon(&content_type);
    img.set_from_gicon(&icon);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_developer_icons() {
        assert_eq!(file_icon("app.JS"), Some("shift-ft-javascript"));
        assert_eq!(file_icon("Cargo.lock"), Some("shift-ft-lock"));
        assert_eq!(file_icon("package.json"), Some("shift-ft-nodejs"));
        assert_eq!(file_icon(".env.local"), Some("shift-ft-tune"));
        assert_eq!(file_icon("rapor.pdf"), None);
        assert_eq!(folder_icon("node_modules"), "shift-ft-folder-node");
        assert_eq!(folder_icon("Projeler"), "shift-ft-folder");
    }
}
