fun main() {
    val ok = runCatching { 5 }.getOrThrow()
    println(ok)
    val s = runCatching { "s" }
    println(s.getOrDefault("t"))
}
