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

    buildTypes {
        release {
            isMinifyEnabled = false
        }
    }
}
