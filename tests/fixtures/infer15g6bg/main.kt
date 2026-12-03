import java.io.PrintWriter
import java.io.StringWriter

internal fun Throwable.asString() = StringWriter().use { output ->
    PrintWriter(output).use { printer -> printStackTrace(printer); output.toString() }
}

internal fun Throwable.oneLine() = StringWriter().use { output -> output.write(message ?: ""); output.toString() }

fun main() {
    println(Exception("x").asString().length > 0)
    println(Exception("y").oneLine())
}
