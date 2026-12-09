import com.sun.net.httpserver.Headers
fun q1(h: Headers) = h.toList().flatMap { (k, v) -> v.map { k to it } }
fun q2(h: Headers) = h.toList().map { (k, v) -> v.size }
fun q3(h: Headers) = h.values.map { v -> v.map { it } }
fun q4(h: Headers) = h.toList().map { p -> p.second.map { it } }

fun main() {
    val h = Headers()
    h.add("a", "1")
    println(q1(h) + q2(h) + q3(h) + q4(h))
}
