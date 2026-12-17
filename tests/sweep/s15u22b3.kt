fun pick(c: Boolean) = runCatching { if (c) 1 else error("no") }

fun main() {
    println(pick(true).getOrNull())
    println(pick(false).isFailure)
    val r = runCatching { if (args().size > 3) 2 else error("short") }
    println(r.exceptionOrNull()?.message)
}

fun args(): List<String> = listOf("a")
