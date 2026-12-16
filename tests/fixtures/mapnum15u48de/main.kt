inline fun <T, R> mapTwice(x: T, crossinline f: (T) -> R, g: (R) -> R): R = g(f(x))

fun main() {
    println(mapTwice("go", { it.uppercase() }, { it + "!" }))
}
