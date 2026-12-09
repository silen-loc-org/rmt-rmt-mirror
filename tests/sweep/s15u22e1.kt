fun main() {
    val r = runCatching { "x".toInt() }
    println(r.isFailure)
    val s = runCatching { "7".toInt() }
    println(s.isSuccess)
}
