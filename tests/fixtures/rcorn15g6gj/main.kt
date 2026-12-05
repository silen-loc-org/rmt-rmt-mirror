enum class Kind { A, B }

fun String.kindOrNull(name: String) = runCatching { Kind.valueOf(name) }.getOrNull()

fun plain(name: String) = runCatching { Kind.valueOf(name) }.getOrNull()

fun main() {
    println("x".kindOrNull("A"))
    println(plain("C"))
}
