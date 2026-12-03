import java.io.ByteArrayOutputStream
import java.io.StringReader

fun mark(text: String) {
    StringReader(text).use { it.mark(1) }
}

fun write(text: String): Int = ByteArrayOutputStream().run {
    write(text.length)
    size()
}

fun main() {
    mark("a")
    println(write("abc"))
}
