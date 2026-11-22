class BD<I, O>(val asOut: (I) -> O, val asIn: (O) -> I)

fun thr(): BD<String, Throwable> = BD({ s: String -> throw Exception(s) }, { t: Throwable -> t.toString() })

fun main() {
    thr()
}
