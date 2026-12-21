import java.io.ByteArrayOutputStream
import java.util.Properties
import javax.inject.Inject
import org.gradle.process.ExecOperations

plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.compose)
}

// The Rust half of the app: the `procraft-core` crate (crates/core) in the ProCraft cargo
// workspace, one folder up.
val cargoWorkspaceDir: File = rootDir.parentFile
val rustAbis: List<String> =
    providers.gradleProperty("procraft.abis").getOrElse("arm64-v8a,x86_64").split(',').map { it.trim() }.filter { it.isNotEmpty() }
val minApi = 26

// The app's version: gradle.properties' procraft.version, or the version tag's when the release
// workflow builds a release or a nightly. The version code follows from it (0.0.1-beta → 101,
// 0.0.1-beta.2 → 102, 0.0.1 → 199, 0.1.0-beta → 10001), so a pre-release comes before its release
// and every release before the next version's pre-releases; times ten plus the ABI of a one-ABI
// build (armeabi-v7a 1, arm64-v8a 2, x86_64 3; 0 for several), so each APK of a release has its
// own code. A nightly (<version>-nightly.<YYYYMMDD>.<n>) is named in full, so About and the log say
// which build runs, but keeps its version's code: Android installs an APK over one with the same
// code, so a nightly goes over the release it was built from (and that release back over it), and
// the next release's higher code over it. The core's library is built with the same name
// (PROCRAFT_APP_VERSION).
val appVersion: String = providers.gradleProperty("procraft.version").get()
val appVersionCode: Int = versionCodeOf(appVersion, "procraft.version", "procraft.versionCode")

// The personal edition (fullzh) carries that day's extra number after the date
// (0.0.9.2026.12.21.1-beta); the public edition and the interface show the plain
// date form above. Falls back to the plain form when no personal version is set.
val personalVersion: String = providers.gradleProperty("procraft.personalVersion").getOrElse(appVersion)
val personalVersionCode: Int =
    versionCodeOf(personalVersion, "procraft.personalVersion", "procraft.personalVersionCode")

// ProCraft Pocket, the same app under its own app ID, starting on the phone interface: its version
// and code are numbered the same way, from ../pocket/android/version.properties or -Ppocket.version
val pocketVersions = Properties().apply { file("../../pocket/android/version.properties").reader().use { load(it) } }
fun pocketProperty(name: String): String? = providers.gradleProperty(name).orNull ?: pocketVersions.getProperty(name)
val pocketVersion: String = requireNotNull(pocketProperty("pocket.version"))
val pocketVersionCode: Int = versionCodeOf(pocketVersion, "pocket.version", "pocket.versionCode", pocketProperty("pocket.versionCode"))

fun versionCodeOf(
    appVersion: String,
    versionName: String,
    codeName: String,
    listedCode: String? = providers.gradleProperty(codeName).orNull,
): Int = run {
    val released = appVersion.replace(Regex("""-nightly\.\d{8}\.[1-9]\d*$"""), "")
        .replace(Regex("""\+psc\.[1-9]\d*$"""), "")
    // qun's fork numbering (2026-12-20): <official version>.<build>-beta while it settles
    // (0.0.9.051-beta), the build counting up; once stable the beta drops and the three
    // digits fold to one (0.0.9.1), and an official release moves the head (0.1.0.001-beta).
    // The code keeps every step installable over the last: beta builds count as they are,
    // a folded release digit counts past them (0.0.9.1 over 0.0.9.051-beta).
    // qun's date numbering (2026-12-21, corrected the same day): the official head
    // stays, and the date takes the fork build number's place after it
    // (0.0.9.2026.12.21-beta, the public edition); further personal builds that day
    // add a number after the date (0.0.9.2026.12.21.1-beta, .2, ...), and the next
    // day is its date again. The code is the date itself (the head moves only with
    // an official release, always on a later day), shifted one slot up from the
    // short-lived date-only form (2026.12.21, code ...102) so this form installs
    // over it the same day: the plain date takes slot 1, .1 slot 2, ... .9 slot 10,
    // still under the next day's plain date.
    val date = Regex("""(\d+)\.(\d+)\.(\d+)\.(\d{4})\.(\d{2})\.(\d{2})(?:\.(\d+))?(-beta)?""")
        .matchEntire(released)
    if (date != null) {
        val minor = date.groupValues[2].toInt()
        val patch = date.groupValues[3].toInt()
        val (year, month, day) = date.groupValues.subList(4, 7).map { it.toInt() }
        val extra = date.groupValues[7].toIntOrNull() ?: 0
        require(minor < 100 && patch < 100 && month in 1..12 && day in 1..31 && extra in 0..9) {
            "$versionName $appVersion: a date version is <official>.YYYY.MM.DD, with .1 to .9 after it"
        }
        val abi = when (rustAbis.singleOrNull()) {
            "armeabi-v7a" -> 1
            "arm64-v8a" -> 2
            "x86_64" -> 3
            else -> 0
        }
        val code = (year * 10000 + month * 100 + day) * 100 + (extra + 1) * 10 + abi
        listedCode?.let { listed ->
            require(listed.trim().toIntOrNull() == code / 10) {
                "$codeName=$listed, but version $appVersion's is ${code / 10} (set both before tagging)"
            }
        }
        return@run code
    }
    val fork = Regex("""(\d+)\.(\d+)\.(\d+)\.(\d+)(-beta)?""").matchEntire(released)
    val base = if (fork != null) {
        val (major, minor, patch, build) = fork.groupValues.subList(1, 5).map { it.toInt() }
        val beta = fork.groupValues[5].isNotEmpty()
        require(minor < 100 && patch < 100 && build in 1..999) {
            "$versionName $appVersion: minor and patch must be under 100, and the build 1 to 999"
        }
        ((major * 100 + minor) * 100 + patch) * 10000 + if (beta) build else 1000 + build * 100
    } else {
        val m = requireNotNull(Regex("""(\d+)\.(\d+)\.(\d+)(-[0-9A-Za-z-]+?(\.(\d+))?)?""").matchEntire(released)) {
            "$versionName $appVersion is not a version like 1.2.3, 1.2.3-beta, 1.2.3-beta.4, 1.2.3.051-beta or 0.0.9.2026.12.21-beta"
        }
        val (major, minor, patch) = m.groupValues.subList(1, 4).map { it.toInt() }
        val pre = if (m.groupValues[4].isEmpty()) null else m.groupValues[6].toIntOrNull() ?: 1
        require(minor < 100 && patch < 100 && (pre ?: 1) in 1..98) {
            "$versionName $appVersion: minor and patch must be under 100, and a pre-release's number 1 to 98"
        }
        ((major * 100 + minor) * 100 + patch) * 100 + (pre ?: 99)
    }
    listedCode?.let { listed ->
        require(listed.trim().toIntOrNull() == base) {
            "$codeName=$listed, but version $appVersion's is $base (set both before tagging)"
        }
    }
    val abi = when (rustAbis.singleOrNull()) {
        "armeabi-v7a" -> 1
        "arm64-v8a" -> 2
        "x86_64" -> 3
        else -> 0
    }
    base * 10 + abi
}

// The release key, when the build is given one (the release workflow passes it from the
// repository's secrets). Without one a release build is signed with the debug key: it installs,
// but it can't update a published release; or, with -Pprocraft.unsigned=true, not signed at all.
//
// qun's zh fork: NEVER sign a deliverable with the throwaway debug key (it is regenerated per
// build environment, so every APK ends up with a different certificate and cannot update the
// installed app). The persistent fork keystore lives at <repo>/signing/procraft-zh.keystore
// (password in signing/keystore-password.txt, alias procraft-zh) and is used by default when
// present; the PROCRAFT_* environment variables still override it.
val forkKeystore = rootProject.file("../signing/procraft-zh.keystore")
val forkKeystorePassword: String? =
    rootProject.file("../signing/keystore-password.txt").takeIf { it.isFile }
        ?.readText()?.trim()?.takeIf { it.isNotEmpty() }
val releaseKeystore: String? = providers.environmentVariable("PROCRAFT_KEYSTORE").orNull
    ?: forkKeystore.takeIf { it.isFile }?.absolutePath
val unsignedRelease: Boolean = providers.gradleProperty("procraft.unsigned").orNull == "true"

/** rustup's `cargo` (Android Studio may not see rustup's PATH), else `cargo` from PATH; `CARGO` overrides. */
val cargoExecutable: String = run {
    val exe = if (System.getProperty("os.name").lowercase().startsWith("windows")) "cargo.exe" else "cargo"
    val rustup = File(System.getProperty("user.home"), ".cargo/bin/$exe")
    providers.environmentVariable("CARGO").orNull ?: if (rustup.isFile) rustup.absolutePath else exe
}

/** Builds `libprocraft_core.so` (release profile) for each ABI with cargo-ndk. */
abstract class CargoNdkBuild : DefaultTask() {
    @get:Inject abstract val execOperations: ExecOperations
    @get:Input abstract val cargo: Property<String>
    @get:Input abstract val workspaceDir: Property<String>
    @get:Input abstract val ndkDir: Property<String>
    @get:Input abstract val abis: ListProperty<String>
    @get:Input abstract val apiLevel: Property<Int>
    @get:Input abstract val appVersion: Property<String>
    @get:OutputDirectory abstract val outputDir: DirectoryProperty

    @TaskAction
    fun build() {
        val targets = abis.get().flatMap { listOf("-t", it) }
        val out = outputDir.get().asFile.absolutePath
        // the library mustn't hold the paths it was built in (panic locations name source files);
        // the standard library's source goes under the name rustc gives it without the rust-src
        // component (/rustc/<commit>/), as with it installed rustc names the local copy instead
        val cargoHome = System.getenv("CARGO_HOME")?.takeIf { it.isNotBlank() } ?: File(System.getProperty("user.home"), ".cargo").absolutePath
        val commit = rustc("-vV").lineSequence().first { it.startsWith("commit-hash:") }.substringAfter(':').trim()
        val stdSource = File(rustc("--print", "sysroot"), "lib/rustlib/src/rust").absolutePath
        val remap = listOf(
            "--remap-path-prefix=${File(workspaceDir.get()).absolutePath}=/procraft",
            "--remap-path-prefix=$cargoHome=/cargo",
            "--remap-path-prefix=$stdSource=/rustc/$commit/",
        )
        execOperations.exec {
            workingDir(workspaceDir.get())
            environment("ANDROID_NDK_HOME", ndkDir.get())
            environment("PROCRAFT_APP_VERSION", appVersion.get())
            environment("CARGO_ENCODED_RUSTFLAGS", remap.joinToString("\u001f"))
            // never incremental: it splits the code differently, and the library would differ from a release's
            environment("CARGO_INCREMENTAL", "0")
            // from Cargo.lock as it is: a build of the same commit elsewhere (F-Droid's) comes out the same
            commandLine(
                listOf(cargo.get(), "ndk") + targets +
                    listOf("--platform", apiLevel.get().toString(), "-o", out, "build", "--release", "--locked", "-p", "procraft-core", "--lib"),
            )
        }
        // only the app's library ships (cargo-ndk copies any other shared library cargo left)
        File(out).walk().filter { it.isFile && it.name != "libprocraft_core.so" }.forEach { it.delete() }
    }

    /** What `rustc` prints for `args`, run where cargo runs it (the same toolchain). */
    private fun rustc(vararg args: String): String {
        val cargoFile = File(cargo.get())
        val rustc = if (cargoFile.isAbsolute) cargoFile.resolveSibling(cargoFile.name.replace("cargo", "rustc")).path else "rustc"
        val printed = ByteArrayOutputStream()
        execOperations.exec {
            workingDir(workspaceDir.get())
            commandLine(listOf(rustc) + args)
            standardOutput = printed
        }
        return printed.toString().trim()
    }
}

/** Copies the phone interface's own package (not the stand-ins it keeps for the app's classes) for the app to compile. */
abstract class PocketSources : DefaultTask() {
    @get:Inject abstract val files: FileSystemOperations
    @get:InputDirectory @get:PathSensitive(PathSensitivity.RELATIVE) abstract val from: DirectoryProperty
    @get:OutputDirectory abstract val outputDir: DirectoryProperty

    @TaskAction
    fun copy() {
        files.sync {
            from(this@PocketSources.from) { include("io/github/artcraftandroid/procraftpocket/**") }
            into(outputDir)
        }
    }
}

/** Generates the Kotlin bindings from the library cargo built (UniFFI library mode). */
abstract class UniffiBindgen : DefaultTask() {
    @get:Inject abstract val execOperations: ExecOperations
    @get:Input abstract val cargo: Property<String>
    @get:Input abstract val workspaceDir: Property<String>
    @get:InputFile @get:PathSensitive(PathSensitivity.NONE) abstract val library: RegularFileProperty
    @get:OutputDirectory abstract val outputDir: DirectoryProperty

    @TaskAction
    fun generate() {
        val out = outputDir.get().asFile
        out.deleteRecursively()
        out.mkdirs()
        execOperations.exec {
            workingDir(workspaceDir.get())
            commandLine(
                cargo.get(), "run", "--quiet", "--locked", "-p", "procraft-bindgen", "--",
                "generate", library.get().asFile.absolutePath, "--language", "kotlin", "--out-dir", out.absolutePath, "--no-format",
            )
        }
    }
}

android {
    namespace = "io.github.artcraftandroid.procraft"
    compileSdk = 37
    sourceSets["main"].res.directories.add("src/main/locale-res")
    ndkVersion = "29.0.14206865"

    defaultConfig {
        applicationId = "io.github.artcraftandroid.procraft"
        minSdk = minApi
        targetSdk = 36
        versionCode = appVersionCode
        versionName = appVersion
        ndk { abiFilters.addAll(rustAbis) }
    }

    // Both downloads carry both interfaces (the full one and the phone's, Pocket), from one source:
    // they differ in app ID, name, icon, version and the interface a first start shows
    // (bool/phone_interface_first, src/pocket/res)
    flavorDimensions += "edition"
    productFlavors {
        create("full") {
            dimension = "edition"
            isDefault = true
        }
        create("pocket") {
            dimension = "edition"
            applicationId = "io.github.artcraftandroid.procraftpocket"
            versionCode = pocketVersionCode
            versionName = pocketVersion
        }
        // the Chinese localisation, coexisting with the official app under its own app ID;
        // the personal edition, its version carrying that day's extra number
        create("fullzh") {
            dimension = "edition"
            applicationIdSuffix = ".zh"
            versionCode = personalVersionCode
            versionName = personalVersion
        }
        // the public edition: same features and ProShop theme, Simplified Chinese by
        // default, none of the personal edition's preset choices, its own app ID so it
        // installs beside the personal edition for testing
        create("fullpublic") {
            dimension = "edition"
            applicationIdSuffix = ".public"
        }
    }
    // the phone interface's screens (../pocket/android/ui), compiled here with the app rather than
    // as their module: that module compiles its own copies of the app's helpers and the core's
    // bindings, which would be in the app twice. Its code comes in by its package (pocketSources
    // below: not its stand-ins for the app's own classes), its resources as they are.
    sourceSets.getByName("main") {
        res.srcDir("../../pocket/android/ui/src/main/res")
    }

    signingConfigs {
        if (releaseKeystore != null) {
            create("release") {
                storeFile = file(releaseKeystore)
                storePassword = providers.environmentVariable("PROCRAFT_KEYSTORE_PASSWORD").orNull
                    ?: forkKeystorePassword
                keyAlias = providers.environmentVariable("PROCRAFT_KEY_ALIAS").orNull ?: "procraft-zh"
                keyPassword = providers.environmentVariable("PROCRAFT_KEY_PASSWORD").orNull
                    ?: forkKeystorePassword
            }
        }
    }

    buildTypes {
        debug {
            applicationIdSuffix = ".debug"
        }
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            signingConfig = if (unsignedRelease) null else signingConfigs.findByName("release") ?: signingConfigs.getByName("debug")
            vcsInfo { include = false }
        }
    }
    dependenciesInfo {
        includeInApk = false
        includeInBundle = false
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    buildFeatures {
        compose = true
    }
    // Robolectric's Android for the Compose touch tests
    testOptions {
        unitTests.isIncludeAndroidResources = true
    }
}

abstract class LocalizedResources : DefaultTask() {
    @get:OutputDirectory
    abstract val outputDir: DirectoryProperty

    @TaskAction
    fun writeResources() {
        outputDir.file("xml/procraft_locales.xml").get().asFile.delete()
        writeWidgetStrings("ar", "آخر عمل فني", "يفتح ProShop على آخر عمل فني عدّلته.")
        writeWidgetStrings(
            "bn",
            "সাম্প্রতিক শিল্পকর্ম",
            "শেষ যে শিল্পকর্মে কাজ করেছিলেন, ProShop সেটি খুলবে।"
        )
        writeWidgetStrings(
            "pt-rBR",
            "Arte recente",
            "Abre o ProShop na última arte em que você trabalhou."
        )
        writeWidgetStrings("de", "Letztes Bild", "Öffnet das zuletzt bearbeitete Bild in ProShop.")
        writeWidgetStrings("es", "Última obra", "Abre en ProShop la última obra que editaste.")
        for (qualifier in listOf("tl", "b+fil")) {
            writeWidgetStrings(qualifier, "Huling gawa", "Binubuksan sa ProShop ang huling gawang in-edit mo.")
        }
        writeWidgetStrings(
            "fr",
            "Dernière création",
            "Ouvre dans ProShop la dernière création sur laquelle vous avez travaillé."
        )
        writeWidgetStrings("hi", "पिछली कलाकृति", "ProShop में पिछली बार संपादित की गई कलाकृति खोलता है।")
        // Older Android versions look for Indonesian resources under "in".
        for (qualifier in listOf("in", "b+id")) {
            writeWidgetStrings(qualifier, "Karya terakhir", "Membuka karya yang terakhir Anda kerjakan di ProShop.")
        }
        writeWidgetStrings("it", "Ultima opera", "Apre in ProShop l\\'ultima opera su cui hai lavorato.")
        writeWidgetStrings("ja", "最近の作品", "ProShopで最後に編集した作品を開きます。")
        writeWidgetStrings("ko", "최근 작품", "ProShop에서 마지막으로 편집한 작품을 엽니다.")
        writeWidgetStrings("mr", "शेवटची कलाकृती", "ProShop मध्ये तुम्ही शेवटी संपादित केलेली कलाकृती उघडते.")
        writeWidgetStrings("ms", "Karya terakhir", "Membuka karya yang kali terakhir anda sunting dalam ProShop.")
        writeWidgetStrings("b+pa+Guru", "ਆਖਰੀ ਰਚਨਾ", "ProShop ਵਿੱਚ ਪਿਛਲੀ ਵਾਰ ਸੋਧੀ ਰਚਨਾ ਖੋਲ੍ਹਦਾ ਹੈ।")
        writeWidgetStrings("pl", "Ostatnia praca", "Otwiera ostatnią edytowaną pracę w ProShop.")
        writeWidgetStrings("ru", "Последняя работа", "Открывает в ProShop работу, которую вы редактировали последней.")
        writeWidgetStrings("sw", "Mchoro wa mwisho", "Hufungua ProShop kwenye mchoro uliohariri mara ya mwisho.")
        writeWidgetStrings("ta", "அண்மைய படைப்பு", "ProShop இல் கடைசியாகத் திருத்திய படைப்பைத் திறக்கும்.")
        writeWidgetStrings("te", "ఇటీవలి చిత్రం", "మీరు చివరిగా సవరించిన చిత్రాన్ని ProShopలో తెరుస్తుంది.")
        writeWidgetStrings("th", "ผลงานล่าสุด", "เปิดผลงานที่คุณแก้ไขล่าสุดใน ProShop")
        writeWidgetStrings("tr", "Son çalışma", "ProShop son düzenlediğiniz çalışmayı açar.")
        writeWidgetStrings("uk", "Остання робота", "Відкриває в ProShop роботу, яку ви редагували останньою.")
        writeWidgetStrings("ur", "حالیہ فن پارہ", "ProShop میں وہ فن پارہ کھولتا ہے جس پر آپ نے آخری بار کام کیا تھا۔")
        writeWidgetStrings("vi", "Tác phẩm gần đây", "Mở tác phẩm bạn chỉnh sửa gần nhất trong ProShop.")
        writeWidgetStrings("b+zh+Hans", "最近的作品", "打开 ProShop 中上次编辑的作品。")
        writeWidgetStrings("b+zh+Hant", "最近的作品", "在 ProShop 中開啟上次編輯的作品。")
    }

    private fun writeWidgetStrings(qualifier: String, name: String, description: String) {
        val strings = outputDir.file("values-$qualifier/strings.xml").get().asFile
        strings.parentFile.mkdirs()
        strings.writeText(
            """
            <?xml version="1.0" encoding="utf-8"?>
            <resources>
                <string name="widget_recent_name">$name</string>
                <string name="widget_recent_description">$description</string>
            </resources>
            """.trimIndent() + "\n"
        )
    }
}

androidComponents {
    onVariants { variant ->
        val name = variant.name.replaceFirstChar { it.uppercase() }
        // (the task's own appVersion hides the script's inside the block) ProCraft's version in both
        // editions: plugins say the oldest ProCraft they run on, and Pocket's own number, behind it,
        // had the library refuse the bundled ones. The personal edition's library likewise carries
        // the public date form (0.0.9.2026.12.21-beta), not its extra number that day, so the
        // version plugins and the interface see is the public one in both editions.
        val libraryVersion = appVersion
        val cargoBuild = tasks.register<CargoNdkBuild>("cargoBuild$name") {
            group = "rust"
            description = "Builds libprocraft_core.so for $rustAbis"
            cargo.set(cargoExecutable)
            workspaceDir.set(cargoWorkspaceDir.absolutePath)
            ndkDir.set(androidComponents.sdkComponents.ndkDirectory.map { it.asFile.absolutePath })
            abis.set(rustAbis)
            apiLevel.set(minApi)
            appVersion.set(libraryVersion)
            // cargo knows what changed
            outputs.upToDateWhen { false }
        }
        val bindgen = tasks.register<UniffiBindgen>("uniffiBindgen$name") {
            group = "rust"
            description = "Generates the Kotlin bindings of libprocraft_core.so"
            cargo.set(cargoExecutable)
            workspaceDir.set(cargoWorkspaceDir.absolutePath)
            library.set(cargoBuild.flatMap { it.outputDir.file("${rustAbis.first()}/libprocraft_core.so") })
        }
        val pocketSources = tasks.register<PocketSources>("pocketSources$name") {
            description = "Copies the phone interface's sources"
            from.set(rootProject.layout.projectDirectory.dir("../pocket/android/ui/src/main/java"))
        }
        variant.sources.java?.addGeneratedSourceDirectory(pocketSources, PocketSources::outputDir)
        variant.sources.jniLibs?.addGeneratedSourceDirectory(cargoBuild, CargoNdkBuild::outputDir)
        variant.sources.java?.addGeneratedSourceDirectory(bindgen, UniffiBindgen::outputDir)
        val localized = tasks.register<LocalizedResources>("localizedResources$name")
        variant.sources.res?.addGeneratedSourceDirectory(localized, LocalizedResources::outputDir)
    }
}

tasks.configureEach {
    if (name.contains("ArtProfile")) enabled = false
}

dependencies {
    implementation(libs.androidx.core.ktx)
    implementation(libs.androidx.activity.compose)
    // the settings page's Language row (AppLanguage.kt)
    implementation(libs.androidx.appcompat)
    implementation(libs.androidx.lifecycle.viewmodel.compose)
    // the phone interface follows the app coming to the front and going away
    implementation("androidx.lifecycle:lifecycle-runtime-compose:${libs.versions.lifecycle.get()}")
    implementation(platform(libs.androidx.compose.bom))
    implementation(libs.androidx.compose.ui)
    implementation(libs.androidx.compose.material3)
    implementation(libs.androidx.input.motionprediction)
    implementation(libs.androidx.webkit)
    implementation(libs.jna) { artifact { type = "aar" } }
    testImplementation(libs.junit)
    testImplementation(platform(libs.androidx.compose.bom))
    testImplementation(libs.androidx.compose.ui.test.junit4)
    testImplementation(libs.robolectric)
}
