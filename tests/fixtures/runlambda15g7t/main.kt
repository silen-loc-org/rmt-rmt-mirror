class BD<I, O>(val asOut: (I) -> O, val asIn: (O) -> I)

fun rx(p: String) = p.run { BD({ s: String -> s + this }, { it }) }

fun main() {
    rx("a")
}
