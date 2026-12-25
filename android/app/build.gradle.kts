import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("org.jetbrains.kotlin.plugin.compose")
}

// A versão do app Android, em android/gradle.properties. Não segue a do Windows.
val callVersion = Regex("(\\d+)\\.(\\d+)\\.(\\d+)")
    .matchEntire(providers.gradleProperty("callVersao").get())!!

// -PcallUrl=http://10.0.2.2:3000 aponta o app para um servidor de desenvolvimento.
val callUrl = providers.gradleProperty("callUrl").getOrElse("https://callserver.com.br")

// A chave definitiva (um .p12) e a senha dela, que só o release-android.yml tem.
val chave = providers.environmentVariable("CALL_ANDROID_CHAVE").orNull
val senha = providers.environmentVariable("CALL_ANDROID_SENHA").orNull

// Onde o app procura versão nova. Um APK com a chave de teste não procura: o Android recusaria a
// atualização, que vem assinada com a outra. -PupdateUrl aponta para um arquivo de teste.
val updateUrl = providers.gradleProperty("updateUrl").orNull ?: chave?.let {
    "https://github.com/ncfcj/call/releases/download/android/android.json"
}

android {
    namespace = "br.com.callserver.app"
    compileSdk = 36
    defaultConfig {
        // Não dá para trocar depois de publicado.
        applicationId = "br.com.callserver.app"
        minSdk = 29
        // 36 de propósito: com 37 o Android bloqueia a rede local (spec, "Na rede de casa").
        targetSdk = 36
        val (major, minor, patch) = callVersion.destructured
        versionCode = major.toInt() * 1_000_000 + minor.toInt() * 1_000 + patch.toInt()
        versionName = "$major.$minor.$patch"
        // Só o que o miolo.sh compilou: a biblioteca do JNA traz todas, e o app instalaria num
        // aparelho de 32 bits para fechar na abertura.
        ndk { abiFilters += file("src/main/jniLibs").list().orEmpty() }
        // Sem a chave definitiva, um app à parte: instala ao lado do da release, que tem outra
        // assinatura, em vez de obrigar a apagá-lo.
        if (chave == null) applicationIdSuffix = ".teste"
        manifestPlaceholders["nome"] = if (chave == null) "Call teste" else "Call"
        buildConfigField("String", "CALL_URL", "\"$callUrl\"")
        buildConfigField("String", "UPDATE_URL", updateUrl?.let { "\"$it\"" } ?: "null")
    }
    signingConfigs {
        if (chave != null) {
            create("definitiva") {
                storeFile = file(chave)
                storeType = "PKCS12"
                storePassword = senha
                keyAlias = "call"
                keyPassword = senha
            }
        }
    }
    buildTypes {
        release {
            // Um terço do tamanho, e as telas abrem mais rápido.
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "regras.pro")
            signingConfig = signingConfigs.getByName(if (chave != null) "definitiva" else "debug")
        }
    }
    buildFeatures {
        buildConfig = true
        compose = true
    }
    // O Kotlin gerado pelo miolo.sh.
    sourceSets["main"].java.srcDir("src/main/miolo")
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    lint {
        warningsAsErrors = true
        // Avisam de versão nova: quebrariam o CI sem ninguém ter mudado nada.
        disable += setOf(
            "AndroidGradlePluginVersion", "GradleDependency", "NewerVersionAvailable", "OldTargetApi",
        )
        // O app é para celular; x86_64 só entra ao montar para o emulador.
        disable += "ChromeOsAbiSupport"
    }
    testOptions {
        unitTests {
            isIncludeAndroidResources = true
            all {
                it.systemProperty("jna.library.path", file("miolo-pc").path)
                it.systemProperty("robolectric.graphicsMode", "NATIVE")
                it.maxHeapSize = "2g"
                // O limpador do Android, simulado no PC, usa esta parte interna do Java.
                it.jvmArgs("--add-exports=java.base/jdk.internal.ref=ALL-UNNAMED")
            }
        }
    }
}

kotlin {
    compilerOptions {
        jvmTarget = JvmTarget.JVM_17
    }
}

dependencies {
    implementation(platform("androidx.compose:compose-bom:2025.12.00"))
    implementation("androidx.compose.material3:material3")
    implementation("androidx.activity:activity-compose:1.12.4")
    // A chamada como o sistema a conhece: fone, carro, relógio e a ligação da operadora.
    implementation("androidx.core:core-telecom:1.1.0")
    val camera = "1.6.2"
    implementation("androidx.camera:camera-core:$camera")
    implementation("androidx.camera:camera-camera2:$camera")
    implementation("androidx.camera:camera-lifecycle:$camera")
    implementation("androidx.lifecycle:lifecycle-process:2.10.0")
    implementation("androidx.lifecycle:lifecycle-runtime-compose:2.10.0")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.10.2")
    // O UniFFI chama o Rust por ele.
    implementation("net.java.dev.jna:jna:5.19.1@aar")

    testImplementation(platform("androidx.compose:compose-bom:2025.12.00"))
    testImplementation("androidx.compose.ui:ui-test-junit4")
    testImplementation("junit:junit:4.13.2")
    testImplementation("net.java.dev.jna:jna:5.19.1")
    testImplementation("org.robolectric:robolectric:4.16")
    debugImplementation("androidx.compose.ui:ui-test-manifest")
}
