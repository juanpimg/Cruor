plugins {
    id("com.android.application") version "8.6.0"
    kotlin("android") version "2.0.20"
}

android {
    namespace = "org.cruor.browser"
    compileSdk = 35

    defaultConfig {
        applicationId = "org.cruor.browser"
        minSdk = 26
        targetSdk = 35
        versionCode = 1
        versionName = "0.1.0"

        ndk {
            abiFilters += listOf("arm64-v8a", "x86_64")
        }
    }

    sourceSets["main"].jniLibs.srcDirs("src/main/jniLibs")
}

// Native engine artifact (`libcruor_webview.so`) built via cargo-ndk from `cruor-webview`.
val cruorEngineCrate = "cruor_webview"
