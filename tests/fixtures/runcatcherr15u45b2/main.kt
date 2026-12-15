fun thrower() {
    val r = runCatching { throw IllegalStateException("no") }
    println(r.isFailure)
}

fun main() {
    val bad = runCatching { error("no") }
    println(bad.isFailure)
    thrower()
}
