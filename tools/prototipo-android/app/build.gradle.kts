plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

android {
    namespace = "br.com.callserver.prototipo"
    compileSdk = 36
    defaultConfig {
        // Outro identificador: o do app de verdade (br.com.callserver.app) fica reservado.
        applicationId = "br.com.callserver.prototipo"
        minSdk = 29
        targetSdk = 36
        versionCode = 1
        versionName = "0.1"
    }
    buildTypes {
        release {
            // Descartável: a chave de depuração basta, e nunca assina o app de verdade.
            signingConfig = signingConfigs.getByName("debug")
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}

kotlin { compilerOptions { jvmTarget = org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17 } }
