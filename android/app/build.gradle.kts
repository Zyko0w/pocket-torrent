plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.plugin.compose")
    id("org.jetbrains.kotlin.plugin.serialization")
}

// Tous les téléphones vendus depuis 2017 environ. Plus ancien : `-Pabis=armeabi-v7a`.
val abis = (findProperty("abis") as String? ?: "arm64-v8a").split(",")
val jni = layout.buildDirectory.dir("rust")
val keystore: String? = System.getenv("POCKETTORRENT_KEYSTORE")

/** Un seul numéro de version pour Windows et Android : celui de src-tauri/Cargo.toml. */
val release = Regex("(?m)^version = \"(\\d+)\\.(\\d+)\\.(\\d+)\"")
    .find(rootDir.resolveSibling("src-tauri/Cargo.toml").readText())!!.groupValues.drop(1).map { it.toInt() }

android {
    namespace = "app.pocket.torrent"
    compileSdk { version = release(37) { minorApiLevel = 1 } }
    defaultConfig {
        applicationId = "app.pocket.torrent"
        minSdk = 26
        targetSdk = 36
        versionCode = release[0] * 1_000_000 + release[1] * 1_000 + release[2]
        versionName = release.joinToString(".")
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
        ndk { abiFilters += abis }
    }
    signingConfigs {
        if (keystore != null) create("release") {
            storeFile = file(keystore)
            storePassword = System.getenv("POCKETTORRENT_KEYSTORE_PASSWORD")
            keyAlias = "pockettorrent"
            keyPassword = storePassword
        }
    }
    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            // Sans clé fournie, l'APK reste installable, mais non remplaçable par une version signée.
            signingConfig = signingConfigs.findByName("release") ?: signingConfigs.getByName("debug")
        }
    }
    buildFeatures { compose = true; buildConfig = true }
    androidResources { localeFilters += "fr" }
    packaging { resources.excludes += listOf("META-INF/**", "kotlin/**", "DebugProbesKt.bin") }
    sourceSets["main"].jniLibs.directories.add(jni.get().asFile.path)
    testOptions { unitTests.isIncludeAndroidResources = true }
}

val rust = tasks.register<Exec>("buildRust") {
    workingDir = rootDir
    environment("ANDROID_HOME", androidComponents.sdkComponents.sdkDirectory.get().asFile.path)
    // Sous Windows, le `bash` du système est celui de WSL.
    val bash = if (System.getProperty("os.name").startsWith("Windows")) "C:/Program Files/Git/bin/bash.exe" else "bash"
    commandLine(listOf(bash, "./build-rust.sh", jni.get().asFile.path) + abis)
}
tasks.matching { it.name.startsWith("merge") && it.name.endsWith("JniLibFolders") }.configureEach { dependsOn(rust) }

dependencies {
    implementation(platform("androidx.compose:compose-bom:2026.12.00"))
    implementation("androidx.compose.material3:material3")
    implementation("androidx.activity:activity-compose:1.13.1")
    implementation("org.jetbrains.kotlinx:kotlinx-serialization-json:1.13.0")
    testImplementation("junit:junit:4.13.2")
    androidTestImplementation("androidx.test:runner:1.7.0")
    androidTestImplementation("androidx.test.ext:junit:1.3.0")
}
