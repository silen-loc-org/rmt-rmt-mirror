import java.io.PrintWriter
import java.io.StringWriter

fun trace(e: Throwable): String {
    if (e !is Exception) throw e
    val text = StringWriter().apply {
        e.printStackTrace(PrintWriter(this))
    }.toString()
    return text.trim()
}

fun plain(): Int {
    val text = StringWriter().toString()
    return text.length
}

fun main() {
    println(trace(Exception("x")).length > 0)
    println(plain())
}
