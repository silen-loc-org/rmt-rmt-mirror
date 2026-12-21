fun main() {
    val x = runCatching { 1 }.getOrThrow()
    println(x)
    listOf("c").forEach { s -> println(runCatching { 1 }.getOrElse { 0 }) }
}
