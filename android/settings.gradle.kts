// BananaV's Android project: the app wraps the Rust library the workspace
// builds (see the root's AGENTS.md and docs/ANDROID.md).
pluginManagement {
    repositories {
        google()
        mavenCentral()
        gradlePluginPortal()
    }
}
dependencyResolutionManagement {
    repositoriesMode.set(RepositoriesMode.FAIL_ON_PROJECT_REPOS)
    repositories {
        google()
        mavenCentral()
    }
}
rootProject.name = "BananaV"
include(":app")
