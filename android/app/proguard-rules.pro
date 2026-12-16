# Pertahankan seluruh metode native JNI & kelas model kotlinx.serialization
-keep class id.banksal.player.core.BanksalNativeBridge {
    native <methods>;
}
-keepattributes *Annotation*, InnerClasses
-dontnote kotlinx.serialization.AnnotationsKt
-keepclassmembers class kotlinx.serialization.json.** {
    *** Companion;
}
-keepclasseswithmembers class kotlinx.serialization.json.** {
    kotlinx.serialization.KSerializer serializer(...);
}
-keep,includedescriptorclasses class id.banksal.player.core.**$$serializer { *; }
-keepclassmembers class id.banksal.player.core.** {
    *** Companion;
}
-keepclasseswithmembers class id.banksal.player.core.** {
    kotlinx.serialization.KSerializer serializer(...);
}
