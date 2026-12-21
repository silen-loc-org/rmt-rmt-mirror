fun main() {
    println(runCatching { 5.0 }.getOrThrow())
    println(runCatching { 5L }.getOrDefault(7L))
}
