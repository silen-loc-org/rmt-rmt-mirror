import java.io.InputStream
import java.io.OutputStream

fun a(h: List<Pair<String, String?>>, out: MutableList<String>) {
    h.forEach { (key, value) -> out.add(key + (value ?: "")) }
}

fun b(h: List<Pair<String, String?>>, out: MutableList<String>, s: InputStream, o: OutputStream) {
    h.forEach { (key, value) -> out.add(key + (value ?: "")) }
    s.use { input -> o.use { input.copyTo(it) } }
}

fun c(h: List<Pair<String, String?>>, out: MutableList<String>, s: InputStream) {
    h.forEach { (key, value) -> out.add(key + (value ?: "")) }
    s.use { input -> input.read() }
}
