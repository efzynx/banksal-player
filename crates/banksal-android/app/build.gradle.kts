plugins {
    id("com.android.application")
}

android {
    namespace = "id.banksal.player"
    compileSdk = 35

    defaultConfig {
        applicationId = "id.banksal.player"
        minSdk = 26
        targetSdk = 35
        versionCode = (project.findProperty("banksalVersionCode") as String?)?.toIntOrNull() ?: 1
        versionName = (project.findProperty("banksalVersionName") as String?) ?: "0.1.0"
        ndk {
            abiFilters += listOf("arm64-v8a", "armeabi-v7a")
        }
    }

    // Rilis resmi memakai keystore permanen (env var), build lokal/CI beta
    // otomatis jatuh ke keystore debug.
    signingConfigs {
        val keystorePath = System.getenv("BANKSAL_ANDROID_KEYSTORE")
        if (!keystorePath.isNullOrBlank()) {
            create("release") {
                storeFile = file(keystorePath)
                storePassword = System.getenv("BANKSAL_ANDROID_STORE_PASSWORD")
                keyAlias = System.getenv("BANKSAL_ANDROID_KEY_ALIAS")
                keyPassword = System.getenv("BANKSAL_ANDROID_KEY_PASSWORD")
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = false
            signingConfig = signingConfigs.findByName("release") ?: signingConfigs.getByName("debug")
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    packaging {
        jniLibs {
            useLegacyPackaging = false
        }
    }
}
