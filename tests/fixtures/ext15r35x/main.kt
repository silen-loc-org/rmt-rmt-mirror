class Uri(val scheme: String, val port: Int?)

fun Uri.same(other: Uri): Boolean = scheme == other.scheme

fun main() {
    println(Uri("http", null).same(Uri("http", 80)))
}
