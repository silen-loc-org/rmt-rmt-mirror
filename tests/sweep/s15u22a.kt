fun main() {
    val r = runCatching { "x".toInt() }
    println(r.isFailure)
    println(r.getOrDefault(7))
}
