// The pure core (WPM-D225): models, decoding, request building and the rules the screens show. No Android, network, clock,
// storage or UI dependency; tested on the build machine with no emulator.
import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    alias(libs.plugins.kotlin.jvm)
    alias(libs.plugins.kotlin.serialization)
    jacoco
}

jacoco { toolVersion = libs.versions.jacoco.get() }

java {
    sourceCompatibility = JavaVersion.VERSION_17
    targetCompatibility = JavaVersion.VERSION_17
}

kotlin {
    explicitApi()
    compilerOptions { jvmTarget.set(JvmTarget.JVM_17) }
}

dependencies {
    api(libs.kotlinx.serialization.json)
    testImplementation(libs.junit)
}

// The messages the service and both apps share (WPM-T794): the service answers with these files in a test of its own.
val contracts = rootDir.resolve("../workforce-planning-management-service-with-rust/tests/contracts/mobile")
tasks.test {
    inputs.dir(contracts).withPathSensitivity(PathSensitivity.RELATIVE)
    systemProperty("wpm.contracts", contracts.canonicalPath)
    finalizedBy(tasks.jacocoTestReport)
}
tasks.jacocoTestReport { reports.xml.required = true }
