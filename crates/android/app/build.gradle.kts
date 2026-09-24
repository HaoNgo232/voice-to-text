plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

android {
    namespace = "com.voicetotext.android"
    compileSdk = 35
    ndkVersion = "29.0.13846066"

    defaultConfig {
        applicationId = "com.voicetotext.android"
        minSdk = 26
        targetSdk = 35
        versionCode = 1
        versionName = "0.1.0"

        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"

        ndk {
            abiFilters.addAll(listOf("arm64-v8a", "x86_64"))
        }
    }

    signingConfigs {
        create("release") {
            val keystorePath = System.getenv("ANDROID_KEYSTORE_PATH") ?: "release.jks"
            val keystorePass = System.getenv("ANDROID_KEYSTORE_PASSWORD") ?: "voicetotext"
            val keyAliasName = System.getenv("ANDROID_KEY_ALIAS") ?: "voicetotext"
            val keyPass = System.getenv("ANDROID_KEY_PASSWORD") ?: "voicetotext"

            val keystoreFile = file(keystorePath)
            if (keystoreFile.exists()) {
                storeFile = keystoreFile
                storePassword = keystorePass
                keyAlias = keyAliasName
                keyPassword = keyPass
                enableV1Signing = true
                enableV2Signing = true
                enableV3Signing = true
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = false
            signingConfig = signingConfigs.getByName("release")
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro"
            )
        }
        debug {
            isDebuggable = true
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_21
        targetCompatibility = JavaVersion.VERSION_21
    }

    kotlinOptions {
        jvmTarget = "21"
    }

    sourceSets {
        getByName("main") {
            jniLibs.srcDirs("src/main/jniLibs")
        }
    }

    testOptions {
        unitTests.isReturnDefaultValues = true
    }
}

dependencies {
    implementation("androidx.core:core-ktx:1.15.0")
    implementation("androidx.appcompat:appcompat:1.7.0")
    implementation("com.google.android.material:material:1.12.0")
    implementation("androidx.lifecycle:lifecycle-runtime-ktx:2.8.7")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.9.0")

    testImplementation("junit:junit:4.13.2")
    testImplementation("org.jetbrains.kotlinx:kotlinx-coroutines-test:1.9.0")
    androidTestImplementation("androidx.test.ext:junit:1.2.1")
    androidTestImplementation("androidx.test.espresso:espresso-core:3.6.1")
}

/**
 * Task: cargoBuild
 * Builds the Rust shared library (libvoice_to_text_core.so) for target Android ABIs
 * (arm64-v8a / aarch64-linux-android, x86_64 / x86_64-linux-android) using Cargo
 * and copies the compiled .so artifacts into src/main/jniLibs/<abi>/.
 *
 * Requirements for executing this task:
 * - Rust toolchain with targets installed:
 *     rustup target add aarch64-linux-android x86_64-linux-android
 * - Android NDK configured in .cargo/config.toml
 */
abstract class CargoBuildTask : DefaultTask() {
    @get:javax.inject.Inject
    abstract val execOperations: org.gradle.process.ExecOperations

    @TaskAction
    fun build() {
        val rootDir = generateSequence(project.rootDir) { it.parentFile }
            .firstOrNull { File(it, "Cargo.toml").exists() }
            ?: project.rootDir.parentFile.parentFile
        val targets = listOf(
            "aarch64-linux-android" to "arm64-v8a",
            "x86_64-linux-android" to "x86_64"
        )

        // Resolve Android NDK directory across platforms (Windows, Linux, macOS)
        val androidExt = project.extensions.findByType(com.android.build.gradle.BaseExtension::class.java)
        val userHome = File(System.getProperty("user.home"))
        val candidateNdkDirs = listOfNotNull(
            runCatching { androidExt?.ndkDirectory }.getOrNull()?.takeIf { it.exists() },
            System.getenv("ANDROID_NDK_HOME")?.let { File(it) }?.takeIf { it.exists() },
            System.getenv("ANDROID_NDK_ROOT")?.let { File(it) }?.takeIf { it.exists() },
            System.getenv("ANDROID_HOME")?.let { File(it, "ndk") }?.listFiles()?.sortedByDescending { it.name }?.firstOrNull(),
            File(userHome, "AppData/Local/Android/Sdk/ndk").listFiles()?.sortedByDescending { it.name }?.firstOrNull(),
            File(userHome, "Android/Sdk/ndk").listFiles()?.sortedByDescending { it.name }?.firstOrNull()
        )
        val ndkDir = candidateNdkDirs.firstOrNull()
            ?: throw GradleException("Android NDK not found. Please install NDK or set ANDROID_NDK_HOME.")

        val isWindows = org.gradle.internal.os.OperatingSystem.current().isWindows
        val ext = if (isWindows) ".cmd" else ""
        val exeExt = if (isWindows) ".exe" else ""

        val prebuiltDir = File(ndkDir, "toolchains/llvm/prebuilt")
        val hostDir = prebuiltDir.listFiles()?.firstOrNull { it.isDirectory }
            ?: throw GradleException("LLVM prebuilt directory not found in NDK at $prebuiltDir")
        val binDir = File(hostDir, "bin")
        val apiLevel = "35"

        for ((rustTarget, androidAbi) in targets) {
            println("Building Rust core for $rustTarget ($androidAbi) using NDK at $ndkDir...")

            val clangPrefix = when (rustTarget) {
                "aarch64-linux-android" -> "aarch64-linux-android"
                "x86_64-linux-android" -> "x86_64-linux-android"
                else -> rustTarget
            }
            val clang = File(binDir, "$clangPrefix$apiLevel-clang$ext").absolutePath
            val clangxx = File(binDir, "$clangPrefix$apiLevel-clang++$ext").absolutePath
            val ar = File(binDir, "llvm-ar$exeExt").absolutePath

            val upperTarget = rustTarget.replace("-", "_").uppercase()
            val envTarget = rustTarget.replace("-", "_")

            execOperations.exec {
                workingDir = rootDir
                environment("CARGO_TARGET_${upperTarget}_LINKER", clang)
                environment("CARGO_TARGET_${upperTarget}_AR", ar)
                environment("CC_$envTarget", clang)
                environment("CXX_$envTarget", clangxx)
                environment("AR_$envTarget", ar)
                environment("RUSTFLAGS", "-C link-arg=-lc++_shared -C link-arg=-llog")
                commandLine("cargo", "build", "--package", "voice-to-text-core", "--target", rustTarget, "--release")
            }.assertNormalExitValue()

            val releaseSo = File(rootDir, "target/$rustTarget/release/libvoice_to_text_core.so")
            val debugSo = File(rootDir, "target/$rustTarget/debug/libvoice_to_text_core.so")
            val sourceSo = if (releaseSo.exists()) releaseSo else debugSo
            val destDir = File(project.projectDir, "src/main/jniLibs/$androidAbi")
            destDir.mkdirs()
            val destSo = File(destDir, "libvoice_to_text_core.so")
            if (sourceSo.exists()) {
                sourceSo.copyTo(destSo, overwrite = true)
                println("Copied $sourceSo -> $destSo")
            } else {
                throw GradleException("Built library not found at $releaseSo or $debugSo")
            }

            val libcxxSource = File(hostDir, "sysroot/usr/lib/$rustTarget/libc++_shared.so")
            if (libcxxSource.exists()) {
                val libcxxDest = File(destDir, "libc++_shared.so")
                libcxxSource.copyTo(libcxxDest, overwrite = true)
                println("Copied $libcxxSource -> $libcxxDest")
            }
        }
    }
}

tasks.register<CargoBuildTask>("cargoBuild") {
    group = "build"
    description = "Compiles Rust voice-to-text-core shared library for Android ABIs and copies .so files into src/main/jniLibs."
}

tasks.matching { it.name.startsWith("merge") && it.name.endsWith("JniLibFolders") }.configureEach {
    dependsOn("cargoBuild")
}

