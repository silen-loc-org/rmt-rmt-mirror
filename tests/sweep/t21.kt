import java.io.StringReader
fun main() { val n = StringReader("hello").use { it.read() }; println(n) }
