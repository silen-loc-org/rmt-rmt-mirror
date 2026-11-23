class BD<I, O>(val asOut: (I) -> O, val asIn: (O) -> I)

fun use(b: BD<String, Throwable>): String = b.asIn(RuntimeException("x"))

fun main() {
    val b: BD<String, Throwable> = BD({ s: String -> RuntimeException(s) }, { t: Throwable -> "s" })
    println(use(b))
}
