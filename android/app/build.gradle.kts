plugins {
    id("com.android.application")
}

android {
    namespace = "com.acasoq.bananav"
    compileSdk = 35

    defaultConfig {
        applicationId = "com.acasoq.bananav"
        // 26: AAudio, the sound the editor plays and records through, came
        // with Android 8.
        minSdk = 26
        targetSdk = 35
        // The version, from the workspace's Cargo.toml: the one version
        // everywhere, and it cannot drift.
        versionCode = 11
        versionName = rootDir.parentFile.resolve("Cargo.toml").readText()
            .lineSequence()
            .firstOrNull { it.startsWith("version = ") }
            ?.trim()
            ?.removePrefix("version = \"")
            ?.removeSuffix("\"")
            ?: error("the workspace's Cargo.toml has no version")

        // The library is built for these (see .github/workflows/android.yml);
        // a device or emulator of another kind finds no library and the
        // installer refuses it, as it should.
        ndk {
            abiFilters.addAll(listOf("arm64-v8a", "x86_64"))
        }
    }

    sourceSets {
        getByName("main") {
            // The Rust library (libbananav.so per ABI) lands here from
            // `cargo ndk`.
            jniLibs.srcDir("src/main/jniLibs")
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = false
            // Signed with the debug keys so the APK installs directly;
            // a release of one's own swaps in its own signing config.
            signingConfig = signingConfigs.getByName("debug")
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    packaging {
        // The library is big; the package's compressing gains little.
        jniLibs {
            useLegacyPackaging = false
        }
    }
}
