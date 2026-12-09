fun main() {
    val bad = runCatching { error("no") }
    println(bad.isFailure)
}
