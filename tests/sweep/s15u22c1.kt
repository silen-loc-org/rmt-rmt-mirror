fun main() {
    val r = runCatching { 5 }
    println(r.getOrNull())
    val s = runCatching { "s" }
    println(s.getOrNull())
}
