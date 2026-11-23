fun f(): (String) -> CharSequence = { s: String -> s }

fun g(): (String) -> Throwable = { s: String -> RuntimeException(s) }

fun main() {
    println(f()("a"))
    println(g()("b"))
}
