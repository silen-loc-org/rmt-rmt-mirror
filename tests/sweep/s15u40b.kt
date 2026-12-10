// `x is Flags` tests the value class's own class (its box), not the class of its underlying `Int`.
@JvmInline
value class Flags(val bits: Int)

fun check(x: Any?): String = when (x) {
    is Flags -> "flags ${x.bits}"
    is Int -> "int $x"
    else -> "other"
}

fun main() {
    println(check(Flags(5)))
    println(check(7))
    println(check("s"))
    println(listOf<Any?>(1, Flags(2), null).map { it is Flags })
}
