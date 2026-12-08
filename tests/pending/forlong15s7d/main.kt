import java.io.ByteArrayInputStream
import java.io.InputStream

class H {
    fun f(headers: List<Pair<String, String?>>, out: MutableList<Pair<String, String>>, body: InputStream) {
        headers.forEach { (key, value) -> out.add(key to (value ?: "")) }
        body.use { input -> input.available().toLong() }
    }
}

fun main() {
    H().f(listOf("a" to null), mutableListOf(), ByteArrayInputStream(ByteArray(1)))
}
