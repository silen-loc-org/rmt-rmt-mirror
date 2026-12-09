class P(val priority: Double)

fun f(p: P): String = listOf(p).joinToString(", ") {
    "a" + it.priority
        .takeIf { priority -> priority < 1.0 }
        ?.let { priority -> "; q=$priority" }
        .orEmpty()
}

fun main() {
    println(f(P(0.5)))
}
