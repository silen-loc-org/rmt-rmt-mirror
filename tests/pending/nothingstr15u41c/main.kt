// `it.toString()` over a `Nothing` lambda parameter is `String.valueOf`, and the lambda is never called.
sealed class Check<out T> {
    data class Fail(val reason: String) : Check<Nothing>()
}

fun <R> Check<Nothing>.mapNothing(f: (Nothing) -> R): List<R> = emptyList()

fun render(f: (Nothing) -> String): String = "never"

fun main() {
    val f = Check.Fail("x")
    println(f.reason)
    println(f.mapNothing { it.toString() }.size)
    println(render { it.toString() })
}
