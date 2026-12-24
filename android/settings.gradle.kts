pluginManagement { repositories { google(); mavenCentral(); gradlePluginPortal() } }
// O espelho do Maven Central no Google vem antes: o de origem recusa (429) as máquinas do CI quando elas
// baixam demais, e continua atrás para o que o espelho não tiver.
dependencyResolutionManagement {
    repositories {
        google()
        maven("https://maven-central.storage-download.googleapis.com/maven2/")
        mavenCentral()
    }
}
rootProject.name = "call-android"
include(":app")
