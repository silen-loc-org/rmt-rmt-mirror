object K {
    fun <T : Comparable<T>> f(x: T): Int = 1
    inline fun <reified T : Enum<T>> e(): Int = 2
}

fun <T : Comparable<T>> g(x: T): Int = 1

fun main() {
}
