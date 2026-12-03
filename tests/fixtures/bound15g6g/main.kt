import java.io.Closeable
import java.io.StringReader

fun <T : AutoCloseable?> T.describe(): String = "auto"

fun <T : Closeable?> T.describe(): String = "closeable"

fun main() {
    println(StringReader("x").describe())
    val closeable: Closeable = StringReader("y")
    println(closeable.describe())
}
