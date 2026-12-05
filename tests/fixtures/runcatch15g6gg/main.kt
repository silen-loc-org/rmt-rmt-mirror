fun load(): Int = error("x")

fun main() {
    println(runCatching { load() }.isFailure)
}
