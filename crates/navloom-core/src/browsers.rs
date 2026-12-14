//! Navigateurs Chromium connus (mêmes identifiants que la version Swift).

pub struct Browser {
    pub id: &'static str,
    pub name: &'static str,
    pub bundle_id: &'static str,
    /// Chemin relatif à ~/Library/Application Support
    pub support_folder: &'static str,
}

macro_rules! browser {
    ($id:literal, $name:literal, $bundle:literal, $folder:literal) => {
        Browser { id: $id, name: $name, bundle_id: $bundle, support_folder: $folder }
    };
}

pub const KNOWN: &[Browser] = &[
    browser!("chromium", "Chromium", "org.chromium.Chromium", "Chromium"),
    browser!("vivaldi", "Vivaldi", "com.vivaldi.Vivaldi", "Vivaldi"),
    browser!("vivaldiSnapshot", "Vivaldi Snapshot", "com.vivaldi.Vivaldi.snapshot", "Vivaldi Snapshot"),
    browser!("chrome", "Chrome", "com.google.Chrome", "Google/Chrome"),
    browser!("chromeBeta", "Chrome Beta", "com.google.Chrome.beta", "Google/Chrome Beta"),
    browser!("chromeCanary", "Chrome Canary", "com.google.Chrome.canary", "Google/Chrome Canary"),
    browser!("brave", "Brave", "com.brave.Browser", "BraveSoftware/Brave-Browser"),
    browser!("braveBeta", "Brave Beta", "com.brave.Browser.beta", "BraveSoftware/Brave-Browser-Beta"),
    browser!("braveNightly", "Brave Nightly", "com.brave.Browser.nightly", "BraveSoftware/Brave-Browser-Nightly"),
    browser!("edge", "Edge", "com.microsoft.edgemac", "Microsoft Edge"),
    browser!("edgeBeta", "Edge Beta", "com.microsoft.edgemac.Beta", "Microsoft Edge Beta"),
    browser!("edgeDev", "Edge Dev", "com.microsoft.edgemac.Dev", "Microsoft Edge Dev"),
    browser!("edgeCanary", "Edge Canary", "com.microsoft.edgemac.Canary", "Microsoft Edge Canary"),
    browser!("opera", "Opera", "com.operasoftware.Opera", "com.operasoftware.Opera"),
    browser!("operaDeveloper", "Opera Developer", "com.operasoftware.OperaDeveloper", "com.operasoftware.OperaDeveloper"),
    browser!("operaGX", "Opera GX", "com.operasoftware.OperaGX", "com.operasoftware.OperaGX"),
    browser!("operaAir", "Opera Air", "com.operasoftware.OperaAir", "com.operasoftware.OperaAir"),
];
