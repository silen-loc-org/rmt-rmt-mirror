package dev.rmt

import org.gradle.api.Plugin
import org.gradle.api.Project

/**
 * Replaces the kotlinc run of `compileKotlin` with rmt. The rmt task writes the same directory that
 * `compileKotlin` writes, so the jar and the other tasks see no difference. Set `-Prmt.kotlinc` to
 * keep kotlinc, which is how the oracle script builds the reference output.
 */
class RmtPlugin : Plugin<Project> {
    override fun apply(project: Project) {
        project.plugins.withId("org.jetbrains.kotlin.jvm") {
            if (project.providers.gradleProperty("rmt.kotlinc").isPresent) {
                return@withId
            }
            val binary = project.providers.gradleProperty("rmt.binary")
                .orElse(project.rootDir.resolve("../../target/release/rmt").canonicalPath)
            val compileClasspath = project.configurations.named("compileClasspath")
            val rmt = project.tasks.register("rmtCompileKotlin", RmtCompile::class.java) { task ->
                task.sources.from(project.fileTree(project.file("src/main/kotlin")))
                task.moduleName.set(project.name)
                task.binary.set(binary)
                task.stdlib.set(project.layout.file(compileClasspath.map { classpath ->
                    classpath.files.single { it.name.matches(Regex("kotlin-stdlib-\\d[\\d.]*\\.jar")) }
                }))
                task.destination.set(project.layout.buildDirectory.dir("classes/kotlin/main"))
            }
            project.tasks.named("compileKotlin") { task ->
                task.enabled = false
                task.dependsOn(rmt)
            }
        }
    }
}
