import java.io.InputStream

class H {
    fun f(headers: List<Pair<String, String?>>, out: MutableList<Pair<String, String>>, body: InputStream) {
        body.use { input -> input.available().toLong() }
        headers.forEach { (key, value) -> out.add(key to (value ?: "")) }
    }
}
