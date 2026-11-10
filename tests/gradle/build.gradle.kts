plugins {
    kotlin("jvm") version "2.4.21"
    id("dev.rmt")
}

// rmt emits class files for JVM target 1.8, the default of kotlinc 2.4.
java {
    sourceCompatibility = JavaVersion.VERSION_1_8
    targetCompatibility = JavaVersion.VERSION_1_8
}

kotlin {
    compilerOptions {
        jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_1_8)
    }
}

repositories {
    mavenCentral()
}
