fun main() {
    val r = runCatching { "x".toInt() }
    println(r.isFailure)
}
