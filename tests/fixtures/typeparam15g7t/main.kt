class Box<T>(val v: T) {
    fun <R> f(x: R): R = x
}

fun main() {
    println(Box(1).f("a"))
}
