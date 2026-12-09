fun main() {
    val r = runCatching { 5 }
    println(r.isFailure)
    val d = r.getOrDefault(7)
    println(d)
    val ok = runCatching { 5 }.getOrThrow()
    println(ok)
}
