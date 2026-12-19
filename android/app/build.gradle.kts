plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("org.jetbrains.kotlin.plugin.compose")
    id("org.jetbrains.kotlin.plugin.serialization")
}

val appVersionName: String =
    providers.gradleProperty("banksalVersionName").orNull
        ?: System.getenv("BANKSAL_VERSION_NAME")
        ?: "0.8.0"

val appVersionCode: Int =
    (providers.gradleProperty("banksalVersionCode").orNull
        ?: System.getenv("BANKSAL_VERSION_CODE"))?.toIntOrNull()
        ?: 20008000

android {
    namespace = "id.banksal.player"
    compileSdk = 35

    defaultConfig {
        applicationId = "id.banksal.player"
        minSdk = 26
        targetSdk = 35
        versionCode = appVersionCode
        versionName = appVersionName

        ndk {
            abiFilters += listOf("arm64-v8a")
        }

        vectorDrawables {
            useSupportLibrary = true
        }
    }

    signingConfigs {
        create("release") {
            val ksPath = providers.environmentVariable("BANKSAL_KEYSTORE_PATH").orNull
                ?: providers.environmentVariable("CARGO_APK_RELEASE_KEYSTORE").orNull
            val hasPass = !providers.environmentVariable("BANKSAL_KEYSTORE_PASSWORD").orNull.isNullOrBlank()
                || !providers.environmentVariable("CARGO_APK_RELEASE_KEYSTORE_PASSWORD").orNull.isNullOrBlank()
            if (!ksPath.isNullOrBlank() && file(ksPath).exists() && hasPass) {
                storeFile = file(ksPath)
                storePassword = providers.environmentVariable("BANKSAL_KEYSTORE_PASSWORD")
                    .orElse(providers.environmentVariable("CARGO_APK_RELEASE_KEYSTORE_PASSWORD"))
                    .get()
                keyAlias = providers.environmentVariable("BANKSAL_KEY_ALIAS").getOrElse("banksal")
                keyPassword = providers.environmentVariable("BANKSAL_KEY_PASSWORD")
                    .orElse(providers.environmentVariable("BANKSAL_KEYSTORE_PASSWORD"))
                    .orElse(providers.environmentVariable("CARGO_APK_RELEASE_KEYSTORE_PASSWORD"))
                    .get()
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro",
            )
            val relCfg = signingConfigs.findByName("release")
            signingConfig = if (relCfg?.storeFile != null) {
                relCfg
            } else {
                signingConfigs.getByName("debug")
            }
        }
        debug {
            isMinifyEnabled = false
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    kotlinOptions {
        jvmTarget = "17"
    }

    buildFeatures {
        compose = true
        buildConfig = true
    }

    packaging {
        resources {
            excludes += "/META-INF/{AL2.0,LGPL2.1}"
        }
    }
}

dependencies {
    val composeBom = platform("androidx.compose:compose-bom:2024.12.01")
    implementation(composeBom)
    androidTestImplementation(composeBom)

    implementation("androidx.core:core-ktx:1.15.0")
    implementation("androidx.profileinstaller:profileinstaller:1.3.1")
    implementation("androidx.activity:activity-compose:1.9.3")
    implementation("androidx.lifecycle:lifecycle-runtime-ktx:2.8.7")
    implementation("androidx.lifecycle:lifecycle-runtime-compose:2.8.7")
    implementation("androidx.lifecycle:lifecycle-viewmodel-compose:2.8.7")

    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.ui:ui-graphics")
    implementation("androidx.compose.ui:ui-tooling-preview")
    implementation("androidx.compose.foundation:foundation")
    implementation("androidx.compose.material3:material3")
    implementation("androidx.compose.material:material-icons-extended")

    implementation("androidx.media:media:1.7.0")
    implementation("io.coil-kt:coil-compose:2.7.0")
    implementation("org.jetbrains.kotlinx:kotlinx-serialization-json:1.7.3")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.9.0")

    testImplementation("junit:junit:4.13.2")
    debugImplementation("androidx.compose.ui:ui-tooling")
}
