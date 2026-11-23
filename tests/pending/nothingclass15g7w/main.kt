class BD<I, O>(val asOut: (I) -> O, val asIn: (O) -> I)

fun thr() = BD({ s: String -> throw IllegalStateException(s) }, { t: Throwable -> throw t })

fun main() {
    val b = thr()
    println(b.asIn === b.asIn)
}
