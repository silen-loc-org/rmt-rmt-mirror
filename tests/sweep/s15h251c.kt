sealed class E<out L, out R> {
    data class Lf<out L>(val value: L) : E<L, Nothing>()
    data class Rt<out R>(val value: R) : E<Nothing, R>()

    inline fun <T> fold(onLeft: (L) -> T, onRight: (R) -> T): T = when (this) {
        is Lf -> onLeft(value)
        is Rt -> onRight(value)
    }
}

fun main() {
    println(E.Rt(3).fold({ "l" }, { "r$it" }))
    println(E.Lf("x").fold({ "l$it" }, { "r" }))
    val e: E<String, Int> = E.Rt(4)
    println(e.fold({ "l" }, { "r$it" }))
}
