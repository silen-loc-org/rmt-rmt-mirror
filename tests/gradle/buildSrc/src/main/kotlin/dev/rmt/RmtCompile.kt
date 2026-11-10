package dev.rmt

import org.gradle.api.DefaultTask
import org.gradle.api.file.ConfigurableFileCollection
import org.gradle.api.file.DirectoryProperty
import org.gradle.api.file.RegularFileProperty
import org.gradle.api.provider.Property
import org.gradle.api.tasks.Input
import org.gradle.api.tasks.InputFile
import org.gradle.api.tasks.InputFiles
import org.gradle.api.tasks.OutputDirectory
import org.gradle.api.tasks.PathSensitive
import org.gradle.api.tasks.PathSensitivity
import org.gradle.api.tasks.TaskAction
import org.gradle.process.ExecOperations
import javax.inject.Inject

/** Compiles the Kotlin sources of a module with the rmt binary, as kotlinc would. */
abstract class RmtCompile @Inject constructor(private val execOperations: ExecOperations) : DefaultTask() {
    @get:InputFiles
    @get:PathSensitive(PathSensitivity.RELATIVE)
    abstract val sources: ConfigurableFileCollection

    @get:Input
    abstract val moduleName: Property<String>

    @get:Input
    abstract val binary: Property<String>

    @get:InputFile
    @get:PathSensitive(PathSensitivity.NONE)
    abstract val stdlib: RegularFileProperty

    @get:OutputDirectory
    abstract val destination: DirectoryProperty

    @TaskAction
    fun compile() {
        val output = destination.get().asFile
        output.deleteRecursively()
        val files = sources.files.filter { it.extension == "kt" }.sortedBy { it.path }
        execOperations.exec { spec ->
            spec.commandLine(listOf(binary.get()) + files.map { it.path } + listOf("-module-name", moduleName.get(), "-d", output.path))
            spec.environment("RMT_STDLIB", stdlib.get().asFile.path)
        }
    }
}
