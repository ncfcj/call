# O Rust e o JNA acham estas classes pelo nome.
-keep class uniffi.** { *; }
-keep class com.sun.jna.** { *; }
-keepclassmembers class * extends com.sun.jna.** { public *; }
# O JNA cita o AWT, que não existe no Android.
-dontwarn java.awt.**
# O nome das classes e as linhas nos erros. O código é público.
-dontobfuscate
